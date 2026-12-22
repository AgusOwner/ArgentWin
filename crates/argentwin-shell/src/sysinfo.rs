//! Resource usage for the dashboard: processor, memory, system drive and
//! uptime. Every read is a cheap kernel query; the dashboard samples only
//! while it is open.

use std::time::Instant;

use windows::{
    Win32::{
        Foundation::FILETIME,
        NetworkManagement::{
            IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2, MIB_IF_TYPE_LOOPBACK},
            Ndis::IfOperStatusUp,
        },
        Storage::FileSystem::GetDiskFreeSpaceExW,
        System::{
            SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX},
            Threading::GetSystemTimes,
        },
    },
    core::HSTRING,
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usage {
    /// 0–1.
    pub cpu: f32,
    /// Whether the most recent CPU sample included a valid time interval.
    pub cpu_available: bool,
    pub memory_used: u64,
    pub memory_total: u64,
    pub disk_used: u64,
    pub disk_total: u64,
    /// Network receive and send rates, when Windows provided two samples.
    pub network_rx_per_second: Option<u64>,
    pub network_tx_per_second: Option<u64>,
    /// Recent combined traffic, normalized to the highest sample for the graph.
    pub network_history: [f32; 32],
    /// Logical processors across all processor groups.
    pub cpu_threads: Option<u32>,
    /// System uptime in whole seconds.
    pub uptime_seconds: u64,
}

impl Usage {
    #[must_use]
    pub fn memory(&self) -> f32 {
        ratio(self.memory_used, self.memory_total)
    }

    #[must_use]
    pub fn disk(&self) -> f32 {
        ratio(self.disk_used, self.disk_total)
    }
}

fn ratio(used: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        (used as f64 / total as f64) as f32
    }
}

/// Processor time is a difference between two samples, so the sampler
/// keeps the previous one.
#[derive(Default)]
pub struct Sampler {
    previous: Option<(u64, u64)>,
    previous_network: Option<(Instant, u64, u64)>,
    network_history: [f32; 32],
}

fn ticks(time: FILETIME) -> u64 {
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

impl Sampler {
    pub fn sample(&mut self) -> Usage {
        let cpu = self.cpu();
        let mut usage = Usage {
            cpu: cpu.unwrap_or_default(),
            cpu_available: cpu.is_some(),
            cpu_threads: {
                // SAFETY: A read-only query; ALL_PROCESSOR_GROUPS asks Windows
                // for the system-wide logical processor count.
                let count = unsafe {
                    windows::Win32::System::Threading::GetActiveProcessorCount(
                        windows::Win32::System::Threading::ALL_PROCESSOR_GROUPS,
                    )
                };
                (count > 0).then_some(count)
            },
            uptime_seconds: unsafe { GetTickCount64() } / 1000,
            ..Usage::default()
        };
        let mut memory = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        // SAFETY: The struct is correctly sized.
        if unsafe { GlobalMemoryStatusEx(&mut memory) }.is_ok() {
            usage.memory_total = memory.ullTotalPhys;
            usage.memory_used = memory.ullTotalPhys.saturating_sub(memory.ullAvailPhys);
        }
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        let (mut free, mut total) = (0u64, 0u64);
        // SAFETY: Out-pointers are valid u64s.
        if unsafe {
            GetDiskFreeSpaceExW(
                &HSTRING::from(format!("{drive}\\\\")),
                None,
                Some(&mut total),
                Some(&mut free),
            )
        }
        .is_ok()
        {
            usage.disk_total = total;
            usage.disk_used = total.saturating_sub(free);
        }
        if let Some((rx, tx)) = network_totals() {
            let now = Instant::now();
            if let Some((previous_at, previous_rx, previous_tx)) = self.previous_network {
                let seconds = now.duration_since(previous_at).as_secs_f64();
                if seconds >= 0.25 {
                    usage.network_rx_per_second =
                        Some((rx.saturating_sub(previous_rx) as f64 / seconds) as u64);
                    usage.network_tx_per_second =
                        Some((tx.saturating_sub(previous_tx) as f64 / seconds) as u64);
                    let throughput = usage
                        .network_rx_per_second
                        .unwrap_or_default()
                        .saturating_add(usage.network_tx_per_second.unwrap_or_default());
                    self.network_history.rotate_left(1);
                    self.network_history[31] = throughput as f32;
                }
            }
            self.previous_network = Some((now, rx, tx));
        }
        let peak = self.network_history.iter().copied().fold(1.0f32, f32::max);
        usage.network_history = self
            .network_history
            .map(|sample| (sample / peak).clamp(0.0, 1.0));
        usage
    }

    fn cpu(&mut self) -> Option<f32> {
        let (mut idle, mut kernel, mut user) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        // SAFETY: Out-pointers are valid FILETIMEs.
        if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_err() {
            return None;
        }
        // Kernel time includes idle time.
        let busy_total = ticks(kernel) + ticks(user);
        let idle = ticks(idle);
        let result = self.previous.map(|(last_total, last_idle)| {
            let total = busy_total.saturating_sub(last_total);
            let idle = idle.saturating_sub(last_idle);
            if total == 0 {
                0.0
            } else {
                (1.0 - idle as f64 / total as f64).clamp(0.0, 1.0) as f32
            }
        });
        self.previous = Some((busy_total, idle));
        result
    }
}

/// Sum counters for active, non-loopback interfaces.
fn network_totals() -> Option<(u64, u64)> {
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    // SAFETY: `table` is a valid out-pointer. The returned table is released
    // with FreeMibTable below.
    if unsafe { GetIfTable2(&mut table) }.0 != 0 || table.is_null() {
        return None;
    }
    // SAFETY: Windows allocated a table with NumEntries rows; Table is its
    // documented flexible-array member.
    let rows = unsafe {
        std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize)
    };
    let (rx, tx) = rows
        .iter()
        .filter(|row| row.OperStatus == IfOperStatusUp && row.Type != MIB_IF_TYPE_LOOPBACK)
        .fold((0u64, 0u64), |(rx, tx), row| {
            (
                rx.saturating_add(row.InOctets),
                tx.saturating_add(row.OutOctets),
            )
        });
    // SAFETY: Frees the allocation returned by GetIfTable2 exactly once.
    unsafe { FreeMibTable(table.cast()) };
    Some((rx, tx))
}

/// Time since Windows started (not counting sleep is not possible here;
/// this includes it, as Task Manager's "Up time" does).
#[must_use]
pub fn uptime() -> std::time::Duration {
    // SAFETY: Read-only.
    std::time::Duration::from_millis(unsafe { GetTickCount64() })
}

/// `bytes` as "7.8 GiB".
#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_are_in_range() {
        let mut sampler = Sampler::default();
        let _ = sampler.sample();
        let usage = sampler.sample();
        assert!((0.0..=1.0).contains(&usage.cpu));
        assert!(usage.memory_total > 0);
        assert!((0.0..=1.0).contains(&usage.memory()));
    }

    #[test]
    fn formats_bytes() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(8 * 1024 * 1024 * 1024), "8.0 GiB");
    }
}
