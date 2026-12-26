//! Discover active weapon scripts in tf/custom, then resolve their references
//! against the same ordered set of mounts. This module never writes game files.
use crate::{
    assets::{Settings, Source},
    decode, install, kv, recipe,
    vpk::Vpk,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub struct Scan {
    pub scripts: BTreeMap<String, String>,
    pub assignments: BTreeMap<String, usize>,
    pub settings: BTreeMap<String, Settings>,
    pub library: Vec<Source>,
    pub packs: BTreeMap<String, String>,
    pub managed: BTreeSet<String>,
    pub other_packs: BTreeMap<String, String>,
    pub warnings: Vec<String>,
}

const TEXT_LIMIT: usize = 1024 * 1024;
const IMAGE_LIMIT: usize = 32 * 1024 * 1024;
const CROSSHAIRS: &str = "materials/vgui/crosshairs";
const THUMBNAILS: &str = "materials/vgui/replay/thumbnails";

// HUDs also put menu icons in replay/thumbnails. Restrict discovery of spare
// images there, leaving script-driven lookups unrestricted across all mounts.
fn library_dirs(pack: &str, has_scripts: bool) -> &'static [&'static str] {
    let name = pack.to_ascii_lowercase();
    if has_scripts || name.contains("crosshair") || name.contains("xhair") {
        &[CROSSHAIRS, THUMBNAILS]
    } else {
        &[CROSSHAIRS]
    }
}

impl Scan {
    fn warn(&mut self, message: String) {
        if self.warnings.len() < 128 {
            self.warnings.push(message.chars().take(360).collect());
        }
    }
}

fn plain(path: &Path) -> Option<fs::Metadata> {
    let m = fs::symlink_metadata(path).ok()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return None;
        }
    }
    (!m.is_symlink()).then_some(m)
}

