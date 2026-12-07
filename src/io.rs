//! `.isolix` files: JSON with a format tag and version, so future versions can migrate.
//! The same text goes through the clipboard on copy and paste.

use crate::model::Diagram;
use crate::tf;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const EXTENSION: &str = "isolix";
const FORMAT: &str = "isolix";
const VERSION: u32 = 1;
const MAX_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct File {
    format: String,
    version: u32,
    diagram: Diagram,
}

pub fn to_string(diagram: &Diagram) -> String {
    let file = File {
        format: FORMAT.into(),
        version: VERSION,
        diagram: diagram.clone(),
    };
    serde_json::to_string_pretty(&file).expect("a diagram is always serialisable")
}

pub fn from_str(text: &str) -> Result<Diagram, String> {
    let file: File = serde_json::from_str(text).map_err(|e| {
        tf!(
            "Ce n'est pas un fichier isolix valide : {e}",
            "Not a valid isolix file: {e}"
        )
    })?;
    if file.format != FORMAT {
        let format = &file.format;
        return Err(tf!(
            "Format de fichier inconnu « {format} ».",
            "Unknown file format \"{format}\"."
        ));
    }
    if file.version > VERSION {
        let v = file.version;
        return Err(tf!(
            "Ce fichier vient d'une version plus récente d'isolix (format v{v}). Mettez isolix à jour.",
            "This file was made by a newer isolix (format v{v}). Please update."
        ));
    }
    file.diagram.validate()?;
    Ok(file.diagram)
}

/// Writes next to the file first, then renames: a failed save keeps the old file.
pub fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(".tmp");
    let temp = Path::new(&temp);
    std::fs::write(temp, bytes)
        .and_then(|()| std::fs::rename(temp, path))
        .map_err(|e| {
            let p = path.display();
            tf!(
                "Impossible d'enregistrer {p} : {e}",
                "Couldn't save {p}: {e}"
            )
        })
}

pub fn load(path: &Path) -> Result<Diagram, String> {
    let p = path.display();
    let fail = |e: std::io::Error| tf!("Impossible d'ouvrir {p} : {e}", "Couldn't open {p}: {e}");
    if std::fs::metadata(path).map_err(fail)?.len() > MAX_BYTES {
        return Err(tf!("{p} est trop volumineux.", "{p} is too large."));
    }
    from_str(&std::fs::read_to_string(path).map_err(fail)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_on_disk() {
        let d = crate::example::build();
        let dir = std::env::temp_dir().join(format!("isolix-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.isolix");
        write(&path, to_string(&d).as_bytes()).unwrap();
        write(&path, to_string(&d).as_bytes()).unwrap();
        assert_eq!(load(&path).unwrap(), d);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rejects_foreign_future_and_broken_files() {
        let empty = r#""diagram":{"next_id":0,"nodes":[],"links":[],"zones":[],"texts":[]}"#;
        let file = |f: &str, v: u32| format!(r#"{{"format":"{f}","version":{v},{empty}}}"#);
        assert!(from_str(&file("isolix", 1)).is_ok());
        assert!(from_str(&file("other", 1)).is_err());
        assert!(from_str(&file("isolix", 99)).is_err());
        assert!(from_str("{}").is_err());
        let dangling = r#"{"format":"isolix","version":1,"diagram":{"next_id":1,"nodes":[],
            "links":[{"id":1,"from":7,"to":8,"dashed":false,"arrows":"End","label":"","flip":false}],
            "zones":[],"texts":[]}}"#;
        assert!(from_str(dangling).is_err());
    }
}
