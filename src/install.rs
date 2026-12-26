//! A private, reversible override pack. RawCrosshairs never edits other packs.
//! Previous generations live beside custom, outside TF2's wildcard search.
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{self, ErrorKind, Write},
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const PACK: &str = "crosshairs";
pub const LEGACY: &str = "!Reticle";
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
            .map_err(|_| fail("Unexpected filename in the RawCrosshairs pack"))?;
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
                "Unexpected item in the RawCrosshairs pack. Move it out first: {key}"
            )));
        }
    }
    Ok(())
}

fn owner(root: &Path) -> io::Result<u128> {
    directory(root, false)?;
    let marker = root.join(MARKER);
    let err = || {
        fail(format!(
            "{} is not a managed RawCrosshairs pack. Nothing was replaced.",
            root.display()
        ))
    };
    if !metadata(&marker)?.is_some_and(|m| m.is_file() && m.len() <= 80) {
        return Err(err());
    }
    let text = fs::read_to_string(marker)?;
    text.trim_end()
        .strip_prefix("Reticle v1\n")
        .and_then(|s| s.parse::<u128>().ok())
        .ok_or_else(err)
}

/// Check the ordinary directory and its marker without traversing the pack.
pub fn owns(dir: &Path) -> bool {
    owner(dir).is_ok()
}

/// Read-only UI probe. The installer rechecks the entire pack under its lock.
pub fn can_restore(tf: &Path) -> bool {
    let custom = tf.join("custom");
    tf.is_absolute()
        && !tf.components().any(|c| c == Component::ParentDir)
        && directory(tf, false).is_ok()
        && directory(&custom, false).is_ok()
        && [PACK, LEGACY].iter().any(|name| owns(&custom.join(name)))
}

fn generation(root: &Path) -> io::Result<(u128, Vec<String>)> {
    let previous = owner(root)?;
    let mut paths = Vec::new();
    inspect(root, "", &mut paths)?;
    Ok((previous, paths))
}