fn valid(path: &str) -> bool {
    path.len() <= 512
        && path.split('/').count() <= 24
        && !path
            .chars()
            .any(|c| c.is_control() || r#"\:*?"<>|"#.contains(c))
        && path.split('/').all(|part| {
            let stem = part.split('.').next().unwrap_or("").trim_end();
            !part.is_empty()
                && !part.ends_with(['.', ' '])
                && part.len() <= 255
                && !matches!(stem, "con" | "prn" | "aux" | "nul" | "conin$" | "conout$")
                && !(stem.len() == 4
                    && (stem.starts_with("com") || stem.starts_with("lpt"))
                    && stem.as_bytes()[3].is_ascii_digit())
        })
}

fn material_name(raw: &str) -> Result<String, String> {
    let name = raw.trim().replace('\\', "/").to_ascii_lowercase();
    let name = name.strip_prefix("materials/").unwrap_or(&name);
    let name = name
        .strip_suffix(".vmt")
        .or_else(|| name.strip_suffix(".vtf"))
        .unwrap_or(name);
    if !valid(name) || name.len() > 490 {
        return Err("Invalid material path".into());
    }
    Ok(format!("materials/{name}"))
}

/// Only caller-validated relative names are used. Check each segment for links.
fn locate(root: &Path, rel: &str) -> Option<PathBuf> {
    if !valid(rel) {
        return None;
    }
    let mut path = root.to_path_buf();
    for part in rel.split('/') {
        path.push(part);
        plain(&path)?;
    }
    Some(path)
}

fn limited(path: &Path, max: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    if !plain(path).is_some_and(|m| m.is_file() && m.len() <= max as u64) {
        return Err("Not a regular file or exceeds the size limit".into());
    }
    fs::File::open(path)
        .and_then(|f| f.take(max as u64 + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() > max {
        return Err("File exceeds size limit".into());
    }
    Ok(bytes)
}

fn script_name(key: &str) -> Option<&str> {
    let name = key.strip_prefix("scripts/")?;
    (name.starts_with("tf_weapon") && name.ends_with(".txt") && !name.contains('/') && valid(name))
        .then_some(name)
}

fn texture_key(key: &str, dirs: &[&str]) -> bool {
    key.ends_with(".vtf")
        && dirs
            .iter()
            .any(|dir| key.strip_prefix(dir).is_some_and(|s| s.starts_with('/')))
        && valid(key)
}

fn collect_images(
    dir: &Path,
    prefix: &str,
    depth: u8,
    budget: &mut usize,
    names: &mut BTreeSet<String>,
) {
    let Ok(items) = fs::read_dir(dir) else { return };
    for item in items.flatten() {
        if *budget == 0 || names.len() >= 4096 {
            break;
        }
        *budget -= 1;
        let name = format!(
            "{prefix}/{}",
            item.file_name().to_string_lossy().to_ascii_lowercase()
        );
        if !valid(&name) {
            continue;
        }
        let Some(m) = plain(&item.path()) else {
            continue;
        };
        if m.is_file() && name.ends_with(".vtf") {
            names.insert(name);
        } else if depth > 0 && m.is_dir() {
            collect_images(&item.path(), &name, depth - 1, budget, names);
        }
    }
}

enum Pack {
    Folder(PathBuf),
    Archive(Vpk),
}

impl Pack {
    fn read(&self, key: &str, limit: usize) -> Option<Result<Vec<u8>, String>> {
        match self {
            Self::Folder(root) => locate(root, key).map(|p| limited(&p, limit)),
            Self::Archive(vpk) => match vpk.read(key) {
                Err(e) if e.ends_with(" missing from VPK") => None,
                Ok(data) if data.len() > limit => {
                    Some(Err("Packed file exceeds size limit".into()))
                }
                other => Some(other),
            },
        }
    }
}

struct Mounts<'a> {
    tf: &'a Path,
    custom: Vec<Pack>,
    // Outer option tracks whether opening the archive has been attempted.
    misc: Option<Option<Pack>>,
    textures: Option<Option<Pack>>,
}

impl Mounts<'_> {
    fn get(&mut self, key: &str) -> Result<Vec<u8>, String> {
        let vtf = key.ends_with(".vtf");
        let limit = if vtf { IMAGE_LIMIT } else { TEXT_LIMIT };
        if let Some(data) = self.custom.iter().find_map(|pack| pack.read(key, limit)) {
            return data;
        }
        let open = |name: &str| {
            locate(self.tf, name)
                .and_then(|p| Vpk::open(&p).ok())
                .map(Pack::Archive)
        };
        if vtf {
            if let Some(bytes) = self
                .textures
                .get_or_insert_with(|| open("tf2_textures_dir.vpk"))
                .as_ref()
                .and_then(|v| v.read(key, limit))
            {
                return bytes;
            }
        }
        if let Some(bytes) = self
            .misc
            .get_or_insert_with(|| open("tf2_misc_dir.vpk"))
            .as_ref()
            .and_then(|v| v.read(key, limit))
        {
            return bytes;
        }
        if let Some(p) = locate(self.tf, key) {
            return limited(&p, limit);
        }
        Err(format!("Missing {key}"))
    }

    fn texture_for(&mut self, raw: &str) -> Result<String, String> {
        let stem = material_name(raw)?;
        let vmt = format!("{stem}.vmt");
        if let Ok(bytes) = self.get(&vmt) {
            if let Some(texture) = kv::basetexture(&String::from_utf8_lossy(&bytes)) {
                return Ok(format!("{}.vtf", material_name(&texture)?));
            }
        }
        Ok(format!("{stem}.vtf"))
    }
}

pub(crate) fn image(bytes: &[u8], key: &str, crop: Option<&kv::Sprite>) -> Result<Source, String> {
    if let Some(src) = crate::defaults::recognized(bytes) {
        if crop
            .is_none_or(|s| s.x == 0 && s.y == 0 && s.width == src.width && s.height == src.height)
        {
            return Ok(src);
        }
    }
    let (mut pixels, mut width, mut height) = decode::decode(bytes)?;
    let mut title = key
        .rsplit('/')
        .next()
        .unwrap_or(key)
        .trim_end_matches(".vtf")
        .to_owned();
    let stock = if key == "materials/sprites/crosshairs.vtf" && width == 128 && height == 128 {
        crop.and_then(crate::stock::identify)
    } else {
        None
    };
    if let Some(s) = crop {
        let (x, y, w, h) = (s.x as i64, s.y as i64, s.width as i64, s.height as i64);
        if !(1..=2048).contains(&w)
            || !(1..=2048).contains(&h)
            || x + w <= 0
            || y + h <= 0
            || x >= width as i64
            || y >= height as i64
        {
            return Err("Sprite area is outside the image or too large".into());
        }
        if x != 0 || y != 0 || width != s.width || height != s.height {
            // Some packs use negative offsets for a one-pixel centering fix.
            let mut view = vec![0; (w * h * 4) as usize];
            let left = x.max(0);
            let len = ((x + w).min(width as i64) - left) as usize * 4;
            for row in y.max(0)..(y + h).min(height as i64) {
                let src = (row * width as i64 + left) as usize * 4;
                let dst = ((row - y) * w + left - x) as usize * 4;
                view[dst..dst + len].copy_from_slice(&pixels[src..src + len]);
            }
            if !title.starts_with("rt_") {
                title.push_str(&format!(" [{x},{y} {w}×{h}]"));
            }
            pixels = view;
            width = s.width;
            height = s.height;
        }
    }
    if !pixels.as_chunks::<4>().0.iter().any(|p| p[3] != 0) {
        return Err("Empty crosshair region".into());
    }
    let opaque = pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255);
    let preferred = crate::raster::Filter::for_source(bytes, &pixels, width, height);
    Ok(Source {
        origin: stock.map(|v| v.0),
        point: bytes.get(20).is_some_and(|b| b & 1 != 0),
        kind: Default::default(),
        pixels,
        width,
        height,
        title: stock.map_or(title, |v| v.1.to_owned()),
        opaque,
        preferred,
    })
}

