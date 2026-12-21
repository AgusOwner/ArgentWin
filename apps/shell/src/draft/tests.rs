use super::*;
use windows::{
    Win32::{
        Foundation::{DV_E_FORMATETC, E_NOTIMPL, S_OK},
        System::{
            Com::{
                IAdviseSink, IDataObject_Impl, IEnumFORMATETC, IEnumSTATDATA, STGMEDIUM,
                STGMEDIUM_0,
            },
            Memory::{GMEM_MOVEABLE, GlobalAlloc},
            Ole::OleInitialize,
        },
    },
    core::{BOOL, HRESULT, Ref, Result, implement},
};

type Part = (u16, i32, Vec<u8>);

/// What a browser hands over: a list of formats, each with its bytes.
#[implement(IDataObject)]
struct Dragged(Vec<Part>);

impl Dragged {
    fn find(&self, wanted: *const FORMATETC) -> Option<&[u8]> {
        // SAFETY: Tests hand a valid format.
        let wanted = unsafe { *wanted };
        self.0
            .iter()
            .find(|(id, index, _)| *id == wanted.cfFormat && *index == wanted.lindex)
            .map(|(.., bytes)| bytes.as_slice())
    }
}

impl IDataObject_Impl for Dragged_Impl {
    fn GetData(&self, wanted: *const FORMATETC) -> Result<STGMEDIUM> {
        let bytes = self.find(wanted).ok_or(DV_E_FORMATETC)?;
        // SAFETY: A block as long as what is copied into it.
        unsafe {
            let block = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), GlobalLock(block).cast(), bytes.len());
            let _ = GlobalUnlock(block);
            Ok(STGMEDIUM {
                tymed: TYMED_HGLOBAL.0 as u32,
                u: STGMEDIUM_0 { hGlobal: block },
                pUnkForRelease: std::mem::ManuallyDrop::new(None),
            })
        }
    }
    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn QueryGetData(&self, wanted: *const FORMATETC) -> HRESULT {
        self.find(wanted).map_or(DV_E_FORMATETC, |_| S_OK)
    }
    fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, _: *mut FORMATETC) -> HRESULT {
        E_NOTIMPL
    }
    fn SetData(&self, _: *const FORMATETC, _: *const STGMEDIUM, _: BOOL) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn EnumFormatEtc(&self, _: u32) -> Result<IEnumFORMATETC> {
        Err(E_NOTIMPL.into())
    }
    fn DAdvise(&self, _: *const FORMATETC, _: u32, _: Ref<IAdviseSink>) -> Result<u32> {
        Err(E_NOTIMPL.into())
    }
    fn DUnadvise(&self, _: u32) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn EnumDAdvise(&self) -> Result<IEnumSTATDATA> {
        Err(E_NOTIMPL.into())
    }
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

/// One file as programs without a file on disk describe it.
fn described(name: &str, contents: &[u8]) -> Vec<Part> {
    let mut group = 1u32.to_le_bytes().to_vec();
    group.extend([0; DESCRIPTOR_NAME]);
    group.extend(wide(name));
    group.resize(4 + DESCRIPTOR, 0);
    vec![
        (registered(CFSTR_FILEDESCRIPTORW), -1, group),
        (registered(CFSTR_FILECONTENTS), 0, contents.to_vec()),
    ]
}

fn page(piece: &str) -> Part {
    let html = format!(
        "Version:0.9\r\nSourceURL:https://a.b/\r\n<html><body>\r\n\
         <!--StartFragment-->{piece}<!--EndFragment-->\r\n</body></html>\0"
    );
    (registered(w!("HTML Format")), -1, html.into_bytes())
}

fn start() -> Result<()> {
    // SAFETY: OLE for this test thread.
    unsafe { OleInitialize(None) }
}

/// Reads what was kept and takes it away again.
fn read_and_remove(taken: &Taken) -> std::io::Result<(String, Vec<u8>)> {
    let path = &taken.files[0];
    let bytes = fs::read(path)?;
    fs::remove_file(path)?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    Ok((name.into_owned(), bytes))
}

#[test]
fn a_picture_from_a_browser_becomes_a_file() -> anyhow::Result<()> {
    start()?;
    let jpg = b"\xff\xd8\xff\xe0 picture";
    let mut parts = described("..\\norbanner prueba: gato.jpg", jpg);
    parts.push(page("<img src=\"https://a.b/gato.jpg\">"));
    parts.push((CF_UNICODETEXT.0, -1, wide("https://a.b/gato.jpg")));
    let data: IDataObject = Dragged(parts).into();
    assert!(holds_any(&data));
    let taken = take(&data);
    assert_eq!((taken.files.len(), &taken.picture), (1, &None));
    let zone = format!("{}:Zone.Identifier", taken.files[0].display());
    assert!(fs::read_to_string(zone)?.contains("ZoneId=3"));
    let (name, bytes) = read_and_remove(&taken)?;
    assert_eq!(name, ".._norbanner prueba_ gato.jpg");
    assert_eq!(bytes, jpg);
    Ok(())
}

