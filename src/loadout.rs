use crate::{
    assets::{Baked, Settings, Source},
    catalog::WEAPONS,
    config, install, kv,
    raster::{Filter, Tint},
    recipe, scan, vtf,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edit {
    pub id: usize,
    pub settings: Settings,
}

pub struct Loadout {
    pub tf: Option<PathBuf>,
    pub scan: scan::Scan,
    pub cfg: config::Config,
    pub current: usize,
    pub pending: BTreeMap<&'static str, Edit>,
    pub sample: usize,
}

impl Loadout {
    pub fn from(tf: Option<PathBuf>) -> Self {
        let mut scan = tf.as_deref().map(scan::scan).unwrap_or_default();
        let cfg = tf.as_deref().map(config::read).unwrap_or_default();
        let sample = scan.library.len();
        scan.library.push(Source::example());
        Self {
            tf,
            scan,
            cfg,
            current: 0,
            pending: BTreeMap::new(),
            sample,
        }
    }

    pub fn active(&self) -> &'static str {
        WEAPONS[self.current].script
    }
    pub fn installed(&self, key: &str) -> Option<Edit> {
        let id = *self.scan.assignments.get(key)?;
        if let Some(&settings) = self.scan.settings.get(key) {
            return Some(Edit { id, settings });
        }
        let src = &self.scan.library[id];
        let managed = self
            .scan
            .packs
            .get(key)
            .is_some_and(|s| s.eq_ignore_ascii_case("!Reticle"));
        let scale = if managed {
            32
        } else {
            self.cfg.scale.clamp(8, 96)
        };
        let base = src.width.max(src.height).clamp(2, 768);
        Some(Edit {
            id,
            settings: Settings {
                scale,
                base,
                tint: Tint::Original,
                filter: if managed && src.title.ends_with("_s") {
                    Filter::Smooth
                } else if managed && src.title.ends_with("_c") {
                    Filter::Crisp
                } else if managed && src.title.ends_with("_p") {
                    Filter::Sharp
                } else {
                    src.preferred
                },
            },
        })
    }
    pub fn get(&self, key: &str) -> Option<Edit> {
        self.pending
            .get(key)
            .copied()
            .or_else(|| self.installed(key))
    }
    pub fn stage(&mut self, key: &'static str, edit: Edit) {
        if self.installed(key) == Some(edit) {
            self.pending.remove(key);
        } else {
            self.pending.insert(key, edit);
        }
    }
    pub fn all(&mut self, edit: Edit, scope: usize) {
        let current = WEAPONS[self.current];
        for w in WEAPONS {
            if match scope {
                1 => w.class == current.class,
                2 => w.slot == current.slot,
                3 => true,
                _ => w.script == current.script,
            } {
                // Explicit Assign also bakes an existing third-party sprite at
                // its current scale, even when no slider was changed.
                if self
                    .scan
                    .packs
                    .get(w.script)
                    .is_some_and(|p| !p.eq_ignore_ascii_case("!Reticle"))
                {
                    self.pending.insert(w.script, edit);
                } else {
                    self.stage(w.script, edit);
                }
            }
        }
    }
    pub fn changes(&self, preserve: bool) -> BTreeMap<&'static str, Edit> {
        let mut out = self.pending.clone();
        if preserve && self.cfg.scale != 32 && !out.is_empty() {
            for w in WEAPONS {
                if let Some(e) = self.installed(w.script) {
                    if e.settings.scale != 32 && !self.scan.settings.contains_key(w.script) {
                        out.entry(w.script).or_insert(e);
                    }
                }
            }
        }
        out
    }
    pub fn files(&self, preserve: bool) -> Result<Vec<(String, Vec<u8>)>, String> {
        let mut names = BTreeSet::new();
        let mut blocks: Vec<(Edit, String)> = Vec::new();
        let mut files = Vec::new();
        let mut total = 0usize;
        for (key, edit) in self.changes(preserve) {
            let script = self.scan.scripts.get(key).ok_or_else(|| {
                format!("Missing full script for {key}. Import a complete weapon pack first.")
            })?;
            if let Some((_, block)) = blocks.iter().find(|(existing, _)| *existing == edit) {
                let patched = kv::patch(script, block).map_err(|e| format!("{key} · {e}"))?;
                files.push((format!("scripts/{key}"), patched.into_bytes()));
                continue;
            }
            let src = &self.scan.library[edit.id];
            let n = edit.settings.region();
            if !(1..=768).contains(&n) {
                return Err(format!("Choose a size from 1 to 768 px for {key}."));
            }
            let size = edit.settings.size();
            let baked = Baked::build(src, edit.settings);
            if baked.visible.0 == 0 {
                return Err(format!(
                    "Empty crosshair for {key}. Try Smooth or increase scale."
                ));
            }
            // Derive a compact, stable material ID from final artwork. Editing
            // one weapon can never replace a different variant by filename.
            let original = recipe::encode(src, edit.settings)?;
            let checksum = baked
                .pixels
                .iter()
                .chain(original.iter())
                .fold(0xcbf29ce484222325u64, |a, &v| {
                    (a ^ u64::from(v)).wrapping_mul(0x100000001b3)
                });
            let filter = edit.settings.filter.suffix();
            let name = format!("rt_{checksum:016x}_{n}_{filter}");
            let block = vtf::script(&name, size, n);
            let patched = kv::patch(script, &block).map_err(|e| format!("{key} · {e}"))?;
            blocks.push((edit, block));
            files.push((format!("scripts/{key}"), patched.into_bytes()));
            if names.insert(name.clone()) {
                total += baked.pixels.len() + original.len();
                if total > 128 * 1024 * 1024 {
                    return Err("Pack exceeds 128 MB. Reduce the canvas size.".into());
                }
                let path = format!("materials/vgui/replay/thumbnails/{name}");
                files.push((format!("originals/{name}.reticle"), original));
                files.push((format!("{path}.vmt"), vtf::material(&name).into_bytes()));
                files.push((
                    format!("{path}.vtf"),
                    vtf::encode(size, &baked.pixels, edit.settings.filter != Filter::Smooth)?,
                ));
            }
        }
        Ok(files)
    }
    pub fn apply(&self, preserve: bool) -> Result<String, String> {
        let tf = self.tf.as_deref().ok_or("Select your TF2 folder.")?;
        let files = self.files(preserve)?;
        let current = scan::scan(tf);
        for k in self.changes(preserve).keys() {
            if current.scripts.get(*k) != self.scan.scripts.get(*k) {
                return Err(format!(
                    "{k} changed since loading. Rescan before installing."
                ));
            }
        }
        install::apply(tf, &files)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manual_filter_wins_over_the_artwork_default_and_survives_switches() {
        let mut plan = Loadout::from(None);
        let key = plan.active();
        plan.scan.library[plan.sample].preferred = Filter::Sharp;
        plan.scan.assignments.insert(key.into(), plan.sample);
        let mut current = plan.installed(key).unwrap();
        assert_eq!(current.settings.filter, Filter::Sharp);
        current.settings.filter = Filter::Crisp;
        plan.stage(key, current);
        plan.current = 1;
        assert_ne!(plan.active(), key);
        plan.current = 0;
        assert_eq!(plan.get(plan.active()), Some(current));
        plan.pending.clear();
        plan.scan.packs.insert(key.into(), "!Reticle".into());
        plan.scan.settings.insert(key.into(), current.settings);
        assert_eq!(plan.installed(key), Some(current));
    }

    #[test]
    fn explicit_assign_bakes_current_unmodified_pack_preview() {
        let mut plan = Loadout::from(None);
        let key = plan.active();
        plan.scan.packs.insert(key.into(), "Old pack".into());
        plan.scan.assignments.insert(key.into(), plan.sample);
        plan.cfg.scale = 46;
        let current = plan.installed(key).unwrap();
        assert_eq!(current.settings.filter, Filter::Crisp);
        assert!(plan.pending.is_empty());
        plan.all(current, 0);
        assert_eq!(plan.pending.len(), 1);
        assert_eq!(plan.pending[key], current);
        plan.scan.packs.insert(key.into(), "!Reticle".into());
        plan.scan.settings.insert(key.into(), current.settings);
        plan.all(current, 0);
        assert!(plan.pending.is_empty());
    }

    #[test]
    #[ignore = "Read-only local pack integration check, install only to new temp directory"]
    fn detected_pack_round_trip() {
        let custom = crate::steam::find_custom().unwrap();
        let tf = custom.parent().unwrap().to_path_buf();
        let mut plan = Loadout::from(Some(tf));
        println!(
            "{} scripts, {} assignments, {} sources. {:?} {:?}",
            plan.scan.scripts.len(),
            plan.scan.assignments.len(),
            plan.sample,
            plan.cfg,
            plan.scan.warnings
        );
        for w in WEAPONS {
            assert!(plan.installed(w.script).is_some(), "Missing {}", w.script);
        }
        for s in &plan.scan.library {
            println!(
                "{} {}×{}  {}",
                s.title,
                s.width,
                s.height,
                ["Crisp", "Smooth", "Pixel"][s.preferred.tab()]
            );
        }
        let mut first = plan.get(plan.active()).unwrap();
        first.settings.tint = Tint::Ink([0, 255, 0]);
        plan.stage(plan.active(), first);
        let files = plan.files(true).unwrap();
        let tmp = std::env::temp_dir().join(format!(
            "reticle-full-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&tmp).unwrap();
        install::apply(&tmp, &files).unwrap();
        let again = Loadout::from(Some(tmp.clone()));
        assert_eq!(again.scan.assignments.len(), plan.changes(true).len());
        let new = again.get(again.active()).unwrap();
        assert_eq!(new.settings, first.settings);
        assert_eq!(
            again.scan.library[new.id].pixels,
            plan.scan.library[first.id].pixels
        );
        assert_eq!(
            again.scan.library[new.id].title,
            plan.scan.library[first.id].title
        );
        let raw = scan::scan_materials(&tmp);
        let check = &raw.library[raw.assignments[again.active()]];
        assert_eq!(check.width, first.settings.region());
        assert!(check
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[1] > 160 && p[0] == 0 && p[2] == 0 && p[3] > 0));
        assert_eq!(
            check.pixels,
            Baked::build(&plan.scan.library[first.id], first.settings).crop
        );
        install::restore(&tmp).unwrap();
        assert!(!tmp.join("custom/!Reticle").exists());
        std::fs::remove_dir_all(&tmp).unwrap();
    }
}