/// Return TF2-relative loose and VPK assignments, with shared sprite indices.
pub fn scan(tf: &Path) -> Scan {
    let mut out = scan_materials(tf);
    if !out.managed.is_empty() {
        recover_originals(tf, &mut out);
    }
    out
}

fn recover_originals(tf: &Path, out: &mut Scan) {
    let mut recovered = BTreeMap::new();
    let mut budget = 128 * 1024 * 1024usize;
    for (script, &id) in &out.assignments {
        if !out
            .packs
            .get(script)
            .is_some_and(|p| out.managed.contains(p))
        {
            continue;
        }
        let settings = recovered.entry(id).or_insert_with(|| {
            let actual = &out.library[id];
            let name = &actual.title;
            if !name.starts_with("rt_")
                || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            {
                return None;
            }
            let pack = out.packs.get(script)?;
            let path = locate(tf, &format!("custom/{pack}/originals/{name}.reticle"))?;
            let data = limited(&path, recipe::LIMIT.min(budget)).ok()?;
            let (src, settings) = recipe::recover(&data, actual)?;
            if settings.native {
                let key = format!("custom/{pack}/materials/vgui/replay/thumbnails/{name}.vmt");
                let path = locate(tf, &key)?;
                let material = limited(&path, TEXT_LIMIT).ok()?;
                if material
                    != crate::native::material(
                        name,
                        settings.base,
                        settings.size(),
                        settings.region(),
                        src.origin,
                        false,
                    )
                    .as_bytes()
                {
                    return None;
                }
                let sprite = kv::crosshair(out.scripts.get(script)?)?;
                let expected = (settings.size() - settings.region()) as i32 / 2;
                if sprite.x != expected
                    || sprite.y != expected
                    || sprite.width != settings.region()
                    || sprite.height != settings.region()
                {
                    return None;
                }
            }
            budget = budget.checked_sub(src.pixels.len())?;
            out.library[id] = src;
            Some(settings)
        });
        if let Some(s) = settings {
            out.settings.insert(script.clone(), *s);
        }
    }
    // Variants of one source remain independently editable but share one
    // thumbnail and a single entry in the source picker.
    let mut ids = Vec::new();
    let mut unique: Vec<Source> = Vec::new();
    for src in std::mem::take(&mut out.library) {
        let id = unique
            .iter()
            .position(|u| {
                u.title == src.title
                    && u.kind == src.kind
                    && u.point == src.point
                    && u.origin == src.origin
                    && u.preferred == src.preferred
                    && u.width == src.width
                    && u.height == src.height
                    && u.pixels == src.pixels
            })
            .unwrap_or_else(|| {
                unique.push(src);
                unique.len() - 1
            });
        ids.push(id);
    }
    for id in out.assignments.values_mut() {
        *id = ids[*id];
    }
    out.library = unique;
}