#[test]
fn a_picture_that_is_a_link_is_the_picture_not_the_link() -> anyhow::Result<()> {
    start()?;
    let mut parts = described("norbanner prueba enlace.url", b"[InternetShortcut]");
    parts.push(page(
        "<a href=\"https://a.b/x\"><img alt=\"a\" src=\"https://a.b/i?w=1&amp;h=2\"></a>",
    ));
    let taken = take(&Dragged(parts).into());
    assert_eq!(taken.picture.as_deref(), Some("https://a.b/i?w=1&h=2"));
    // The link stays as the way out if the picture cannot be had.
    assert_eq!(read_and_remove(&taken)?.1, b"[InternetShortcut]");
    Ok(())
}

#[test]
fn copied_pixels_become_a_png() -> anyhow::Result<()> {
    start()?;
    // A 2×1 bitmap as it is on the clipboard: red, then blue.
    let mut dib = Vec::new();
    for n in [40u32, 2, 1, 1 | (24 << 16), 0, 8, 0, 0, 0, 0] {
        dib.extend(n.to_le_bytes());
    }
    dib.extend([0, 0, 255, 255, 0, 0, 0, 0]);
    let taken = take(&Dragged(vec![(CF_DIB.0, -1, dib)]).into());
    let (name, bytes) = read_and_remove(&taken)?;
    assert!(name.ends_with(".png"));
    assert_eq!(picture_kind(&bytes), Some("png"));
    let image = norbanner_shell::imagery::decode(&bytes, 16, 100);
    assert_eq!(
        image.map(|i| (i.width, i.height, i.bgra)),
        Some((2, 1, vec![0, 0, 255, 255, 255, 0, 0, 255]))
    );
    Ok(())
}

#[test]
fn text_becomes_a_note() -> anyhow::Result<()> {
    start()?;
    let text = "Norbanner prueba: ñandú\r\nsegunda";
    let parts = vec![
        page("<b>Norbanner</b> prueba"),
        (CF_UNICODETEXT.0, -1, wide(text)),
    ];
    let (name, bytes) = read_and_remove(&take(&Dragged(parts).into()))?;
    assert_eq!(name, "Norbanner prueba_ ñandú.txt");
    assert_eq!(bytes, text.as_bytes());
    let none: IDataObject = Dragged(Vec::new()).into();
    assert!(!holds_any(&none) && take(&none).is_empty());
    Ok(())
}

#[test]
fn a_page_with_words_is_not_a_picture() {
    assert_eq!(only_picture("Hi <img src=\"https://a.b/c.png\">"), None);
    assert_eq!(only_picture("<img src=\"file:///c:/x.png\">"), None);
    assert_eq!(
        only_picture("<IMG data-src='https://no/' src='https://a.b/c.png'/>").as_deref(),
        Some("https://a.b/c.png")
    );
}

#[test]
fn a_picture_written_in_its_link_is_read() -> anyhow::Result<()> {
    let path = fetch("data:image/gif;base64,R0lGODlhAQABAAAAACw=");
    let bytes = path.as_ref().map(fs::read).transpose()?;
    if let Some(path) = path {
        fs::remove_file(path)?;
    }
    assert_eq!(bytes.as_deref(), Some(&b"GIF89a\x01\0\x01\0\0\0\0,"[..]));
    assert_eq!(fetch("data:text/html;base64,PGI+"), None);
    assert_eq!(fetch("https://user@a.b/c.png"), None);
    Ok(())
}

#[test]
fn names_are_ones_windows_takes() {
    assert_eq!(safe_name("a/b\\c?.png"), "a_b_c_.png");
    assert_eq!(safe_name("con.txt"), "_con.txt");
    assert_eq!(safe_name(".txt"), "_.txt");
    assert_eq!(safe_name("x. "), "x");
    assert_eq!(safe_name(&"ñ".repeat(300)).chars().count(), 100);
}

/// Needs the network: a real picture, and a page that is not one.
#[test]
#[ignore = "fetches a picture from the internet"]
fn a_picture_is_fetched_from_its_link() -> anyhow::Result<()> {
    let path = fetch("https://www.rust-lang.org/logos/rust-logo-128x128.png?x=1#y")
        .ok_or_else(|| anyhow::anyhow!("nothing fetched"))?;
    let name = path.file_name().unwrap_or_default().to_owned();
    let bytes = fs::read(&path)?;
    fs::remove_file(path)?;
    assert_eq!(name, "rust-logo-128x128.png");
    assert_eq!(picture_kind(&bytes), Some("png"));
    assert_eq!(fetch("https://www.rust-lang.org/"), None);
    Ok(())
}
