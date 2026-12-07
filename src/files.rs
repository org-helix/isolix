//! Where files come from and go to: the system's dialogs on desktop. Android has none here,
//! so everything lives in Download/isolix, which any file manager shows.

#[cfg(any(target_os = "android", test))]
use std::path::Path;
use std::path::PathBuf;

pub const ANDROID: bool = cfg!(target_os = "android");
const ANDROID_DIR: &str = "/storage/emulated/0/Download/isolix";

/// `dir/name`, or `name-2`, `name-3`… : saving a new diagram never replaces another one.
#[cfg(any(target_os = "android", test))]
fn unused(dir: &Path, name: &str) -> PathBuf {
    let (stem, extension) = name.rsplit_once('.').unwrap_or((name, ""));
    let mut path = dir.join(name);
    let mut n = 1;
    while path.exists() {
        n += 1;
        path = dir.join(format!("{stem}-{n}.{extension}"));
    }
    path
}

/// Where to write a new file called `name`; `None` when the user gave up.
pub fn save_as(name: &str, filter: &str, extension: &str) -> Option<PathBuf> {
    #[cfg(not(target_os = "android"))]
    {
        let mut path = rfd::FileDialog::new()
            .add_filter(filter, &[extension])
            .set_file_name(name)
            .save_file()?;
        if path.extension().is_none() {
            path.set_extension(extension);
        }
        Some(path)
    }
    #[cfg(target_os = "android")]
    {
        let _ = (filter, extension);
        // A failure shows up as the error of the write that follows.
        let _ = std::fs::create_dir_all(ANDROID_DIR);
        Some(unused(Path::new(ANDROID_DIR), name))
    }
}

/// The file chosen in the system's dialog. Android lists [`saved`] in the app instead.
pub fn pick(filter: &str, extension: &str) -> Option<PathBuf> {
    #[cfg(not(target_os = "android"))]
    {
        rfd::FileDialog::new()
            .add_filter(filter, &[extension])
            .add_filter(crate::i18n::tr("Tous les fichiers", "All files"), &["*"])
            .pick_file()
    }
    #[cfg(target_os = "android")]
    {
        let _ = (filter, extension);
        None
    }
}

/// The diagrams of the Android folder, by name.
pub fn saved(extension: &str) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(ANDROID_DIR)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == extension))
        .collect();
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_file_never_takes_an_existing_name() {
        let dir = std::env::temp_dir().join(format!("isolix-names-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(unused(&dir, "a.isolix"), dir.join("a.isolix"));
        std::fs::write(dir.join("a.isolix"), "").unwrap();
        assert_eq!(unused(&dir, "a.isolix"), dir.join("a-2.isolix"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
