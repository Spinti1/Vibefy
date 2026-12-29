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
    (path.is_absolute() && path.is_dir()).then_some(path)
}

// The Bogdy launcher's shared mods directory is not the engine's ASI directory.
// Follow the selected version in the custom library first, then the default.
fn engine(dir: &Path) -> bool {
    [
        "victory-amd.exe",
        "victory.exe",
        "vodka.exe",
        "vodka-continued.exe",
        "vodka-znver5.exe",
        "larpcity.exe",
    ]
    .iter()
    .any(|name| dir.join(name).is_file())
}
fn named(dir: &Path, name: &str) -> bool {
    dir.file_name()
        .is_some_and(|s| s.eq_ignore_ascii_case(name))
}
fn valid_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 48
        && tag.starts_with('v')
        && !tag.ends_with('.')
        && tag
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'.'))
}
fn resolve_profile(profile: &Path) -> io::Result<std::path::PathBuf> {
    let launcher = profile.join("launcher");
    let config = launcher.join("config.json");
    let mut roots = Vec::new();
    let mut selected = String::new();
    if config.try_exists()? {
        let f = fs::File::open(&config)?;
        if f.metadata()?.len() > 2_097_152 {
            return Err(io::Error::other("Bogdy configuration too large."));
        }
        let settings: serde_json::Value = serde_json::from_reader(f).map_err(|_| {
            io::Error::other(
                "Cannot read Bogdy settings. Select the installed version folder manually.",
            )
        })?;
        selected = settings["selected"]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_owned();
        if let Some(path) = settings["install_dir"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let root = Path::new(path);
            if root.is_absolute() && !path.starts_with(['\\', '/']) {
                roots.push(root.to_owned());
            }
        }
    }
    roots.push(launcher.join("versions"));
    if !selected.is_empty() {
        if !valid_tag(&selected) {
            return Err(io::Error::other(
                "Invalid Bogdy version. Select the engine folder manually.",
            ));
        }
        for root in &roots {
            let path = root.join(&selected);
            if engine(&path) {
                return Ok(path);
            }
        }
        return Err(io::Error::other(format!(
            "Bogdy {selected} is not installed. Choose the folder containing victory-amd.exe."
        )));
    }
    let mut only = None;
    for root in roots {
        if !root.try_exists()? {
            continue;
        }
        for entry in fs::read_dir(root)? {
            let path = entry?.path();
            if path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(valid_tag)
                && engine(&path)
            {
                if only
                    .as_ref()
                    .is_some_and(|p: &std::path::PathBuf| p.file_name() != path.file_name())
                {
                    return Err(io::Error::other(
                        "Several Bogdy versions found. Select the version in the launcher or choose its folder.",
                    ));
                }
                only.get_or_insert(path);
            }
        }
    }
    if let Some(path) = only {
        return Ok(path);
    }
    if launcher.is_dir() && !engine(profile) {
        return Err(io::Error::other(
            "Install a game version in Bogdy or select its engine folder.",
        ));
    }
    Ok(profile.to_owned())
}

pub fn default_mods() -> io::Result<Option<std::path::PathBuf>> {
    default_root().map(|p| destination(&p)).transpose()
}

