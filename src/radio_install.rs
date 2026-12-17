//! Offline installation of the pinned, shared VIctory radio bridge.
//! The ASI is copied as data and never loaded into the Vibefy process.
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

const BRIDGE: &[u8] = include_bytes!("../mods/vibefy-radio/vi_radio.asi");
pub const LICENSE: &str = include_str!("../mods/vibefy-radio/LICENSE-vi_radio.txt");

pub fn install(folder: &Path) -> io::Result<bool> {
    let path = folder.join("vi_radio.asi");
    match fs::symlink_metadata(&path) {
        Ok(info) => {
            if info.is_file() && info.len() == BRIDGE.len() as u64 && fs::read(&path)? == BRIDGE {
                return Ok(false);
            }
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "A different vi_radio.asi is already there. Move it outside the mods folder first.",
            ));
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    // Stage alongside the target. Windows rename replaces existing files,
    // so publish with a no-clobber hard link instead.
    let tmp = folder.join(format!(".vibefy-radio-{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    let result = file.write_all(BRIDGE).and_then(|_| file.sync_all());
    drop(file);
    let result = result.and_then(|_| fs::hard_link(&tmp, &path));
    let _ = fs::remove_file(tmp);
    // FAT/exFAT game drives cannot publish a hard link. Exclusive creation
    // still guarantees that another user's existing plugin remains intact.
    if let Err(e) = &result
        && (e.kind() == io::ErrorKind::Unsupported || matches!(e.raw_os_error(), Some(1 | 50)))
    {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        let copied = file.write_all(BRIDGE).and_then(|_| file.sync_all());
        drop(file);
        if copied.is_err() {
            let _ = fs::remove_file(&path);
        }
        return copied.map(|_| true);
    }
    result.map(|_| true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chosen_folder_only_and_no_overwrite() {
        let folder = std::env::temp_dir().join(format!(
            "vibefy-radio-folder-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&folder).unwrap();
        let path = folder.join("vi_radio.asi");
        assert!(install(&folder).unwrap());
        assert_eq!(fs::read(&path).unwrap().as_slice(), BRIDGE);
        assert!(!install(&folder).unwrap());
        fs::write(&path, b"existing plugin").unwrap();
        assert_eq!(
            install(&folder).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(&path).unwrap(), b"existing plugin");
        fs::remove_file(path).unwrap();
        fs::remove_dir(folder).unwrap();
    }
}
