//! Google Fonts: the catalogue of families (from fonts.google.com, no key
//! needed, kept a week on disk) and installing one for this user, as
//! Windows' own "Install" does, so ArgentWin and every app can use it.

use std::{
    env, fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use windows::{
    Win32::{
        Foundation::{LPARAM, WPARAM},
        Graphics::Gdi::AddFontResourceW,
        Networking::WinHttp::{
            INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
            WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle,
            WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
            WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
            WinHttpSetTimeouts,
        },
        System::Registry::{
            HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegOpenKeyExW,
            RegSetValueExW,
        },
        UI::WindowsAndMessaging::{
            HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_FONTCHANGE,
        },
    },
    core::{HSTRING, PCWSTR, w},
};

/// A user agent Google answers with TrueType files (what GDI installs).
const AGENT: PCWSTR = w!("ArgentWin (https://github.com/AgusOwner/ArgentWin)");
/// The catalogue is about 3 MB; a font file rarely passes a few MB.
const MAX_BYTES: usize = 16 * 1024 * 1024;
/// How long the saved catalogue is used before it is fetched again.
const CATALOGUE_AGE: Duration = Duration::from_secs(7 * 24 * 3600);
/// Weights installed, those the family has.
const WEIGHTS: [u16; 4] = [400, 500, 600, 700];

/// One family of the catalogue.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Family {
    pub name: String,
    /// Sans Serif, Serif, Display, Handwriting or Monospace.
    pub category: String,
    /// Upright weights it comes in.
    pub weights: Vec<u16>,
    /// Rank by use (1 is the most used).
    pub popularity: u32,
}

struct Handle(*mut core::ffi::c_void);

impl Handle {
    fn new(raw: *mut core::ffi::c_void) -> Option<Self> {
        (!raw.is_null()).then_some(Self(raw))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: The handle came from WinHTTP and is closed once.
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

/// The body of `https://host/path`, if it answers 200 with no more than
/// `max` bytes.
pub(crate) fn get(host: &str, path: &str, max: usize) -> Result<Vec<u8>, String> {
    let fail = || format!("could not reach {host}");
    // SAFETY: Plain WinHTTP calls on handles owned by this function; each
    // buffer outlives the call that fills it.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            AGENT,
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))
        .ok_or_else(fail)?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 30_000).map_err(|_| fail())?;
        let host_name = HSTRING::from(host);
        let connection = Handle::new(WinHttpConnect(
            session.0,
            &host_name,
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ))
        .ok_or_else(fail)?;
        let object = HSTRING::from(path);
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            &object,
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))
        .ok_or_else(fail)?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(|_| fail())?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(|_| fail())?;
        let mut status = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &raw mut size,
            std::ptr::null_mut(),
        )
        .map_err(|_| fail())?;
        if status != 200 {
            return Err(format!("{host} answered {status}"));
        }
        let mut body = Vec::new();
        loop {
            let mut available = 0u32;
            WinHttpQueryDataAvailable(request.0, &raw mut available).map_err(|_| fail())?;
            if available == 0 {
                break;
            }
            let start = body.len();
            if start + available as usize > max {
                return Err(format!("{host} sent too much"));
            }
            body.resize(start + available as usize, 0);
            let mut read = 0u32;
            WinHttpReadData(
                request.0,
                body[start..].as_mut_ptr().cast(),
                available,
                &raw mut read,
            )
            .map_err(|_| fail())?;
            body.truncate(start + read as usize);
        }
        Ok(body)
    }
}

fn catalogue_file() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default())
        .join("ArgentWin")
        .join("google-fonts.json")
}