pub fn destination(dir: &Path) -> io::Result<std::path::PathBuf> {
    let mut root = if named(dir, "mods")
        || (named(dir, "launcher") && dir.parent().is_some_and(|p| named(p, "VIctoryBogdy")))
    {
        dir.parent().unwrap_or(dir)
    } else {
        dir
    };
    if named(root, "versions") && root.parent().is_some_and(|p| named(p, "launcher")) {
        root = root.parent().and_then(Path::parent).unwrap_or(root);
    }
    let folder = if named(root, "VIctoryBogdy") && root.is_dir() {
        resolve_profile(root)?.join("mods")
    } else if engine(root)
        || (root.is_dir()
            && (named(dir, "mods")
                || root.join("mods").is_dir()
                || fs::read_dir(root)?.flatten().any(|entry| {
                    let path = entry.path();
                    path.extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
                        && path.is_file()
                })))
    {
        root.join("mods")
    } else {
        return Err(io::Error::other(
            "Choose the game folder containing the executable or its mods folder.",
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

// The companion is an independent copy. Never replace a foreign executable.
#[cfg(not(test))]
fn install_companion(folder: &Path) -> io::Result<()> {
    let dir = folder.join("VibefyRadio");
    if !dir.exists() {
        fs::create_dir(&dir)?
    }
    let info = fs::symlink_metadata(&dir)?;
    use std::os::windows::fs::MetadataExt;
    if !info.is_dir() || info.file_attributes() & 0x400 != 0 {
        return Err(io::Error::other("Invalid radio folder"));
    }
    let exe = std::env::current_exe()?;
    for (from, name) in [
        (exe.clone(), "VibefyRadio.exe"),
        (exe.with_file_name("yt-dlp.exe"), "yt-dlp.exe"),
    ] {
        let to = dir.join(name);
        if to.exists() {
            if !fs::symlink_metadata(&to)?.is_file() || fs::read(&to)? != fs::read(&from)? {
                return Err(io::Error::other(
                    "Use the full Vibefy gta 6 radio package to update the existing player.",
                ));
            }
            continue;
        }
        let mut src = fs::File::open(from)?;
        let mut dest = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&to)?;
        let result = io::copy(&mut src, &mut dest).and_then(|_| dest.sync_all());
        drop(dest);
        if let Err(e) = result {
            let _ = fs::remove_file(to);
            return Err(e);
        }
    }
    Ok(())
}

#[cfg(test)]
fn installed(folder: &Path) -> bool { station_installed(folder,false) }
pub fn station_installed(folder: &Path, cuts: bool) -> bool {
    #[cfg(not(test))]
    if !folder.join("VibefyRadio/VibefyRadio.exe").is_file()
        || !folder.join("VibefyRadio/yt-dlp.exe").is_file()
    {
        return false;
    }
    let file = folder.join(if cuts { CUT_FILE } else { MAIN_FILE });
    fs::symlink_metadata(&file).is_ok_and(|m| m.is_file() && m.len() == BRIDGE.len() as u64)
        && fs::read(file).is_ok_and(|b| b == BRIDGE)
}

pub const MAIN_FILE: &str = "Vibefy_Radio.asi";
pub const CUT_FILE: &str = "JuiceVault_Cuts_Radio.asi";
#[cfg(test)]
fn install(folder: &Path) -> io::Result<bool> { install_station(folder,false) }

pub fn install_station(folder: &Path, cuts: bool) -> io::Result<bool> {
    let verified = destination(folder)?;
    if verified != folder {
        return Err(io::Error::other("Confirm the launcher mods folder first."));
    }
    if !folder.exists() {
        fs::create_dir(folder)?;
    }
    if folder.join("vi_radio.asi").try_exists()? {
        return Err(io::Error::other("Move the old vi_radio.asi outside mods before installing Vibefy_Radio.asi."));
    }
    let path = folder.join(if cuts { CUT_FILE } else { MAIN_FILE });
    match fs::symlink_metadata(&path) {
        Ok(info) => {
            if info.is_file() && info.len() == BRIDGE.len() as u64 && fs::read(&path)? == BRIDGE {
                #[cfg(not(test))]
                install_companion(folder)?;
                return Ok(false);
            }
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "A different radio plugin already uses that name. Move it outside the mods folder first.",
            ));
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    #[cfg(not(test))]
    install_companion(folder)?;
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
        assert_eq!(destination(&other).unwrap(), other);
        assert_eq!(destination(other.parent().unwrap()).unwrap(), other);
        let custom = base.join("custom");
        fs::create_dir(&custom).unwrap();
        fs::write(custom.join("another-client.exe"), b"test").unwrap();
        assert_eq!(destination(&custom).unwrap(), custom.join("mods"));
        fs::write(custom.join("vodka-continued.exe"), b"test").unwrap();
        assert!(engine(&custom));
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
        assert!(install_station(&folder,true).unwrap());
        assert!(station_installed(&folder,true));
        assert!(!installed(&folder));
        fs::remove_file(folder.join(CUT_FILE)).unwrap();
        let path = folder.join("Vibefy_Radio.asi");
        assert!(install(&folder).unwrap());
        assert_eq!(fs::read(&path).unwrap().as_slice(), BRIDGE);
        assert!(installed(&folder));
        assert_eq!(destination(&folder).unwrap(), folder);
        assert!(!install(&folder).unwrap());
        assert!(install_station(&folder, true).unwrap());
        assert!(!install_station(&folder, true).unwrap());
        fs::remove_file(folder.join(CUT_FILE)).unwrap();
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
    #[test]
    fn launcher_selected_version_and_library_priority() {
        let temp = std::env::temp_dir().join(format!("vibefy-bogdy-{}", std::process::id()));
        fs::create_dir(&temp).unwrap();
        let profile = temp.join("VIctoryBogdy");
        let shared = profile.join("mods");
        fs::create_dir_all(&shared).unwrap();
        fs::write(shared.join("vi_radio.asi"), b"previous shared copy").unwrap();
        let launcher = profile.join("launcher");
        let versions = launcher.join("versions");
        let extra = temp.join("custom library");
        let first = versions.join("v2.4.0");
        let active = versions.join("v2.5.0");
        let custom = extra.join("v2.5.0");
        let add = |p: &Path| {
            fs::create_dir_all(p).unwrap();
            fs::write(p.join("victory-amd.exe"), b"test").unwrap();
        };
        add(&first);
        assert_eq!(destination(&shared).unwrap(), first.join("mods"));
        add(&active);
        assert!(destination(&profile).is_err());
        let select = |version: &str| {
            let config = serde_json::json!({"selected":version,"install_dir":extra});
            fs::write(launcher.join("config.json"), config.to_string()).unwrap();
        };
        select("v2.5.0");
        assert_eq!(destination(&shared).unwrap(), active.join("mods"));
        add(&custom);
        let target = destination(&profile).unwrap();
        assert_eq!(target, custom.join("mods"));
        assert!(install(&target).unwrap());
        assert!(installed(&target));
        assert_eq!(
            fs::read(shared.join("vi_radio.asi")).unwrap(),
            b"previous shared copy"
        );
        assert!(!active.join("mods").exists());
        select("v2.4.0");
        assert_eq!(destination(&launcher).unwrap(), first.join("mods"));
        for bad in ["v2.6.0", "v../outside"] {
            select(bad);
            assert!(destination(&profile).is_err());
        }
        fs::remove_dir_all(&temp).unwrap();
    }
}
