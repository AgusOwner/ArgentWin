//! The fonts installed on the computer, for the family pickers.

/// Every family the system knows, sorted as the pickers show them.
#[tauri::command]
pub fn list_fonts() -> Vec<String> {
    argentwin_shell::user_fonts::all_installed()
}

use std::sync::Mutex;

use argentwin_shell::google_fonts::{self, Family};

/// The Google Fonts catalogue, once read in this session.
static CATALOGUE: Mutex<Option<Vec<Family>>> = Mutex::new(None);

fn with_catalogue<R>(f: impl FnOnce(&[Family]) -> R) -> Result<R, String> {
    let mut cached = CATALOGUE
        .lock()
        .map_err(|_| "catalogue unavailable".to_string())?;
    if cached.is_none() {
        *cached = Some(google_fonts::catalogue()?);
    }
    Ok(f(cached.as_deref().unwrap_or_default()))
}

/// Google Fonts families whose name holds `query` (the most used first, at
/// most 60), each with whether it is installed already.
#[tauri::command]
pub async fn search_google_fonts(query: String) -> Result<Vec<(Family, bool)>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let installed = argentwin_shell::user_fonts::all_installed();
        let query = query.trim().to_lowercase();
        with_catalogue(|families| {
            families
                .iter()
                .filter(|f| query.is_empty() || f.name.to_lowercase().contains(&query))
                .take(60)
                .map(|f| {
                    let here = installed.iter().any(|n| n.eq_ignore_ascii_case(&f.name));
                    (f.clone(), here)
                })
                .collect()
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Downloads the Google Fonts family `name` and installs it for this user.
#[tauri::command]
pub async fn install_google_font(name: String) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let family = with_catalogue(|families| families.iter().find(|f| f.name == name).cloned())?
            .ok_or_else(|| format!("{name} is not in Google Fonts"))?;
        google_fonts::install(&family)
    })
    .await
    .map_err(|e| e.to_string())?
}