/// The families of fonts.google.com's own metadata (it starts with `)]}'`
/// to keep browsers from running it).
fn parse_catalogue(body: &[u8]) -> Result<Vec<Family>, String> {
    let text = String::from_utf8_lossy(body);
    let json = text.trim_start_matches(")]}'").trim_start();
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("unreadable catalogue: {e}"))?;
    let list = value
        .get("familyMetadataList")
        .and_then(serde_json::Value::as_array)
        .ok_or("no families in the catalogue")?;
    let mut families: Vec<Family> = list
        .iter()
        .filter_map(|f| {
            let name = f.get("family")?.as_str()?.to_string();
            let category = f
                .get("category")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .to_string();
            let mut weights: Vec<u16> = f
                .get("fonts")?
                .as_object()?
                .keys()
                .filter_map(|k| k.parse().ok())
                .collect();
            weights.sort_unstable();
            let popularity = f
                .get("popularity")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(u64::from(u32::MAX)) as u32;
            (!weights.is_empty()).then_some(Family {
                name,
                category,
                weights,
                popularity,
            })
        })
        .collect();
    families.sort_by_key(|f| f.popularity);
    Ok(families)
}

/// Every Google Fonts family, the most used first: the saved copy when it
/// is less than a week old, else fetched (and saved) again.
pub fn catalogue() -> Result<Vec<Family>, String> {
    let file = catalogue_file();
    let fresh = fs::metadata(&file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|at| SystemTime::now().duration_since(at).ok())
        .is_some_and(|age| age < CATALOGUE_AGE);
    if fresh
        && let Some(saved) = fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice::<Vec<Family>>(&b).ok())
            .filter(|f| !f.is_empty())
    {
        return Ok(saved);
    }
    match get("fonts.google.com", "/metadata/fonts", MAX_BYTES).and_then(|b| parse_catalogue(&b)) {
        Ok(families) => {
            if let Some(dir) = file.parent() {
                let _ = fs::create_dir_all(dir);
            }
            if let Ok(bytes) = serde_json::to_vec(&families) {
                let _ = fs::write(&file, bytes);
            }
            Ok(families)
        }
        // Offline: an old copy is better than none.
        Err(error) => fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice::<Vec<Family>>(&b).ok())
            .filter(|f| !f.is_empty())
            .ok_or(error),
    }
}

/// The `url(...)` of each `@font-face` in Google's CSS, with its weight.
fn font_urls(css: &str) -> Vec<(u16, String)> {
    let mut found = Vec::new();
    for face in css.split("@font-face").skip(1) {
        let weight = face
            .split("font-weight:")
            .nth(1)
            .and_then(|r| r.trim_start().split(';').next())
            .and_then(|w| w.trim().parse().ok())
            .unwrap_or(400);
        if let Some(url) = face
            .split("url(")
            .nth(1)
            .and_then(|r| r.split(')').next())
            .filter(|u| u.starts_with("https://fonts.gstatic.com/"))
        {
            found.push((weight, url.to_string()));
        }
    }
    found
}

/// The name Windows lists a weight under.
fn weight_name(weight: u16) -> &'static str {
    match weight {
        100 => "Thin",
        200 => "ExtraLight",
        300 => "Light",
        500 => "Medium",
        600 => "SemiBold",
        700 => "Bold",
        800 => "ExtraBold",
        900 => "Black",
        _ => "Regular",
    }
}

/// A file name of letters, digits and dashes only.
fn file_stem(family: &str) -> String {
    family
        .chars()
        .filter_map(|c| match c {
            c if c.is_ascii_alphanumeric() => Some(c),
            ' ' | '-' | '_' => Some('-'),
            _ => None,
        })
        .collect()
}