struct Workspace {
    live: PathBuf,
    legacy: PathBuf,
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
        let live = custom.join(PACK);
        let legacy = custom.join(LEGACY);
        let history = tf.join("Reticle-backups");
        directory(&history, create || can_restore(tf))?;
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
            .map_err(|_| fail("Another RawCrosshairs update is in progress."))?;
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(fail_clock)?
            .as_nanos();
        Ok(Self {
            live,
            legacy,
            history,
            id,
            _lock: lock,
        })
    }

    fn archive(&self, id: u128) -> PathBuf {
        self.history.join(format!("pack-{id}"))
    }

    // Only the transition between folder names needs a distinct archive.
    // All older v1 generation IDs continue to resolve to pack-{id}.
    fn migration_archive(&self, id: u128) -> PathBuf {
        self.history.join(format!("legacy-{id}"))
    }

    /// Once the previous pack has been moved, roll back on every failed
    /// promotion. The backup location remains available if Windows locks it.
    fn swap(
        replacement: &Path,
        destination: &Path,
        backup: Option<(&Path, &Path)>,
    ) -> io::Result<()> {
        if let Some((current, old)) = backup {
            move_new(current, old)?;
        }
        if let Err(e) = move_new(replacement, destination) {
            if let Some((current, old)) = backup {
                if let Err(rollback) = move_new(old, current) {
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
    let has_live = metadata(&ws.live)?.is_some();
    let migrate = owns(&ws.legacy);
    if migrate && has_live {
        return Err(fail("Both custom/crosshairs and custom/!Reticle exist. Resolve the folder conflict before installing. Both were left unchanged."));
    }
    let current = if migrate { &ws.legacy } else { &ws.live };
    let (previous, inherited) = if migrate || has_live {
        (ws.id, generation(current)?.1)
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
            let src = current.join(&name);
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
    let backup = if migrate {
        ws.migration_archive(ws.id)
    } else {
        ws.archive(ws.id)
    };
    Workspace::swap(
        &pending,
        &ws.live,
        (previous != 0).then_some((current, &backup)),
    )?;
    Ok(format!(
        "Installed in tf/custom/{PACK}. Restart TF2 to load your changes."
    ))
}

pub fn apply(tf: &Path, files: &[(String, Vec<u8>)]) -> Result<String, String> {
    stage(tf, files).map_err(|e| format!("Could not install. {e}"))
}

fn undo(tf: &Path) -> io::Result<String> {
    let ws = Workspace::new(tf, false)?;
    let current = if owns(&ws.live) { &ws.live } else { &ws.legacy };
    let (previous, _) = generation(current)?;
    let retired = ws.history.join(format!("undone-{}", ws.id));
    if previous == 0 {
        move_new(current, &retired)?;
        return Ok(
            "RawCrosshairs overrides removed. Restart TF2 to use your original packs.".into(),
        );
    }
    let migration = ws.migration_archive(previous);
    let (backup, destination) = if current == &ws.live && metadata(&migration)?.is_some() {
        if metadata(&ws.legacy)?.is_some() {
            return Err(fail(
                "Cannot undo the migration while custom/!Reticle is occupied.",
            ));
        }
        (migration, &ws.legacy)
    } else {
        (ws.archive(previous), current)
    };
    generation(&backup)?;
    Workspace::swap(&backup, destination, Some((current, &retired)))?;
    Ok("Previous RawCrosshairs pack restored. Restart TF2 to load it.".into())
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
        let live = tf.join("custom").join(PACK);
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
        let live = tf.join("custom").join(PACK);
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
        let live = tf.join("custom").join(PACK);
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
    fn migration_keeps_history_and_restores_the_original_location() {
        let tf = fixture("legacy-chain");
        let live = tf.join("custom/crosshairs");
        let legacy = tf.join("custom/!Reticle");
        assert!(!can_restore(&tf));
        apply(
            &tf,
            &[
                (SCRIPT.into(), b"old".to_vec()),
                (ASSET.into(), vec![1, 2, 3]),
            ],
        )
        .unwrap();
        apply(&tf, &[(SCRIPT.into(), b"prior".to_vec())]).unwrap();
        fs::rename(&live, &legacy).unwrap(); // Simulate two pre-rename generations.
        assert!(owns(&legacy) && can_restore(&tf));
        apply(&tf, &[(SCRIPT.into(), b"new".to_vec())]).unwrap();
        assert!(owns(&live) && can_restore(&tf));
        assert!(!legacy.exists());
        assert_eq!(fs::read(live.join(ASSET)).unwrap(), [1, 2, 3]);
        apply(&tf, &[(SCRIPT.into(), b"later".to_vec())]).unwrap();
        restore(&tf).unwrap();
        assert_eq!(fs::read(live.join(SCRIPT)).unwrap(), b"new");
        restore(&tf).unwrap();
        assert!(!live.exists());
        assert_eq!(fs::read(legacy.join(SCRIPT)).unwrap(), b"prior");
        restore(&tf).unwrap();
        assert_eq!(fs::read(legacy.join(SCRIPT)).unwrap(), b"old");
        restore(&tf).unwrap();
        assert!(!can_restore(&tf));
        fs::remove_dir_all(tf).unwrap();
    }

    #[test]
    fn never_replace_an_unowned_pack_at_either_location() {
        let tf = fixture("foreign");
        let live = tf.join("custom/crosshairs");
        let legacy = tf.join("custom/!Reticle");
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("mine"), b"keep").unwrap();
        assert!(!can_restore(&tf));
        let files = [(SCRIPT.into(), b"original".to_vec())];
        apply(&tf, &files).unwrap();
        assert!(owns(&live));
        restore(&tf).unwrap();
        assert_eq!(fs::read(legacy.join("mine")).unwrap(), b"keep");
        fs::rename(&legacy, &live).unwrap();
        fs::create_dir(&legacy).unwrap();
        fs::write(legacy.join(MARKER), b"Reticle v1\n0\n").unwrap();
        assert!(can_restore(&tf));
        assert!(apply(&tf, &files).is_err());
        assert!(owns(&legacy));
        restore(&tf).unwrap(); // Undo before migration, leaving the collision intact.
        assert!(!legacy.exists());
        assert_eq!(fs::read(live.join("mine")).unwrap(), b"keep");
        assert!(!can_restore(&tf));
        fs::remove_dir_all(tf).unwrap();
    }

    #[test]
    fn occupied_legacy_name_blocks_migration_undo_and_two_owned_packs_block_install() {
        let tf = fixture("collision");
        let live = tf.join("custom/crosshairs");
        let legacy = tf.join("custom/!Reticle");
        let files = [(SCRIPT.into(), b"original".to_vec())];
        apply(&tf, &files).unwrap();
        fs::rename(&live, &legacy).unwrap();
        apply(&tf, &files).unwrap();
        fs::create_dir(&legacy).unwrap();
        fs::write(legacy.join("unrelated"), b"keep").unwrap();
        assert!(restore(&tf).is_err());
        assert_eq!(fs::read(legacy.join("unrelated")).unwrap(), b"keep");
        assert_eq!(fs::read(live.join(SCRIPT)).unwrap(), b"original");
        fs::remove_file(legacy.join("unrelated")).unwrap();
        fs::write(legacy.join(MARKER), b"Reticle v1\n0\n").unwrap();
        assert!(apply(&tf, &files).is_err());
        assert!(owns(&legacy) && owns(&live));
        fs::remove_dir_all(tf).unwrap();
    }

    #[test]
    fn failed_migration_restores_legacy_path() {
        let tf = fixture("migration-rollback");
        let ws = Workspace::new(&tf, true).unwrap();
        fs::create_dir(&ws.legacy).unwrap();
        fs::write(ws.legacy.join(MARKER), b"Reticle v1\n0\n").unwrap();
        let archive = ws.migration_archive(ws.id);
        assert!(
            Workspace::swap(&tf.join("missing"), &ws.live, Some((&ws.legacy, &archive))).is_err()
        );
        assert!(!ws.live.exists() && !archive.exists() && owns(&ws.legacy));
        drop(ws);
        fs::remove_dir_all(tf).unwrap();
    }

    #[test]
    fn failed_promotion_rolls_back() {
        let tf = fixture("rollback");
        let ws = Workspace::new(&tf, true).unwrap();
        fs::create_dir(&ws.live).unwrap();
        fs::write(ws.live.join("test"), b"before").unwrap();
        assert!(Workspace::swap(
            &tf.join("missing"),
            &ws.live,
            Some((&ws.live, &ws.archive(ws.id)))
        )
        .is_err());
        assert_eq!(fs::read(ws.live.join("test")).unwrap(), b"before");
        drop(ws);
        fs::remove_dir_all(tf).unwrap();
    }
}
