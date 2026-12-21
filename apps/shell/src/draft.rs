//! What is dragged or copied without being a file: a picture or a link from
//! a browser, an attachment, a piece of text. The shelf keeps files, so each
//! becomes one in its folder.

use std::{
    fs,
    path::{Path, PathBuf},
};

use windows::{
    Win32::{
        Foundation::HGLOBAL,
        Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_ContainerFormatPng, IWICImagingFactory,
            WICBitmapEncoderNoCache, WICDecodeMetadataCacheOnDemand,
        },
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, CoCreateInstance, DVASPECT_CONTENT, FORMATETC, IDataObject,
                IStream, STREAM_SEEK_SET, TYMED_HGLOBAL, TYMED_ISTREAM,
            },
            DataExchange::RegisterClipboardFormatW,
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
            Ole::{CF_DIB, CF_UNICODETEXT, OleGetClipboard, ReleaseStgMedium},
        },
        UI::Shell::{CFSTR_FILECONTENTS, CFSTR_FILEDESCRIPTORW, SHCreateMemStream},
    },
    core::{PCWSTR, w},
};

use crate::{dragdrop, shelf, strings::word};

/// The largest thing worth keeping.
const LARGEST: usize = 256 * 1024 * 1024;
/// The largest picture fetched from its link.
const LARGEST_FETCH: usize = 64 * 1024 * 1024;
/// How a file descriptor is laid out: its size, and where its name starts.
const DESCRIPTOR: usize = 592;
const DESCRIPTOR_NAME: usize = 72;

/// What came out of a drop or the clipboard.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Taken {
    pub files: Vec<PathBuf>,
    /// A picture known only by its link: to be fetched, away from the main
    /// thread. `files` holds what to keep if that fails.
    pub picture: Option<String>,
}

impl Taken {
    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.picture.is_none()
    }

    fn files(files: Vec<PathBuf>) -> Self {
        Self {
            files,
            picture: None,
        }
    }
}

fn registered(name: PCWSTR) -> u16 {
    // SAFETY: A terminated, static name.
    unsafe { RegisterClipboardFormatW(name) as u16 }
}

fn format(id: u16, index: i32, tymed: u32) -> FORMATETC {
    FORMATETC {
        cfFormat: id,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: index,
        tymed,
    }
}

/// Whether the shelf can keep any of it.
pub fn holds_any(data: &IDataObject) -> bool {
    [
        registered(CFSTR_FILEDESCRIPTORW),
        registered(w!("PNG")),
        registered(w!("HTML Format")),
        CF_DIB.0,
        CF_UNICODETEXT.0,
    ]
    .into_iter()
    .any(|id| {
        // SAFETY: Only asks, with a valid format.
        unsafe { data.QueryGetData(&format(id, -1, TYMED_HGLOBAL.0 as u32)) }.is_ok()
    })
}

fn block_bytes(block: HGLOBAL) -> Option<Vec<u8>> {
    // SAFETY: The block is only read while locked, within its size.
    unsafe {
        let size = GlobalSize(block);
        if size == 0 || size > LARGEST {
            return None;
        }
        let from = GlobalLock(block).cast::<u8>();
        if from.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(from, size).to_vec();
        let _ = GlobalUnlock(block);
        Some(bytes)
    }
}

fn stream_bytes(stream: &IStream) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut part = vec![0u8; 64 * 1024];
    loop {
        let mut read = 0;
        // SAFETY: The buffer is as long as it says.
        let status = unsafe {
            stream.Read(
                part.as_mut_ptr().cast(),
                part.len() as u32,
                Some(&raw mut read),
            )
        };
        if status.is_err() || out.len() + read as usize > LARGEST {
            return None;
        }
        if read == 0 {
            return Some(out);
        }
        out.extend_from_slice(&part[..read as usize]);
    }
}

fn bytes_of(data: &IDataObject, id: u16, index: i32) -> Option<Vec<u8>> {
    let wanted = format(id, index, (TYMED_HGLOBAL.0 | TYMED_ISTREAM.0) as u32);
    // SAFETY: The medium is read as the kind it says it is, then released.
    unsafe {
        let mut medium = data.GetData(&wanted).ok()?;
        let bytes = if medium.tymed == TYMED_HGLOBAL.0 as u32 {
            block_bytes(medium.u.hGlobal)
        } else if medium.tymed == TYMED_ISTREAM.0 as u32 {
            medium.u.pstm.as_ref().and_then(stream_bytes)
        } else {
            None
        };
        ReleaseStgMedium(&mut medium);
        bytes.filter(|b| !b.is_empty())
    }
}

