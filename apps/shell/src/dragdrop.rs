//! Files dragged between Norbanner and other programs, through Windows' own
//! drag and drop: any program that takes files from File Explorer takes
//! them from the shelf, and the other way round.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::PathBuf,
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINTL, WPARAM},
        System::{
            Com::{CoTaskMemFree, DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL},
            Ole::{
                CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE,
                IDropSource, IDropTarget, IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium,
                RevokeDragDrop,
            },
            SystemServices::MODIFIERKEYS_FLAGS,
        },
        UI::{
            Shell::{
                BHID_DataObject, Common::ITEMIDLIST, DragQueryFileW, HDROP,
                SHCreateShellItemArrayFromIDLists, SHDoDragDrop, SHParseDisplayName,
            },
            WindowsAndMessaging::{KillTimer, PostMessageW, SetTimer, WM_NULL},
        },
    },
    core::{PCWSTR, Ref, Result, implement},
};

use crate::events::{self, Event};

type Beat = (unsafe fn(*mut ()), *mut ());

thread_local! {
    /// Where files may be let go, per window: left, top, right, bottom in
    /// screen pixels.
    static ZONES: RefCell<HashMap<isize, [i32; 4]>> = RefCell::new(HashMap::new());
    /// What keeps the shell alive while Windows runs a drag.
    static BEAT: Cell<Option<Beat>> = const { Cell::new(None) };
}

/// Where this window takes files from now on (`None`: nowhere).
pub fn set_zone(hwnd: HWND, zone: Option<[i32; 4]>) {
    ZONES.with_borrow_mut(|zones| match zone {
        Some(zone) => zones.insert(hwnd.0 as isize, zone),
        None => zones.remove(&(hwnd.0 as isize)),
    });
}

fn in_zone(hwnd: isize, at: &POINTL) -> bool {
    ZONES.with_borrow(|zones| {
        zones
            .get(&hwnd)
            .is_some_and(|z| at.x >= z[0] && at.y >= z[1] && at.x < z[2] && at.y < z[3])
    })
}

#[implement(IDropTarget)]
struct Target {
    hwnd: isize,
    /// What is being dragged is something the shelf keeps.
    files: Cell<bool>,
    over: Cell<bool>,
}

impl Target_Impl {
    /// Tells the shell whether files are over its zone.
    fn tell(&self, over: bool) {
        if self.over.replace(over) != over {
            events::push(Event::FilesOver(over));
            self.wake();
        }
    }

