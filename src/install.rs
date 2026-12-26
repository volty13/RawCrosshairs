//! A private, reversible override pack. Reticle never edits other packs.
//! Previous generations live beside custom, outside TF2's wildcard search.
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{self, ErrorKind, Write},
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const MARKER: &str = ".reticle-owner";
const MATERIALS: &str = "materials/vgui/replay/thumbnails";
const DIRECTORIES: &[&str] = &[
    "scripts",
    "originals",
    "materials",
    "materials/vgui",
    "materials/vgui/replay",
    MATERIALS,
];

fn fail(message: impl Into<String>) -> io::Error {
    io::Error::other(message.into())
}

fn metadata(path: &Path) -> io::Result<Option<fs::Metadata>> {
    let m = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        other => other?,
    };
    #[cfg(windows)]
    let linked = {
        use std::os::windows::fs::MetadataExt;
        m.file_attributes() & 0x400 != 0 // FILE_ATTRIBUTE_REPARSE_POINT
    };
    #[cfg(not(windows))]
    let linked = m.is_symlink();
    if linked {
        return Err(fail(format!("Refusing linked path {}", path.display())));
    }
    Ok(Some(m))
}

fn directory(path: &Path, create: bool) -> io::Result<()> {
    match metadata(path)? {
        Some(m) if m.is_dir() => Ok(()),
        None if create => fs::create_dir(path),
        _ => Err(fail(format!("Expected directory {}", path.display()))),
    }
}

fn relative_ok(name: &str) -> bool {
    let Some((parent, file)) = name.rsplit_once('/') else {
        return false;
    };
    let Some((stem, ext)) = file.rsplit_once('.') else {
        return false;
    };
    let prefix = match (parent, ext) {
        ("scripts", "txt") => "tf_weapon_",
        (MATERIALS, "vtf" | "vmt") => "rt_",
        ("originals", "reticle") => "rt_",
        _ => return false,
    };
    stem.len() > prefix.len()
        && stem.starts_with(prefix)
        && stem
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

/// Check the exact tree before moving it. Extra/unexpected files could belong
/// to the user. Never follow junctions, symlinks, or names supplied by a manifest.
fn inspect(root: &Path, rel: &str, paths: &mut Vec<String>) -> io::Result<()> {
    for entry in fs::read_dir(root.join(rel))? {
        let entry = entry?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| fail("Unexpected filename in !Reticle"))?;
        let key = if rel.is_empty() {
            name
        } else {
            format!("{rel}/{name}")
        };
        let m =
            metadata(&entry.path())?.ok_or_else(|| fail("The pack changed during inspection."))?;
        if m.is_dir() && (DIRECTORIES.contains(&key.as_str()) || key == "sound") {
            inspect(root, &key, paths)?;
        } else if m.is_file() && key == "sound/sound.cache" {
            // TF2 generates this after mounting a folder. The whole old folder
            // is archived intact. Let TF2 generate a fresh cache for a new pack.
            continue;
        } else if m.is_file() && relative_ok(&key) {
            paths.push(key);
        } else if !m.is_file() || key != MARKER {
            return Err(fail(format!(
                "Unexpected item in !Reticle. Move it out first: {key}"
            )));
        }
    }
    Ok(())
}

fn generation(root: &Path) -> io::Result<(u128, Vec<String>)> {
    directory(root, false)?;
    let marker = root.join(MARKER);
    let err = || {
        fail(format!(
            "{} is not a managed Reticle pack. Nothing was replaced.",
            root.display()
        ))
    };
    if !metadata(&marker)?.is_some_and(|m| m.is_file() && m.len() <= 80) {
        return Err(err());
    }
    let text = fs::read_to_string(marker)?;
    let previous = text
        .trim_end()
        .strip_prefix("Reticle v1\n")
        .and_then(|s| s.parse::<u128>().ok())
        .ok_or_else(err)?;
    let mut paths = Vec::new();
    inspect(root, "", &mut paths)?;
    Ok((previous, paths))
}

struct Workspace {
    live: PathBuf,
    history: PathBuf,
    id: u128,
    _lock: File,
}

impl Workspace {
    fn new(tf: &Path, create: bool) -> io::Result<Self> {
        if !tf.is_absolute() || tf.components().any(|c| c == Component::ParentDir) {
            return Err(fail(
                "Choose an absolute TF2 folder without parent traversal.",
            ));
        }
        for dir in tf.ancestors().collect::<Vec<_>>().into_iter().rev() {
            directory(dir, false)?;
        }
        let custom = tf.join("custom");
        directory(&custom, create)?;
        let live = custom.join("!Reticle");
        let history = tf.join("Reticle-backups");
        directory(&history, create)?;
        let lock_path = history.join(".lock");
        if metadata(&lock_path)?.is_some_and(|m| !m.is_file()) {
            return Err(fail("Unexpected backup lock path."));
        }
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(lock_path)?;
        lock.try_lock()
            .map_err(|_| fail("Another Reticle update is in progress."))?;
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(fail_clock)?
            .as_nanos();
        Ok(Self {
            live,
            history,
            id,
            _lock: lock,
        })
    }

