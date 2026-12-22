//! Short sounds: the timer's end.

use windows::{
    Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_NODEFAULT},
    core::{HSTRING, PCWSTR},
};

/// Plays Windows' own alarm sound once, without waiting for it.
pub fn alarm() {
    let Some(windows) = std::env::var_os("SystemRoot") else {
        return;
    };
    let file = std::path::Path::new(&windows).join(r"Media\Alarm01.wav");
    let file = HSTRING::from(file.as_os_str());
    // SAFETY: The name lives for the call, which loads the file before it
    // returns; with no default, a missing file is just silence.
    let _ = unsafe { PlaySoundW(&file, None, SND_FILENAME | SND_ASYNC | SND_NODEFAULT) };
}

/// Stops it.
pub fn stop() {
    // SAFETY: No name: whatever this process plays stops.
    let _ = unsafe { PlaySoundW(PCWSTR::null(), None, SND_ASYNC) };
}