    /// The calls of a drag arrive inside Windows' message handling; a
    /// message of the window's own gets the main loop going.
    fn wake(&self) {
        // SAFETY: Posting to our own window.
        unsafe {
            let _ = PostMessageW(
                Some(HWND(self.hwnd as *mut _)),
                WM_NULL,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }

    /// What letting go here would do. Never a move: the source would delete
    /// its file.
    fn answer(&self, at: &POINTL, effect: *mut DROPEFFECT) -> bool {
        let over = self.files.get() && in_zone(self.hwnd, at);
        // SAFETY: OLE hands a valid in-out effect.
        unsafe {
            let allowed = *effect;
            *effect = if !over {
                DROPEFFECT_NONE
            } else if allowed.contains(DROPEFFECT_COPY) {
                DROPEFFECT_COPY
            } else {
                allowed & DROPEFFECT_LINK
            };
        }
        over
    }
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        data: Ref<IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        at: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        self.files.set(
            data.as_ref()
                .is_some_and(|data| holds_files(data) || crate::draft::holds_any(data)),
        );
        let over = self.answer(at, effect);
        self.tell(over);
        Ok(())
    }

    fn DragOver(
        &self,
        _keys: MODIFIERKEYS_FLAGS,
        at: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let over = self.answer(at, effect);
        self.tell(over);
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        self.tell(false);
        Ok(())
    }

    fn Drop(
        &self,
        data: Ref<IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        at: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        if self.answer(at, effect)
            && let Some(data) = data.as_ref()
        {
            let taken = crate::draft::take(data);
            if !taken.is_empty() {
                events::push(Event::FilesDropped(taken));
                self.wake();
            }
        }
        self.tell(false);
        Ok(())
    }
}

fn hdrop_format() -> FORMATETC {
    FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

fn holds_files(data: &IDataObject) -> bool {
    // SAFETY: Only asks, with a valid format.
    unsafe { data.QueryGetData(&hdrop_format()) }.is_ok()
}

/// The paths in a data object.
pub fn files(data: &IDataObject) -> Vec<PathBuf> {
    // SAFETY: The medium is an HDROP, as asked for, released below.
    unsafe {
        let Ok(mut medium) = data.GetData(&hdrop_format()) else {
            return Vec::new();
        };
        let drop = HDROP(medium.u.hGlobal.0);
        let count = DragQueryFileW(drop, u32::MAX, None);
        let paths = (0..count)
            .filter_map(|n| {
                let length = DragQueryFileW(drop, n, None) as usize;
                let mut name = vec![0u16; length + 1];
                let length = DragQueryFileW(drop, n, Some(&mut name)) as usize;
                (length > 0).then(|| std::ffi::OsString::from_wide(&name[..length]).into())
            })
            .collect();
        ReleaseStgMedium(&mut medium);
        paths
    }
}

/// Lets this window take files. Needs OLE on the thread.
pub fn register(hwnd: HWND) {
    let target: IDropTarget = Target {
        hwnd: hwnd.0 as isize,
        files: Cell::new(false),
        over: Cell::new(false),
    }
    .into();
    // SAFETY: Our own window, on its thread; revoked before it goes.
    if let Err(error) = unsafe { RegisterDragDrop(hwnd, &target) } {
        norbanner_shell::log::line(&format!("drag and drop: {error}"));
    }
}

pub fn unregister(hwnd: HWND) {
    set_zone(hwnd, None);
    // SAFETY: Our own window.
    unsafe {
        let _ = RevokeDragDrop(hwnd);
    }
}

/// The shell's data object for these files, the same File Explorer drags.
fn data_object(paths: &[PathBuf]) -> Result<IDataObject> {
    let mut lists: Vec<*const ITEMIDLIST> = Vec::new();
    for path in paths {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let mut list = std::ptr::null_mut();
        // SAFETY: A terminated name and a valid out-pointer.
        if unsafe { SHParseDisplayName(PCWSTR(wide.as_ptr()), None, &mut list, 0, None) }.is_ok() {
            lists.push(list);
        }
    }
    // SAFETY: The lists live until freed below.
    unsafe {
        let data = SHCreateShellItemArrayFromIDLists(&lists)
            .and_then(|items| items.BindToHandler(None, &BHID_DataObject));
        for list in lists {
            CoTaskMemFree(Some(list.cast()));
        }
        data
    }
}

unsafe extern "system" fn beat(_: HWND, _: u32, _: usize, _: u32) {
    // Taken while it runs, so a message loop inside it cannot enter twice.
    let Some((call, with)) = BEAT.take() else {
        return;
    };
    // SAFETY: `drag_files` keeps both valid for the drag's length.
    unsafe { call(with) };
    BEAT.set(Some((call, with)));
}

/// Drags these files out until the user lets go. Windows runs its own
/// message loop meanwhile; `step` is called with `with` from it, again and
/// again, so the shell goes on living.
///
/// # Safety
/// `with` must be valid for `step`, and nothing else may be using it, until
/// this returns.
pub unsafe fn drag_files(paths: &[PathBuf], step: unsafe fn(*mut ()), with: *mut ()) {
    let data = match data_object(paths) {
        Ok(data) => data,
        Err(error) => {
            norbanner_shell::log::line(&format!("drag out: {error}"));
            return;
        }
    };
    BEAT.set(Some((step, with)));
    // SAFETY: A timer of this thread, ended below; no drop source means
    // Windows' usual one. Copy or link only: the originals never move.
    unsafe {
        let timer = SetTimer(None, 0, 15, Some(beat));
        if let Err(error) = SHDoDragDrop(
            None,
            &data,
            None::<&IDropSource>,
            DROPEFFECT_COPY | DROPEFFECT_LINK,
        ) {
            norbanner_shell::log::line(&format!("drag out: {error}"));
        }
        let _ = KillTimer(None, timer);
    }
    BEAT.set(None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Ole::{DROPEFFECT_MOVE, OleInitialize};

    #[test]
    fn files_survive_the_trip_through_a_data_object() -> anyhow::Result<()> {
        // SAFETY: OLE for this test thread.
        unsafe { OleInitialize(None)? };
        let folder = std::env::temp_dir().join(format!("norbanner-drag-{}", std::process::id()));
        std::fs::create_dir_all(&folder)?;
        let paths = vec![folder.join("uña ñandú.txt"), folder.join("b.txt")];
        for path in &paths {
            std::fs::write(path, "x")?;
        }
        let data = data_object(&paths)?;
        assert!(holds_files(&data));
        let back = files(&data);
        std::fs::remove_dir_all(&folder)?;
        let names = |list: &[PathBuf]| -> Vec<_> {
            list.iter()
                .filter_map(|p| p.file_name().map(|n| n.to_owned()))
                .collect()
        };
        assert_eq!(names(&back), names(&paths));
        Ok(())
    }

    #[test]
    fn a_drop_never_moves_the_file() -> anyhow::Result<()> {
        // SAFETY: OLE for this test thread.
        unsafe { OleInitialize(None)? };
        let path = PathBuf::from(r"C:\Windows\notepad.exe");
        let data = data_object(std::slice::from_ref(&path))?;
        set_zone(HWND(0x7777 as *mut _), Some([0, 0, 100, 100]));
        let target: IDropTarget = Target {
            hwnd: 0x7777,
            files: Cell::new(false),
            over: Cell::new(false),
        }
        .into();
        let all = DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK;
        let keys = MODIFIERKEYS_FLAGS(1);
        let mut effect = all;
        // SAFETY: Calls our own object as OLE does.
        unsafe { target.DragEnter(&data, keys, POINTL { x: 500, y: 5 }, &mut effect)? };
        assert_eq!(effect, DROPEFFECT_NONE);
        effect = all;
        // SAFETY: As above.
        unsafe { target.DragOver(keys, POINTL { x: 50, y: 5 }, &mut effect)? };
        assert_eq!(effect, DROPEFFECT_COPY);
        effect = all;
        // SAFETY: As above.
        unsafe { target.Drop(&data, keys, POINTL { x: 50, y: 5 }, &mut effect)? };
        assert_eq!(effect, DROPEFFECT_COPY);
        let mut seen = Vec::new();
        while let Some(event) = events::pop() {
            seen.push(event);
        }
        assert_eq!(
            seen,
            [
                Event::FilesOver(true),
                Event::FilesDropped(crate::draft::Taken {
                    files: vec![path],
                    picture: None
                }),
                Event::FilesOver(false)
            ]
        );
        Ok(())
    }
}