/// Everything the shelf can keep of a data object, the best form first.
pub fn take(data: &IDataObject) -> Taken {
    // A temporary file may go as soon as the drop ends: copied now.
    let files: Vec<PathBuf> = dragdrop::files(data)
        .into_iter()
        .map(shelf::settle)
        .collect();
    if !files.is_empty() {
        return Taken::files(files);
    }
    let picture = bytes_of(data, registered(w!("HTML Format")), -1)
        .and_then(|b| only_picture(&String::from_utf8_lossy(&b)));
    let files = virtual_files(data);
    // A picture that is a link is dragged as a shortcut to where it leads:
    // the picture is what was taken.
    let shortcuts = files
        .iter()
        .all(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("url")));
    if !files.is_empty() && !(shortcuts && picture.is_some()) {
        return Taken::files(files);
    }
    let pixels = bytes_of(data, registered(w!("PNG")), -1)
        .filter(|b| picture_kind(b).is_some())
        .or_else(|| bytes_of(data, CF_DIB.0, -1).and_then(|b| to_png(&dib_to_bmp(&b)?)));
    if let Some(path) =
        pixels.and_then(|b| shelf::keep(&format!("{}.png", word("shelf_picture")), &b, false))
    {
        for shortcut in files {
            let _ = fs::remove_file(shortcut);
        }
        return Taken::files(vec![path]);
    }
    if picture.is_some() {
        return Taken { files, picture };
    }
    let text = bytes_of(data, CF_UNICODETEXT.0, -1)
        .map(|b| wide_text(&b))
        .filter(|t| !t.trim().is_empty());
    Taken::files(
        text.and_then(|t| shelf::keep(&text_name(&t), t.as_bytes(), false))
            .into_iter()
            .collect(),
    )
}

/// What is on the clipboard.
pub fn take_clipboard() -> Taken {
    // SAFETY: OLE is up on the main thread.
    match unsafe { OleGetClipboard() } {
        Ok(data) => take(&data),
        Err(_) => Taken::default(),
    }
}

/// UTF-16 up to its end mark.
fn wide_text(bytes: &[u8]) -> String {
    let wide: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|c| *c != 0)
        .collect();
    String::from_utf16_lossy(&wide)
}

/// Files that exist only in the program they come from: a browser's
/// picture, a mail's attachment.
fn virtual_files(data: &IDataObject) -> Vec<PathBuf> {
    let Some(group) = bytes_of(data, registered(CFSTR_FILEDESCRIPTORW), -1) else {
        return Vec::new();
    };
    let contents = registered(CFSTR_FILECONTENTS);
    descriptor_names(&group)
        .iter()
        .enumerate()
        .filter_map(|(n, name)| {
            let bytes = bytes_of(data, contents, n as i32)?;
            shelf::keep(name, &bytes, true)
        })
        .collect()
}

fn descriptor_names(group: &[u8]) -> Vec<String> {
    let Some((count, rest)) = group.split_first_chunk::<4>() else {
        return Vec::new();
    };
    rest.as_chunks::<DESCRIPTOR>()
        .0
        .iter()
        .take(u32::from_le_bytes(*count) as usize)
        .map(|one| wide_text(&one[DESCRIPTOR_NAME..]))
        .collect()
}

/// A bitmap off the clipboard, with the file header it lacks.
fn dib_to_bmp(dib: &[u8]) -> Option<Vec<u8>> {
    let long = |at: usize| {
        dib.get(at..at + 4)
            .and_then(|b| b.try_into().ok())
            .map(u32::from_le_bytes)
    };
    let header = long(0)?;
    if !(40..=124).contains(&header) {
        return None;
    }
    let depth = long(12)? >> 16;
    let compression = long(16)?;
    let used = long(32)?;
    let masks = if header == 40 && compression == 3 {
        12
    } else {
        0
    };
    let colours = match used {
        0 if depth <= 8 => 1 << depth,
        n => n.min(256),
    };
    let start = 14 + header + masks + colours * 4;
    let mut out = Vec::with_capacity(14 + dib.len());
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(14 + dib.len() as u32).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&start.to_le_bytes());
    out.extend_from_slice(dib);
    Some(out)
}

/// The picture as a PNG. Requires COM on the thread.
fn to_png(picture: &[u8]) -> Option<Vec<u8>> {
    // SAFETY: The bytes and every object outlive the calls that use them.
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let from = SHCreateMemStream(Some(picture))?;
        let source = factory
            .CreateDecoderFromStream(&from, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .ok()?
            .GetFrame(0)
            .ok()?;
        let to = SHCreateMemStream(None)?;
        let encoder = factory
            .CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())
            .ok()?;
        encoder.Initialize(&to, WICBitmapEncoderNoCache).ok()?;
        let mut frame = None;
        encoder
            .CreateNewFrame(&raw mut frame, std::ptr::null_mut())
            .ok()?;
        let frame = frame?;
        frame.Initialize(None).ok()?;
        frame.WriteSource(&source, std::ptr::null()).ok()?;
        frame.Commit().ok()?;
        encoder.Commit().ok()?;
        to.Seek(0, STREAM_SEEK_SET, None).ok()?;
        stream_bytes(&to)
    }
}

