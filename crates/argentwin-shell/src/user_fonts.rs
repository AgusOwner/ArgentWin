//! Fonts installed on the computer, so the family pickers and widgets can
//! use them: the user's own (Windows' "Install" on a font file) and, for the
//! pickers, the machine's as well.

use windows::{
    Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RegCloseKey, RegEnumValueW,
        RegOpenKeyExW,
    },
    core::{PWSTR, w},
};

/// Family names of the fonts installed for this user, sorted.
#[must_use]
pub fn installed() -> Vec<String> {
    families(HKEY_CURRENT_USER)
}

/// Family names of every font on the computer (the machine's and this
/// user's), sorted.
#[must_use]
pub fn all_installed() -> Vec<String> {
    let mut names = families(HKEY_LOCAL_MACHINE);
    names.extend(families(HKEY_CURRENT_USER));
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    names
}

/// Family names under one `Fonts` key.
fn families(root: HKEY) -> Vec<String> {
    let mut names = Vec::new();
    // SAFETY: Reads value names of a key this function opens and closes;
    // the buffer has the length passed.
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(
            root,
            w!(r"Software\Microsoft\Windows NT\CurrentVersion\Fonts"),
            None,
            KEY_READ,
            &mut key,
        )
        .is_err()
        {
            return names;
        }
        for index in 0..4096 {
            let mut buffer = [0u16; 256];
            let mut len = buffer.len() as u32;
            if RegEnumValueW(
                key,
                index,
                Some(PWSTR(buffer.as_mut_ptr())),
                &mut len,
                None,
                None,
                None,
                None,
            )
            .is_err()
            {
                break;
            }
            let name = family(&String::from_utf16_lossy(&buffer[..len as usize]));
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
        let _ = RegCloseKey(key);
    }
    names.sort_by_key(|n| n.to_lowercase());
    names
}

/// The family in a font's registry name: "Faith Collapsing Regular
/// (TrueType)" is "Faith Collapsing"; "A & B (TrueType)" collections are
/// left out.
fn family(entry: &str) -> String {
    let name = entry.split(" (").next().unwrap_or_default().trim();
    if name.contains(" & ") {
        return String::new();
    }
    let styles = [
        "Regular",
        "Bold",
        "Italic",
        "Light",
        "Medium",
        "Black",
        "Thin",
        "SemiBold",
        "ExtraBold",
    ];
    let mut words: Vec<&str> = name.split_whitespace().collect();
    while words.len() > 1 && words.last().is_some_and(|w| styles.contains(w)) {
        words.pop();
    }
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_names_become_families() {
        assert_eq!(family("Faith Collapsing (TrueType)"), "Faith Collapsing");
        assert_eq!(family("Ubuntu Sans Mono (TrueType)"), "Ubuntu Sans Mono");
        assert_eq!(family("Some Font Bold Italic (OpenType)"), "Some Font");
        assert_eq!(family("Cambria & Cambria Math (TrueType)"), "");
    }
}