pub fn scan_materials(tf: &Path) -> Scan {
    let mut out = Scan::default();
    let mut mounts = Mounts {
        tf,
        custom: Vec::new(),
        misc: None,
        textures: None,
    };
    let Some(custom) = locate(tf, "custom") else {
        return out;
    };
    let Ok(dirs) = fs::read_dir(&custom) else {
        out.warn("Cannot read tf/custom.".into());
        return out;
    };
    let mut packs = dirs.flatten().take(4096).collect::<Vec<_>>();
    for e in &packs {
        let name = e.file_name().to_string_lossy().to_string();
        if [install::PACK, install::LEGACY]
            .iter()
            .any(|k| name.eq_ignore_ascii_case(k))
            && install::owns(&e.path())
        {
            out.managed.insert(name);
        }
    }
    packs.sort_by_cached_key(|e| {
        // Prefer Reticle's own edits when reopening them. A folder with
        // the same name but no marker is a normal third-party source.
        let name = e.file_name().to_string_lossy().to_string();
        (!out.managed.contains(&name), name.to_ascii_lowercase())
    });
    let mut images = BTreeSet::new();
    let mut walk_budget = 16384;
    let mut script_budget = 16 * 1024 * 1024usize;
    let mut archive_budget = 750_000usize;
    for entry in packs {
        let name = entry.file_name().to_string_lossy().to_string();
        let path = entry.path();
        let Some(m) = plain(&path) else { continue };
        let mut scripts = BTreeSet::new();
        let pack = if m.is_dir() {
            if let Some(dir) = locate(&path, "scripts") {
                if let Ok(items) = fs::read_dir(dir) {
                    for item in items.flatten().take(4096) {
                        let key = format!(
                            "scripts/{}",
                            item.file_name().to_string_lossy().to_ascii_lowercase()
                        );
                        if script_name(&key).is_some() {
                            scripts.insert(key);
                        }
                    }
                }
            }
            for &dir in library_dirs(&name, !scripts.is_empty()) {
                if out.managed.contains(&name) && dir == THUMBNAILS {
                    // Resolve active variants only, excluding old padded textures.
                    continue;
                }
                if let Some(folder) = locate(&path, dir) {
                    collect_images(&folder, dir, 4, &mut walk_budget, &mut images);
                }
            }
            Pack::Folder(path)
        } else if m.is_file() && name.to_ascii_lowercase().ends_with(".vpk") {
            if let Some((prefix, chunk)) = name[..name.len() - 4].rsplit_once('_') {
                if chunk.len() >= 3
                    && chunk.bytes().all(|c| c.is_ascii_digit())
                    && custom.join(format!("{prefix}_dir.vpk")).is_file()
                {
                    continue;
                }
            }
            let v = match Vpk::open(&path) {
                Ok(v) => v,
                Err(e) => {
                    out.warn(format!("{name}: {e}"));
                    continue;
                }
            };
            let mut useful = false;
            let mut count = 0;
            for key in v.paths() {
                count += 1;
                if script_name(key).is_some() && scripts.len() < 1024 {
                    scripts.insert(key.to_owned());
                }
                if key.starts_with("materials/") && (key.ends_with(".vtf") || key.ends_with(".vmt"))
                {
                    useful = true;
                }
            }
            if !useful && scripts.is_empty() {
                continue;
            }
            if count > archive_budget {
                out.warn(format!("{name}: archive index budget exceeded"));
                continue;
            }
            archive_budget -= count;
            let dirs = library_dirs(&name, !scripts.is_empty());
            for key in v.paths() {
                if images.len() >= 4096 {
                    break;
                }
                if texture_key(key, dirs) {
                    images.insert(key.to_owned());
                }
            }
            Pack::Archive(v)
        } else {
            continue;
        };
        for key in scripts {
            let Some(file) = script_name(&key) else {
                continue;
            };
            if !out.managed.contains(&name) && out.other_packs.len() < 1024 {
                out.other_packs
                    .entry(file.to_string())
                    .or_insert_with(|| name.clone());
            }
            if out.scripts.contains_key(file) || out.scripts.len() >= 512 {
                continue;
            }
            let bytes = match pack.read(&key, TEXT_LIMIT) {
                Some(Ok(bytes)) => bytes,
                other => {
                    out.warn(format!(
                        "{name}/{file}: {}",
                        other.and_then(Result::err).unwrap_or_default()
                    ));
                    continue;
                }
            };
            if bytes.len() > script_budget {
                out.warn("Script memory limit reached.".into());
                break;
            }
            script_budget -= bytes.len();
            match String::from_utf8(bytes) {
                Ok(text) if !text.contains('\0') => {
                    out.packs.insert(file.into(), name.clone());
                    out.scripts.insert(file.into(), text);
                }
                _ => out.warn(format!("{name}/{file}: unsupported script encoding")),
            }
        }
        mounts.custom.push(pack);
    }
    let mut requests = BTreeMap::new();
    let mut resolved = BTreeMap::new();
    let mut image_budget = 96 * 1024 * 1024usize;
    let mut seen = BTreeSet::new();
    let sprites = out
        .scripts
        .iter()
        .filter_map(|(file, text)| kv::crosshair(text).map(|s| (file.clone(), s)))
        .collect::<Vec<_>>();
    for (file, sprite) in sprites {
        let key = match resolved
            .entry(sprite.file.clone())
            .or_insert_with(|| mounts.texture_for(&sprite.file))
        {
            Ok(k) => k.clone(),
            Err(e) => {
                out.warn(format!("{file}: {e}"));
                continue;
            }
        };
        let id = (key.clone(), sprite.x, sprite.y, sprite.width, sprite.height);
        // Native Reticle materials sample a transformed subrect. Verify the
        // full unscaled texture against its recipe before editing.
        let native = key.starts_with("materials/vgui/replay/thumbnails/rt_")
            && key.ends_with("_n.vtf")
            && out
                .packs
                .get(&file)
                .is_some_and(|p| out.managed.contains(p));
        let index = requests.entry(id).or_insert_with(|| {
            match mounts
                .get(&key)
                .and_then(|b| image(&b, &key, (!native).then_some(&sprite)))
            {
                Ok(img) if img.pixels.len() <= image_budget => {
                    image_budget -= img.pixels.len();
                    let index = out.library.len();
                    out.library.push(img);
                    seen.insert(key.clone());
                    Some(index)
                }
                Ok(_) => {
                    out.warn("Crosshair memory limit reached.".into());
                    None
                }
                Err(e) => {
                    out.warn(format!("{file}: {e}"));
                    None
                }
            }
        });
        if let Some(i) = *index {
            out.assignments.insert(file, i);
        }
    }
    for key in images.difference(&seen) {
        if out.library.len() >= 2048 || image_budget < 1024 {
            out.warn("Crosshair library limit reached.".into());
            break;
        }
        match mounts.get(key).and_then(|b| image(&b, key, None)) {
            Ok(img) if img.pixels.len() <= image_budget => {
                image_budget -= img.pixels.len();
                out.library.push(img);
            }
            Ok(_) => {
                out.warn("Crosshair memory limit reached.".into());
                break;
            }
            Err(e) => out.warn(format!("{key}: {e}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits_thumbnail_discovery_to_crosshair_packs() {
        let thumb = "materials/vgui/replay/thumbnails/spare.vtf";
        assert!(!texture_key(thumb, library_dirs("ahud-master", false)));
        assert!(texture_key(thumb, library_dirs("custom.vpk", true)));
        assert!(texture_key(thumb, library_dirs("Crosshairs", false)));
        assert!(texture_key(thumb, library_dirs("myXhairs.vpk", false)));
        assert!(texture_key(
            "materials/vgui/crosshairs/dot.vtf",
            library_dirs("ahud-master", false)
        ));
    }
    #[test]
    fn validates_paths() {
        assert_eq!(
            material_name(r"Materials\Vgui\Test.vmt").unwrap(),
            "materials/vgui/test"
        );
        for bad in [
            "../secret",
            "d:/file",
            "/file",
            "x/../../file",
            r"\\host\file",
            "x/nul",
            "x/com1",
        ] {
            assert!(material_name(bad).is_err());
        }
    }

    #[test]
    fn picks_first_pack_resolves_vmt_and_shares_cropped_sprite() {
        let tf = std::env::temp_dir().join(format!(
            "reticle-scan-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let pack = tf.join("custom/crosshairs");
        let extra = tf.join("custom/_Other");
        for root in [&pack, &extra] {
            fs::create_dir_all(root.join("scripts")).unwrap();
        }
        fs::write(pack.join(".reticle-owner"), b"Reticle v1\n0\n").unwrap();
        let folder = extra.join("materials/vgui/crosshairs");
        fs::create_dir_all(&folder).unwrap();
        let script="WeaponData { TextureData { crosshair { file vgui/crosshairs/icon x 3 y 4 width 8 height 8 } } }";
        fs::write(pack.join("scripts/tf_weapon_scattergun.txt"), script).unwrap();
        fs::write(extra.join("scripts/tf_weapon_scattergun.txt"), "wrong").unwrap();
        fs::write(extra.join("scripts/tf_weapon_pistol.txt"), script).unwrap();
        let mut pix = vec![255; 16 * 16 * 4];
        pix[(4 * 16 + 3) * 4] = 17;
        let texture = crate::vtf::encode(16, &pix, true).unwrap();
        let hud = tf.join("custom/ahud-master").join(THUMBNAILS);
        fs::create_dir_all(&hud).unwrap();
        fs::write(hud.join("sheet.vtf"), &texture).unwrap();
        fs::write(hud.join("menu_icon.vtf"), &texture).unwrap();
        fs::write(hud.join("blank.vtf"), b"invalid").unwrap();
        fs::write(
            folder.join("icon.vmt"),
            "UnlitGeneric { $basetexture vgui/replay/thumbnails/sheet }",
        )
        .unwrap();
        fs::write(folder.join("spare.vtf"), &texture).unwrap();
        let result = scan(&tf);
        assert!(result.warnings.is_empty(), "{:?}", result.warnings);
        assert_eq!(result.packs["tf_weapon_scattergun.txt"], "crosshairs");
        assert_eq!(result.other_packs["tf_weapon_scattergun.txt"], "_Other");
        assert_eq!(result.assignments.len(), 2);
        assert_eq!(result.library.len(), 2);
        assert_eq!(result.library[0].pixels[0], 17);
        assert_eq!(result.library[0].width, 8);
        assert_eq!(result.library[1].title, "spare");
        fs::remove_dir_all(tf).unwrap();
    }
}
