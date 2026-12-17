//! Offline installation of the pinned, shared VIctory radio bridge.
//! The ASI is copied as data and never loaded into the Vibefy process.
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

const BRIDGE: &[u8] = include_bytes!("../mods/vibefy-radio/vi_radio.asi");
pub const LICENSE: &str = include_str!("../mods/vibefy-radio/LICENSE-vi_radio.txt");

pub fn default_root() -> Option<std::path::PathBuf> {
    let path = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("VIctoryBogdy");
    (path.is_absolute() && radio_root(&path)).then_some(path)
}

fn radio_root(dir: &Path) -> bool {
    // The launcher may live elsewhere or have a different filename.
    if dir
        .file_name()
        .is_some_and(|s| s.eq_ignore_ascii_case("VIctoryBogdy"))
    {
        return dir.is_dir();
    }
    ["victory-amd.exe", "victory.exe"]
        .iter()
        .any(|name| dir.join(name).is_file())
}

// Resolve inside the picker worker. Never use the game content folder as a
// substitute for the launcher's ASI directory.
pub fn destination(dir: &Path) -> io::Result<std::path::PathBuf> {
    let folder = if radio_root(dir) {
        dir.join("mods")
    } else if dir
        .file_name()
        .is_some_and(|s| s.eq_ignore_ascii_case("mods"))
        && dir.parent().is_some_and(radio_root)
    {
        dir.to_owned()
    } else {
        return Err(io::Error::other(
            "Choose VIctoryBogdy, its mods folder, or a supported VIctory launcher folder.",
        ));
    };
    match fs::symlink_metadata(&folder) {
        Ok(info) if info.is_dir() && !info.is_symlink() => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        _ => {
            return Err(io::Error::other(
                "The mods path is not a regular directory.",
            ));
        }
    }
    Ok(folder)
}

pub fn installed(folder: &Path) -> bool {
    let file = folder.join("vi_radio.asi");
    fs::symlink_metadata(&file).is_ok_and(|m| m.is_file() && m.len() == BRIDGE.len() as u64)
        && fs::read(file).is_ok_and(|b| b == BRIDGE)
}

pub fn install(folder: &Path) -> io::Result<bool> {
    let verified = destination(folder)?;
    if verified != folder {
        return Err(io::Error::other("Confirm the launcher mods folder first."));
    }
    if !folder.exists() {
        fs::create_dir(folder)?;
    }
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
    fn standard_profile_does_not_require_a_launcher_exe() {
        let base = std::env::temp_dir().join(format!("vibefy-profile-test-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let root = base.join("AppData/Local/VIctoryBogdy");
        let mods = root.join("mods");
        fs::create_dir_all(&mods).unwrap();
        let other = base.join("unrelated/mods");
        fs::create_dir_all(&other).unwrap();
        let result = destination(&mods);

        assert_eq!(result.unwrap(), mods);
        assert_eq!(destination(&root).unwrap(), mods);
        assert!(destination(&other).is_err());
        assert!(install(&mods).unwrap());
        assert!(installed(&mods));
        assert!(!install(&mods).unwrap());
        assert!(!mods.join("mods").exists());
        fs::remove_dir_all(base).unwrap();
    }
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

        let root = folder;
        assert!(destination(&root).is_err());
        assert!(install(&root).is_err());
        let exe = root.join("victory-amd.exe");
        fs::write(&exe, b"test").unwrap();
        let folder = destination(&root).unwrap();
        assert_eq!(folder, root.join("mods"));
        assert!(!folder.exists());
        assert!(!installed(&folder));
        let path = folder.join("vi_radio.asi");
        assert!(install(&folder).unwrap());
        assert_eq!(fs::read(&path).unwrap().as_slice(), BRIDGE);
        assert!(installed(&folder));
        assert_eq!(destination(&folder).unwrap(), folder);
        assert!(!install(&folder).unwrap());
        fs::write(&path, b"existing plugin").unwrap();
        assert_eq!(
            install(&folder).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(&path).unwrap(), b"existing plugin");
        fs::remove_file(path).unwrap();
        fs::remove_dir(folder).unwrap();
        fs::remove_file(exe).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