/// Installs `family` for this user (its regular to bold weights) and
/// returns how many files were installed.
pub fn install(family: &Family) -> Result<usize, String> {
    let weights: Vec<String> = WEIGHTS
        .iter()
        .filter(|w| family.weights.contains(w))
        .map(u16::to_string)
        .collect();
    let query = family.name.replace(' ', "+");
    let path = if weights.is_empty() {
        format!("/css2?family={query}")
    } else {
        format!("/css2?family={query}:wght@{}", weights.join(";"))
    };
    let css = String::from_utf8_lossy(&get("fonts.googleapis.com", &path, MAX_BYTES)?).into_owned();
    let urls = font_urls(&css);
    if urls.is_empty() {
        return Err(format!("{} has no font files to install", family.name));
    }
    let folder = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("no LOCALAPPDATA")?)
        .join("Microsoft")
        .join("Windows")
        .join("Fonts");
    fs::create_dir_all(&folder).map_err(|e| format!("could not make the fonts folder: {e}"))?;
    let stem = file_stem(&family.name);
    let mut installed = 0;
    for (weight, url) in urls {
        let Some(rest) = url.strip_prefix("https://fonts.gstatic.com") else {
            continue;
        };
        let bytes = get("fonts.gstatic.com", rest, MAX_BYTES)?;
        let file = folder.join(format!("{stem}-{}.ttf", weight_name(weight)));
        fs::write(&file, &bytes).map_err(|e| format!("could not save {}: {e}", file.display()))?;
        register(
            &format!("{} {} (TrueType)", family.name, weight_name(weight)),
            &file,
        )?;
        installed += 1;
    }
    // Every app learns the fonts changed.
    // SAFETY: A broadcast that gives up on windows that do not answer.
    unsafe {
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_FONTCHANGE,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            1000,
            None,
        );
    }
    Ok(installed)
}

/// Lists the font file under this user's fonts, as Windows' "Install" does,
/// and loads it for this session.
fn register(name: &str, file: &Path) -> Result<(), String> {
    let path = HSTRING::from(file.as_os_str());
    // SAFETY: Writes one string value to a key opened and closed here; the
    // data is the UTF-16 path with its terminator.
    unsafe {
        let mut key = HKEY::default();
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows NT\CurrentVersion\Fonts"),
            None,
            KEY_SET_VALUE,
            &raw mut key,
        )
        .ok()
        .map_err(|e| format!("could not open the fonts list: {e}"))?;
        let wide: Vec<u16> = file
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let data = std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2);
        let written = RegSetValueExW(key, &HSTRING::from(name), None, REG_SZ, Some(data));
        let _ = RegCloseKey(key);
        written
            .ok()
            .map_err(|e| format!("could not list the font: {e}"))?;
        AddFontResourceW(&path);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_catalogue() {
        let body = br#")]}'
{"familyMetadataList":[
 {"family":"Roboto","category":"Sans Serif","fonts":{"400":{},"700":{},"400i":{}},"popularity":2},
 {"family":"Inter","category":"Sans Serif","fonts":{"100":{},"900":{}},"popularity":1}
]}"#;
        let families = parse_catalogue(body).unwrap_or_default();
        assert_eq!(families.len(), 2);
        assert_eq!(families[0].name, "Inter");
        assert_eq!(families[1].weights, vec![400, 700]);
    }

    #[test]
    fn finds_the_font_files() {
        let css = "@font-face {\n  font-family: 'Inter';\n  font-weight: 400;\n  src: url(https://fonts.gstatic.com/s/inter/a.ttf) format('truetype');\n}\n@font-face {\n  font-weight: 700;\n  src: url(https://fonts.gstatic.com/s/inter/b.ttf) format('truetype');\n}";
        let urls = font_urls(css);
        assert_eq!(urls.len(), 2);
        assert_eq!(
            urls[1],
            (700, "https://fonts.gstatic.com/s/inter/b.ttf".into())
        );
        assert_eq!(file_stem("Noto Sans JP!"), "Noto-Sans-JP");
    }

    /// `cargo test -p argentwin-shell -- --ignored catalogue_online`
    #[test]
    #[ignore = "needs the network"]
    fn catalogue_online() {
        let families = catalogue().unwrap_or_else(|e| {
            println!("{e}");
            Vec::new()
        });
        println!("{} families", families.len());
        assert!(families.len() > 1000);
    }
}