/// The kind of picture these bytes are, by how they start.
fn picture_kind(bytes: &[u8]) -> Option<&'static str> {
    let at = |from: usize, what: &[u8]| bytes.get(from..from + what.len()) == Some(what);
    if at(0, b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if at(0, b"\xff\xd8\xff") {
        Some("jpg")
    } else if at(0, b"GIF8") {
        Some("gif")
    } else if at(0, b"RIFF") && at(8, b"WEBP") {
        Some("webp")
    } else if at(4, b"ftypavif") {
        Some("avif")
    } else if at(0, b"BM") {
        Some("bmp")
    } else {
        None
    }
}

/// The link of the picture this piece of a page is, when it is nothing else.
fn only_picture(html: &str) -> Option<String> {
    let html = html
        .split_once("<!--StartFragment-->")
        .map_or(html, |(_, rest)| rest);
    let html = html
        .split_once("<!--EndFragment-->")
        .map_or(html, |(piece, _)| piece);
    let blank = |text: &str| text.chars().all(|c| c.is_whitespace() || c == '\0');
    let mut picture = None;
    let mut rest = html;
    while let Some((before, tag)) = rest.split_once('<') {
        if !blank(before) {
            return None;
        }
        let (tag, after) = tag.split_once('>')?;
        rest = after;
        if tag
            .get(..4)
            .is_some_and(|name| name.eq_ignore_ascii_case("img "))
        {
            if picture.is_some() {
                return None;
            }
            picture = source(tag);
        }
    }
    picture.filter(|_| blank(rest))
}

/// The `src` of an image tag.
fn source(tag: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let at = lower
        .match_indices("src=")
        .find(|(n, _)| lower[..*n].ends_with(|c: char| c.is_ascii_whitespace()))?
        .0;
    let value = &tag[at + 4..];
    let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let link = value[1..].split(quote).next()?.replace("&amp;", "&");
    (link.starts_with("https://") || link.starts_with("data:image/")).then_some(link)
}

/// Fetches a picture from its link into the shelf's folder. Slow: away from
/// the main thread.
pub fn fetch(link: &str) -> Option<PathBuf> {
    let (bytes, name) = if let Some(data) = link.strip_prefix("data:") {
        let (kind, text) = data.split_once(',')?;
        if !kind.ends_with(";base64") {
            return None;
        }
        (base64(text)?, String::new())
    } else {
        let rest = link.strip_prefix("https://")?.split('#').next()?;
        let (host, path) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
        // Another port, or a name and password: not worth it.
        if host.is_empty() || host.contains([':', '@']) {
            return None;
        }
        let path = if path.starts_with('/') {
            path.to_string()
        } else {
            format!("/{path}")
        };
        let bytes = crate::lyrics::get_large(host, &path, LARGEST_FETCH)?;
        let name = path.split('?').next()?.rsplit('/').next()?.to_string();
        (bytes, name)
    };
    // Only a picture: a page that says "not allowed" is not one.
    let kind = picture_kind(&bytes)?;
    let stem = name
        .rsplit_once('.')
        .map_or(name.as_str(), |(stem, _)| stem);
    let stem = if stem.is_empty() || stem.len() > 60 {
        word("shelf_picture")
    } else {
        stem
    };
    shelf::keep(&format!("{stem}.{kind}"), &bytes, true)
}

fn base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut held, mut bits) = (0u32, 0);
    for byte in text.bytes() {
        let six = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ if byte.is_ascii_whitespace() => continue,
            _ => return None,
        };
        held = (held << 6) | u32::from(six);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
            held &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// A text's file is called as it starts.
fn text_name(text: &str) -> String {
    let line = text.trim().lines().next().unwrap_or_default();
    let start: String = line.chars().take(40).collect();
    format!("{}.txt", start.trim())
}

/// `name` as a file name: no folders, nothing Windows refuses.
pub fn safe_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| match c {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let clean = clean.trim_end_matches(['.', ' ']).trim_start();
    // What follows a full stop is only an ending when it is short.
    let (stem, end) = clean
        .rsplit_once('.')
        .filter(|(_, end)| end.len() <= 16)
        .unwrap_or((clean, ""));
    let mut stem: String = stem.trim().chars().take(100).collect();
    let base = stem
        .split('.')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&base.as_str())
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.ends_with(|c: char| c.is_ascii_digit()));
    if stem.is_empty() || device {
        stem.insert(0, '_');
    }
    if end.is_empty() {
        stem
    } else {
        format!("{stem}.{end}")
    }
}

/// Marks a file as come from the internet, as browsers do, so Windows warns
/// before running one.
pub fn mark_from_internet(path: &Path) {
    let mut stream = path.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    let _ = fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n");
}

#[cfg(test)]
mod tests;