    fn archive(&self, id: u128) -> PathBuf {
        self.history.join(format!("pack-{id}"))
    }

    /// Once the previous pack has been moved, roll back on every failed
    /// promotion. The backup location remains available if Windows locks it.
    fn swap(&self, replacement: &Path, backup: Option<&Path>) -> io::Result<()> {
        if let Some(old) = backup {
            move_new(&self.live, old)?;
        }
        if let Err(e) = move_new(replacement, &self.live) {
            if let Some(old) = backup {
                if let Err(rollback) = move_new(old, &self.live) {
                    return Err(fail(format!("Update failed ({e}). Rollback failed ({rollback}). Recover your previous pack from {}",old.display())));
                }
            }
            return Err(e);
        }
        Ok(())
    }
}

fn fail_clock(e: std::time::SystemTimeError) -> io::Error {
    fail(e.to_string())
}

fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    directory(from, false)?;
    if metadata(to)?.is_some() {
        return Err(fail(format!("Refusing to overwrite {}", to.display())));
    }
    fs::rename(from, to)
}

fn checked_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create_new(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    if fs::read(path)? != bytes {
        return Err(fail("Staged crosshair failed verification."));
    }
    Ok(())
}

fn stage(tf: &Path, files: &[(String, Vec<u8>)]) -> io::Result<String> {
    if files.is_empty() {
        return Err(fail("Choose at least one crosshair to install."));
    }
    let mut requested = BTreeMap::new();
    for (name, bytes) in files {
        let path = name.to_ascii_lowercase();
        if !relative_ok(&path) || bytes.is_empty() {
            return Err(fail(format!("Invalid or empty pack file: {name}")));
        }
        if requested
            .insert(path, bytes)
            .is_some_and(|old| old != bytes)
        {
            return Err(fail(format!("Conflicting assignments for {name}")));
        }
    }
    let ws = Workspace::new(tf, true)?;
    let (previous, inherited) = if metadata(&ws.live)?.is_some() {
        (ws.id, generation(&ws.live)?.1)
    } else {
        (0, Vec::new())
    };
    let pending = ws.history.join(format!("pending-{}", ws.id));
    fs::create_dir(&pending)?;
    for name in DIRECTORIES {
        fs::create_dir(pending.join(name))?;
    }
    for name in inherited {
        if !requested.contains_key(&name.to_ascii_lowercase()) {
            let src = ws.live.join(&name);
            if !metadata(&src)?.is_some_and(|m| m.is_file()) {
                return Err(fail(
                    "An installed file changed while preparing the update.",
                ));
            }
            checked_write(&pending.join(name), &fs::read(src)?)?;
        }
    }
    for (name, bytes) in requested {
        checked_write(&pending.join(name), bytes)?;
    }
    checked_write(
        &pending.join(MARKER),
        format!("Reticle v1\n{previous}\n").as_bytes(),
    )?;
    generation(&pending)?;
    let backup = ws.archive(ws.id);
    ws.swap(&pending, (previous != 0).then_some(backup.as_path()))?;
    Ok("Installed in tf/custom/!Reticle. Restart TF2 to load your changes.".into())
}

pub fn apply(tf: &Path, files: &[(String, Vec<u8>)]) -> Result<String, String> {
    stage(tf, files).map_err(|e| format!("Could not install. {e}"))
}

fn undo(tf: &Path) -> io::Result<String> {
    let ws = Workspace::new(tf, false)?;
    let (previous, _) = generation(&ws.live)?;
    let retired = ws.history.join(format!("undone-{}", ws.id));
    if previous == 0 {
        move_new(&ws.live, &retired)?;
        return Ok("Reticle overrides removed. Restart TF2 to use your original packs.".into());
    }
    let backup = ws.archive(previous);
    generation(&backup)?;
    ws.swap(&backup, Some(&retired))?;
    Ok("Previous Reticle pack restored. Restart TF2 to load it.".into())
}

