//! The dashboard's shelf: files dropped on it stay at hand until they are
//! taken off, and can be dragged from it to a folder or another app. It
//! keeps where the files are, not copies: the originals never move. Only a
//! file dragged out of a temporary folder (an attachment, a zip) is copied,
//! as its original is about to go, and what is no file at all (a browser's
//! picture, a piece of text) becomes one (see `crate::draft`).

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use norbanner_shell::icons::IconImage;

/// How many files it holds; the oldest leaves first.
const MOST: usize = 60;
/// The largest temporary file worth a copy of its own.
const LARGEST_COPY: u64 = 256 * 1024 * 1024;

#[derive(Default)]
pub struct Shelf {
    /// Newest first.
    pub items: Vec<PathBuf>,
    /// Pictures of the image files.
    pub thumbs: HashMap<PathBuf, Arc<IconImage>>,
    /// Files are being dragged over the dashboard.
    pub receiving: bool,
    /// The first file that shows, when they do not all fit.
    pub first: usize,
}

impl Shelf {
    fn folder() -> PathBuf {
        norbanner_config::data_dir().join("shelf")
    }

    fn file() -> PathBuf {
        Self::folder().join("shelf.json")
    }

    pub fn load() -> Self {
        let items: Vec<PathBuf> = fs::read_to_string(Self::file())
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self {
            items,
            ..Self::default()
        }
    }

    /// Through a temporary file, so a crash halfway leaves the old list.
    pub fn save(&self) {
        let folder = Self::folder();
        let Ok(text) = serde_json::to_string_pretty(&self.items) else {
            return;
        };
        let temporary = folder.join("shelf.json.tmp");
        if fs::create_dir_all(&folder).is_ok() && fs::write(&temporary, text).is_ok() {
            let _ = fs::rename(&temporary, Self::file());
        }
    }

    /// Puts files on the shelf, first; one already there comes forward.
    pub fn add(&mut self, paths: Vec<PathBuf>) {
        for path in paths.into_iter().rev() {
            self.items.retain(|kept| *kept != path);
            self.items.insert(0, path);
        }
        for gone in self.items.split_off(self.items.len().min(MOST)) {
            self.forget(&gone);
        }
        self.first = 0;
    }

    /// Takes a file off the shelf; the file itself stays where it is.
    pub fn remove(&mut self, path: &Path) {
        self.items.retain(|kept| kept != path);
        self.forget(path);
        self.first = self.first.min(self.items.len().saturating_sub(1));
    }

    pub fn clear(&mut self) {
        for path in std::mem::take(&mut self.items) {
            self.forget(&path);
        }
        self.first = 0;
    }

    /// The copy the shelf made for itself goes with its item.
    fn forget(&mut self, path: &Path) {
        self.thumbs.remove(path);
        if path.parent() == Some(Self::folder().as_path()) {
            let _ = fs::remove_file(path);
        }
    }
}

/// Whether the file's picture can be shown.
pub fn is_picture(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        [
            "png", "jpg", "jpeg", "jfif", "bmp", "gif", "webp", "ico", "tif", "tiff",
        ]
        .contains(&e.to_ascii_lowercase().as_str())
    })
}

/// A file in a temporary folder is copied to the shelf's own; any other is
/// kept where it is.
pub fn settle(path: PathBuf) -> PathBuf {
    if !path.starts_with(std::env::temp_dir()) {
        return path;
    }
    let small = fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= LARGEST_COPY);
    let Some(name) = path.file_name().filter(|_| small) else {
        return path;
    };
    let folder = Shelf::folder();
    let target = free_name(&folder, Path::new(name));
    if fs::create_dir_all(&folder).is_ok() && fs::copy(&path, &target).is_ok() {
        target
    } else {
        path
    }
}

/// Writes something that is not a file yet into the shelf's folder; the copy
/// goes when it is taken off. `foreign`: another program made it, so Windows
/// is told it may come from the internet.
pub fn keep(name: &str, bytes: &[u8], foreign: bool) -> Option<PathBuf> {
    let folder = Shelf::folder();
    fs::create_dir_all(&folder).ok()?;
    let target = free_name(&folder, Path::new(&crate::draft::safe_name(name)));
    fs::write(&target, bytes).ok()?;
    if foreign {
        crate::draft::mark_from_internet(&target);
    }
    Some(target)
}

/// `name` in `folder`, numbered when taken.
fn free_name(folder: &Path, name: &Path) -> PathBuf {
    let first = folder.join(name);
    if !first.exists() {
        return first;
    }
    let stem = name.file_stem().unwrap_or_default().to_string_lossy();
    let end = name
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    (2..)
        .map(|n| folder.join(format!("{stem} ({n}){end}")))
        .find(|p| !p.exists())
        .unwrap_or(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_go_first_once_and_leave() {
        let mut shelf = Shelf::default();
        shelf.add(vec!["C:/a.txt".into(), "C:/b.txt".into()]);
        shelf.add(vec!["C:/c.txt".into(), "C:/a.txt".into()]);
        let names: Vec<_> = shelf
            .items
            .iter()
            .map(|p| p.to_str().unwrap_or(""))
            .collect();
        assert_eq!(names, ["C:/c.txt", "C:/a.txt", "C:/b.txt"]);
        shelf.first = 2;
        shelf.remove(Path::new("C:/a.txt"));
        assert_eq!((shelf.items.len(), shelf.first), (2, 1));
        shelf.clear();
        assert!(shelf.items.is_empty());
    }

    #[test]
    fn the_oldest_files_leave_a_full_shelf() {
        let mut shelf = Shelf::default();
        for n in 0..MOST + 5 {
            shelf.add(vec![format!("C:/{n}").into()]);
        }
        assert_eq!(shelf.items.len(), MOST);
        assert_eq!(shelf.items[0], PathBuf::from(format!("C:/{}", MOST + 4)));
    }

    #[test]
    fn pictures_are_told_by_extension() {
        assert!(is_picture(Path::new("C:/Foto.JPG")));
        assert!(!is_picture(Path::new("C:/notas.txt")));
    }
}