pub fn restore(tf: &Path) -> Result<String, String> {
    undo(tf).map_err(|e| format!("Could not restore. {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCRIPT: &str = "scripts/tf_weapon_scattergun.txt";
    const ASSET: &str = "materials/vgui/replay/thumbnails/rt_green.vtf";
    fn fixture(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "reticle-{name}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        dir
    }
    #[test]
    fn merge_restore_and_remove_leave_other_packs_intact() {
        let tf = fixture("merge");
        let other = tf.join("custom/Other");
        fs::create_dir_all(other.join("scripts")).unwrap();
        fs::write(other.join(SCRIPT), b"original").unwrap();
        let live = tf.join("custom/!Reticle");
        apply(
            &tf,
            &[
                (SCRIPT.into(), b"one".to_vec()),
                (ASSET.into(), vec![1, 2, 3]),
            ],
        )
        .unwrap();
        apply(&tf, &[(SCRIPT.into(), b"two".to_vec())]).unwrap();
        assert_eq!(fs::read(live.join(ASSET)).unwrap(), [1, 2, 3]);
        assert_eq!(fs::read(live.join(SCRIPT)).unwrap(), b"two");
        restore(&tf).unwrap();
        assert_eq!(fs::read(live.join(SCRIPT)).unwrap(), b"one");
        restore(&tf).unwrap();
        assert!(!live.exists());
        assert_eq!(fs::read(other.join(SCRIPT)).unwrap(), b"original");
        fs::remove_dir_all(tf).unwrap();
    }
    #[test]
    fn preserve_generated_sound_cache_but_reject_unrelated_files() {
        let tf = fixture("cache");
        let live = tf.join("custom/!Reticle");
        let cache = "sound/sound.cache";
        assert!(!relative_ok(cache));
        apply(&tf, &[(SCRIPT.into(), b"one".to_vec())]).unwrap();
        fs::create_dir(live.join("sound")).unwrap();
        fs::write(live.join(cache), [1; 16]).unwrap();
        apply(&tf, &[(SCRIPT.into(), b"two".to_vec())]).unwrap();
        assert!(!live.join(cache).exists());
        let (id, _) = generation(&live).unwrap();
        let prior = tf.join(format!("Reticle-backups/pack-{id}"));
        assert_eq!(fs::read(prior.join(cache)).unwrap(), [1; 16]);

        fs::create_dir(live.join("sound")).unwrap();
        fs::write(live.join(cache), [2; 16]).unwrap();
        let foreign = live.join("sound/other.cache");
        fs::write(&foreign, b"keep").unwrap();
        assert!(restore(&tf).is_err());
        assert!(apply(&tf, &[(SCRIPT.into(), b"three".to_vec())]).is_err());
        assert_eq!(fs::read(&foreign).unwrap(), b"keep");
        assert_eq!(fs::read(live.join(SCRIPT)).unwrap(), b"two");
        fs::remove_file(foreign).unwrap();
        restore(&tf).unwrap();
        assert_eq!(fs::read(live.join(cache)).unwrap(), [1; 16]);
        let undone = fs::read_dir(tf.join("Reticle-backups"))
            .unwrap()
            .flatten()
            .find(|e| e.file_name().to_string_lossy().starts_with("undone-"))
            .unwrap();
        assert_eq!(fs::read(undone.path().join(cache)).unwrap(), [2; 16]);
        restore(&tf).unwrap();
        assert!(!live.exists());
        fs::remove_dir_all(tf).unwrap();
    }
    #[test]
    fn reject_unsafe_names_and_unmanaged_folder() {
        let tf = fixture("safe");
        let live = tf.join("custom/!Reticle");
        fs::create_dir_all(&live).unwrap();
        fs::write(live.join("mine"), b"keep").unwrap();
        for bad in [
            "../bad",
            "scripts/tf_weapon_..\\bad.txt",
            "scripts/tf_weapon_../bad.txt",
            "scripts/tf_weapon_z:stream.txt",
            "scripts/tf_weapon_x.bin",
        ] {
            assert!(!relative_ok(bad));
            assert!(apply(&tf, &[(bad.into(), vec![1])]).is_err());
        }
        assert!(apply(&tf, &[(SCRIPT.into(), vec![1])]).is_err());
        assert!(restore(&tf).is_err());
        assert_eq!(fs::read(live.join("mine")).unwrap(), b"keep");
        fs::remove_dir_all(tf).unwrap();
    }
    #[test]
    fn failed_promotion_rolls_back() {
        let tf = fixture("rollback");
        let ws = Workspace::new(&tf, true).unwrap();
        fs::create_dir(&ws.live).unwrap();
        fs::write(ws.live.join("test"), b"before").unwrap();
        assert!(ws
            .swap(&tf.join("missing"), Some(&ws.archive(ws.id)))
            .is_err());
        assert_eq!(fs::read(ws.live.join("test")).unwrap(), b"before");
        drop(ws);
        fs::remove_dir_all(tf).unwrap();
    }
}
