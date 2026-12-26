use crate::{
    assets::{Baked, Settings},
    catalog::WEAPONS,
    config, effects, install, kv,
    raster::{self, Filter, Tint},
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
    pub effects: BTreeMap<&'static str, &'static str>,
    pub sample: usize,
    pub stock: crate::stock::Stock,
    pub defaults: Vec<usize>,
    // Do not count starter templates as installed files or as assignments.
    starter: BTreeMap<&'static str, String>,
    installed_count: usize,
    imported_start: usize,
}

impl Loadout {
    pub fn from(tf: Option<PathBuf>) -> Self {
        let mut scan = tf.as_deref().map(scan::scan).unwrap_or_default();
        let cfg = tf.as_deref().map(config::read).unwrap_or_default();
        let mut starter = BTreeMap::new();
        if tf.is_some() {
            for w in WEAPONS {
                let key = w.script;
                if !scan.scripts.contains_key(key)
                    && !scan.other_packs.contains_key(key)
                    && !starter.contains_key(key)
                {
                    if let Some(script) = crate::templates::base(key) {
                        starter.insert(key, script);
                    }
                }
            }
        }
        let installed_count = scan.library.len();
        let defaults = crate::defaults::merge(&mut scan.library);
        let stock = tf
            .as_deref()
            .map(|tf| crate::stock::Stock::load(tf, &mut scan))
            .unwrap_or_default();
        let imported_start = scan.library.len();
        let sample = *defaults
            .iter()
            .find(|&&id| scan.library[id].title == "default_edit_new_outline")
            .unwrap_or(&defaults[0]);
        Self {
            tf,
            scan,
            cfg,
            current: 0,
            pending: BTreeMap::new(),
            effects: BTreeMap::new(),
            sample,
            stock,
            defaults,
            starter,
            installed_count,
            imported_start,
        }
    }

    pub fn script(&self, key: &str) -> Option<&String> {
        self.scan.scripts.get(key).or_else(|| self.starter.get(key))
    }

    pub fn ids(&self, collection: usize) -> Vec<usize> {
        match collection {
            1 => self.defaults.clone(),
            4 => self.stock.ids.clone(),
            2 => (0..self.installed_count).collect(),
            3 => (self.imported_start..self.scan.library.len()).collect(),
            _ => self
                .stock
                .ids
                .iter()
                .copied()
                .chain((0..self.scan.library.len()).filter(|id| !self.stock.ids.contains(id)))
                .collect(),
        }
    }

    pub fn active(&self) -> &'static str {
        WEAPONS[self.current].script
    }

    // An effect-only override lives in crosshairs but still references the other
    // pack's original sprite, which needs the player's current scale.
    // Both texture baking and runtime material scaling store their target size.
    pub fn sized(&self, key: &str) -> bool {
        self.scan.settings.contains_key(key)
            || (self
                .scan
                .packs
                .get(key)
                .is_some_and(|p| self.scan.managed.contains(p))
                && self
                    .scan
                    .assignments
                    .get(key)
                    .and_then(|&id| self.scan.library.get(id))
                    .is_some_and(|src| {
                        src.title.starts_with("rt_") || src.kind != crate::defaults::Kind::Static
                    }))
    }

    pub fn installed(&self, key: &str) -> Option<Edit> {
        let id = *self.scan.assignments.get(key)?;
        if let Some(&settings) = self.scan.settings.get(key) {
            return Some(Edit { id, settings });
        }
        let src = &self.scan.library[id];
        if let Some(settings) = src.kind.fixed() {
            return Some(Edit { id, settings });
        }
        let managed = self.sized(key);
        let scale = if managed || src.origin.is_some() {
            32
        } else {
            self.cfg.scale.clamp(8, 96)
        };
        let base = src.width.max(src.height).clamp(2, 768);
        let mut settings = Settings {
            native: false,
            scale,
            base,
            auto: !managed,
            tint: Tint::Original,
            filter: src.preferred,
        };
        settings.filter = if !managed {
            raster::recommended(
                src.preferred,
                &src.pixels,
                src.width,
                src.height,
                settings.region(),
            )
        } else if src.title.ends_with("_s") {
            Filter::Smooth
        } else if src.title.ends_with("_c") {
            Filter::Crisp
        } else if src.title.ends_with("_p") {
            Filter::Sharp
        } else {
            src.preferred
        };
        Some(Edit { id, settings })
    }
    pub fn stock_edit(&self, key: &str, scale: u32) -> Option<Edit> {
        let id = *self.stock.weapons.get(key)?;
        let src = &self.scan.library[id];
        let mut settings = Settings {
            native: false,
            base: src.width,
            scale,
            filter: src.preferred,
            tint: Tint::Original,
            auto: true,
        };
        settings.filter = raster::recommended(
            src.preferred,
            &src.pixels,
            src.width,
            src.height,
            settings.region(),
        );
        Some(Edit { id, settings })
    }
    pub fn get(&self, key: &str) -> Option<Edit> {
        self.pending
            .get(key)
            .copied()
            .or_else(|| self.installed(key))
            .or_else(|| self.stock_edit(key, 32))
    }
    pub fn stage(&mut self, key: &'static str, edit: Edit) {
        if self.installed(key) == Some(edit) {
            self.pending.remove(key);
        } else {
            self.pending.insert(key, edit);
        }
    }
    pub fn targets(&self, only_class: bool, slots: [bool; 4]) -> BTreeSet<&'static str> {
        let current = WEAPONS[self.current];
        if !slots.contains(&true) {
            return BTreeSet::from([current.script]);
        }
        WEAPONS
            .iter()
            .filter(|w| !only_class || w.class == current.class)
            .filter(|w| match w.slot {
                "Primary" => slots[0],
                "Secondary" => slots[1],
                "Melee" => slots[2],
                "Utility" => slots[3],
                _ => false,
            })
            .map(|w| w.script)
            .collect()
    }

    pub fn all(&mut self, edit: Edit, only_class: bool, slots: [bool; 4]) {
        for key in self.targets(only_class, slots) {
            // Explicit Assign also bakes an existing third-party sprite at
            // its current scale, even when no slider was changed.
            if self.scan.packs.contains_key(key) && !self.sized(key) {
                self.pending.insert(key, edit);
            } else {
                self.stage(key, edit);
            }
        }
    }

    pub fn current_effect(&self, key: &str) -> Option<String> {
        if !effects::WEAPONS.contains(&key) {
            return None;
        }
        if let Some(&id) = self.effects.get(key) {
            return Some(id.to_owned());
        }
        kv::explosion(self.script(key)?)
    }

    pub fn set_effect(&mut self, weapon: Option<&'static str>, effect: &'static str) {
        if !effect.is_empty() && !effects::OPTIONS.iter().any(|&(_, id)| id == effect) {
            return;
        }
        for &key in effects::WEAPONS {
            if weapon.is_some_and(|selected| selected != key) {
                continue;
            }
            let Some(script) = self.script(key) else {
                continue;
            };
            let Some(installed) = kv::explosion(script) else {
                continue;
            };
            // Compare against the complete installed triple, including "mixed".
            // Re-selecting the world particle must also update player and water.
            if installed.eq_ignore_ascii_case(effect) {
                self.effects.remove(key);
            } else if kv::patch_explosion(script, effect).is_ok() {
                self.effects.insert(key, effect);
            }
        }
    }

    fn with_effects(&self, crosshairs: &BTreeMap<&'static str, Edit>) -> BTreeSet<&'static str> {
        crosshairs
            .keys()
            .chain(self.effects.keys())
            .copied()
            .collect()
    }

    pub fn pending_keys(&self) -> BTreeSet<&'static str> {
        self.with_effects(&self.pending)
    }

    pub fn changed_keys(&self, preserve: bool) -> BTreeSet<&'static str> {
        self.with_effects(&self.changes(preserve))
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
        let changes = self.changes(preserve);
        for key in self.with_effects(&changes) {
            let original_script = self.script(key).ok_or_else(|| {
                format!("Missing full script for {key}. Import a complete weapon pack first.")
            })?;
            let script = if let Some(effect) = self.effects.get(key) {
                kv::patch_explosion(original_script, effect).map_err(|e| format!("{key} · {e}"))?
            } else {
                original_script.clone()
            };
            let Some(&edit) = changes.get(key) else {
                files.push((format!("scripts/{key}"), script.into_bytes()));
                continue;
            };
            if let Some((_, block)) = blocks.iter().find(|(existing, _)| *existing == edit) {
                let patched = kv::patch(&script, block).map_err(|e| format!("{key} · {e}"))?;
                files.push((format!("scripts/{key}"), patched.into_bytes()));
                continue;
            }
            let src = &self.scan.library[edit.id];
            if let Some(fixed) = src.kind.fixed() {
                let name = format!("rt_builtin_{}", src.title.to_ascii_lowercase());
                let block = vtf::script(&name, fixed.base, fixed.base);
                let patched = kv::patch(&script, &block).map_err(|e| format!("{key} · {e}"))?;
                blocks.push((edit, block));
                files.push((format!("scripts/{key}"), patched.into_bytes()));
                if names.insert(name.clone()) {
                    let raw = src.kind.raw().ok_or("Missing built-in material")?;
                    total += raw.len();
                    if total > 128 * 1024 * 1024 {
                        return Err("Pack exceeds 128 MB.".into());
                    }
                    let path = format!("materials/vgui/replay/thumbnails/{name}");
                    files.push((format!("{path}.vmt"), src.kind.material(&name).into_bytes()));
                    files.push((format!("{path}.vtf"), raw));
                }
                continue;
            }
            if edit.settings.native
                && (edit.settings.base != src.width.max(src.height) || edit.settings.base > 2048)
            {
                return Err("Native scaling needs artwork up to 2048 px per side.".into());
            }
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
            let filter = if edit.settings.native {
                "n"
            } else {
                edit.settings.filter.suffix()
            };
            let name = format!("rt_{checksum:016x}_{n}_{filter}");
            let block = vtf::script(&name, size, n);
            let patched = kv::patch(&script, &block).map_err(|e| format!("{key} · {e}"))?;
            blocks.push((edit, block));
            files.push((format!("scripts/{key}"), patched.into_bytes()));
            if names.insert(name.clone()) {
                total += baked.pixels.len() + original.len();
                if total > 128 * 1024 * 1024 {
                    return Err("Pack exceeds 128 MB. Reduce the canvas size.".into());
                }
                let path = format!("materials/vgui/replay/thumbnails/{name}");
                files.push((format!("originals/{name}.reticle"), original));
                files.push((
                    format!("{path}.vmt"),
                    baked.material(&name, src.kind).into_bytes(),
                ));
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
        for k in self.changed_keys(preserve) {
            if current.scripts.get(k) != self.scan.scripts.get(k)
                || (self.starter.contains_key(k) && current.other_packs.contains_key(k))
            {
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
    use crate::assets::Source;
    use std::fs;

    fn temporary_tf() -> PathBuf {
        let tf = std::env::temp_dir().join(format!(
            "reticle-loadout-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&tf).unwrap();
        tf
    }

    fn custom_effect() -> &'static str {
        effects::OPTIONS
            .iter()
            .map(|&(_, id)| id)
            .find(|id| !id.is_empty())
            .unwrap()
    }

    #[test]
    fn first_install_mixes_native_and_baked_without_an_existing_weapon_pack() {
        let tf = temporary_tf();
        let mut plan = Loadout::from(Some(tf.clone()));
        assert!(plan.scan.scripts.is_empty());
        assert_eq!(plan.starter.len(), 62);
        assert!(plan.pending.is_empty());
        assert!(!tf.join("custom/crosshairs").exists());
        let id = plan.sample;
        let src = &plan.scan.library[id];
        let base = src.width;
        let baked = Edit {
            id,
            settings: Settings {
                base,
                scale: 46,
                native: false,
                filter: Filter::Crisp,
                auto: true,
                tint: Tint::Original,
            },
        };
        let native = Edit {
            id,
            settings: Settings {
                base,
                scale: 46,
                native: true,
                filter: Filter::Smooth,
                auto: true,
                tint: Tint::Ink([0, 255, 0]),
            },
        };
        plan.all(baked, false, [true; 4]);
        plan.all(native, true, [true, false, false, false]);
        let smaller = Edit {
            id,
            settings: Settings {
                scale: 19,
                ..native.settings
            },
        };
        plan.stage("tf_weapon_bat.txt", smaller);
        plan.set_effect(None, custom_effect());
        assert_eq!(plan.pending.len(), 62);
        assert_eq!(plan.effects.len(), 6);
        plan.apply(false).unwrap();
        let loaded = Loadout::from(Some(tf.clone()));
        assert_eq!(loaded.scan.scripts.len(), 62);
        assert_eq!(loaded.scan.assignments.len(), 62);
        assert_eq!(loaded.scan.settings.len(), 62);
        for (&key, edit) in &plan.pending {
            let got = loaded.installed(key).unwrap();
            assert_eq!(got.settings, edit.settings, "{key}");
            assert_eq!(
                plan.scan.library[edit.id].pixels,
                loaded.scan.library[got.id].pixels
            );
            let script = &loaded.scan.scripts[key];
            assert!(!script.contains("VC_"));
            let crop = kv::crosshair(script).unwrap();
            assert_eq!(crop.width, edit.settings.region());
            let path = tf.join("custom/crosshairs/materials").join(crop.file);
            let vmt = fs::read_to_string(path.with_extension("vmt")).unwrap();
            assert_eq!(vmt.contains("$basetexturetransform"), edit.settings.native);
            if edit.settings.native {
                let vtf = fs::read(path.with_extension("vtf")).unwrap();
                let (p, w, _) = crate::decode::decode(&vtf).unwrap();
                let padding = (w - base) / 2;
                for (i, pixel) in plan.scan.library[edit.id]
                    .pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .enumerate()
                {
                    let x = i as u32 % base;
                    let y = i as u32 / base;
                    let at = ((y + padding) * w + x + padding) as usize;
                    assert_eq!(p[4 * at + 3], pixel[3]);
                }
            }
        }
        for &key in effects::WEAPONS {
            assert_eq!(loaded.current_effect(key).as_deref(), Some(custom_effect()));
        }
        install::restore(&tf).unwrap();
        assert!(!tf.join("custom/crosshairs").exists());
        fs::remove_dir_all(tf).unwrap();
    }

    #[test]
    fn explosion_only_on_clean_install_retains_game_sprite() {
        let tf = temporary_tf();
        let mut plan = Loadout::from(Some(tf.clone()));
        let key = effects::WEAPONS[0];
        plan.set_effect(Some(key), custom_effect());
        let files = plan.files(false).unwrap();
        assert_eq!(files.len(), 1);
        let sprite = kv::crosshair(std::str::from_utf8(&files[0].1).unwrap()).unwrap();
        assert_eq!(sprite.file, "sprites/crosshairs");
        assert_eq!(
            (sprite.x, sprite.y, sprite.width, sprite.height),
            (32, 32, 32, 32)
        );
        fs::remove_dir_all(tf).unwrap();
    }

    #[test]
    fn bundled_assets_work_offline_then_install_and_reload_without_duplicates() {
        let tf = temporary_tf();
        let mut plan = Loadout::from(None);
        assert_eq!(plan.ids(1).len(), 197);
        assert!(plan.ids(2).is_empty());
        let names = [
            "None",
            "crossanim_basic",
            "crossanim_basicOL",
            "crossanim_grad",
            "Me_Mdot",
            "aech-plus-short",
            "crosshair7",
        ];
        for (w, name) in WEAPONS.iter().zip(names) {
            let id = plan
                .ids(1)
                .into_iter()
                .find(|&j| plan.scan.library[j].title == name)
                .unwrap();
            let src = &plan.scan.library[id];
            let settings = src.kind.fixed().unwrap_or(Settings {
                native: false,
                base: src.width,
                scale: 46,
                tint: Tint::Ink([0, 255, 0]),
                filter: src.preferred,
                auto: true,
            });
            plan.scan.scripts.insert(
                w.script.into(),
                format!(
                    "WeaponData {{ TextureData {{ {} }} }}",
                    vtf::script("old", 64, 64)
                ),
            );
            plan.stage(w.script, Edit { id, settings });
        }
        let files = plan.files(false).unwrap();
        install::apply(&tf, &files).unwrap();
        assert!(tf.join("custom/crosshairs/.reticle-owner").is_file());
        assert!(!tf.join("custom/!Reticle").exists());
        let after = Loadout::from(Some(tf.clone()));
        assert_eq!(after.scan.warnings, Vec::<String>::new());
        assert_eq!(after.ids(0).len(), 197);
        assert_eq!(after.ids(2).len(), names.len());
        for (w, name) in WEAPONS.iter().zip(names) {
            let e = after.installed(w.script).unwrap();
            let src = &after.scan.library[e.id];
            assert_eq!(src.title, name);
            assert_eq!(e.settings, plan.pending[w.script].settings);
            assert_eq!(src.kind, plan.scan.library[plan.pending[w.script].id].kind);
            if let Some(raw) = src.kind.raw() {
                let base = tf
                    .join("custom/crosshairs/materials/vgui/replay/thumbnails")
                    .join(format!("rt_builtin_{}", name.to_ascii_lowercase()));
                assert!(fs::read(base.with_extension("vtf")).unwrap() == raw);
                let material = fs::read_to_string(base.with_extension("vmt")).unwrap();
                assert!(material.contains(base.file_name().unwrap().to_str().unwrap()));
                if src.kind.frames() > 1 {
                    assert!(material.contains("PlayerSpeed"));
                }
            }
        }
        install::restore(&tf).unwrap();
        assert!(!tf.join("custom/crosshairs").exists());
        fs::remove_dir_all(tf).unwrap();
    }

    #[test]
    fn every_weapon_class_and_slot_combination_stages_exactly_the_displayed_targets() {
        let mut plan = Loadout::from(None);
        let edit = Edit {
            id: plan.sample,
            settings: Settings {
                native: false,
                base: 64,
                scale: 46,
                tint: Tint::Original,
                filter: Filter::Sharp,
                auto: false,
            },
        };
        let names = ["Primary", "Secondary", "Melee", "Utility"];
        for (i, current) in WEAPONS.iter().enumerate() {
            plan.current = i;
            for only_class in [false, true] {
                for mask in 0..16 {
                    let slots = std::array::from_fn(|bit| mask & (1 << bit) != 0);
                    let mut expected = BTreeSet::new();
                    if mask == 0 {
                        expected.insert(current.script);
                    }
                    for (bit, slot) in names.iter().enumerate() {
                        if slots[bit] {
                            expected.extend(
                                WEAPONS
                                    .iter()
                                    .filter(|w| {
                                        w.slot == *slot && (!only_class || w.class == current.class)
                                    })
                                    .map(|w| w.script),
                            );
                        }
                    }
                    assert_eq!(
                        plan.targets(only_class, slots),
                        expected,
                        "{current:?} {only_class} {slots:?}"
                    );
                    plan.pending.clear();
                    plan.all(edit, only_class, slots);
                    assert_eq!(plan.pending_keys(), expected);
                    assert!(plan.pending.values().all(|e| *e == edit));
                }
            }
        }
    }

    #[test]
    fn effect_groups_skip_missing_and_unsupported_scripts_and_reset_per_weapon() {
        let mut plan = Loadout::from(None);
        let effect = custom_effect();
        let group = effects::WEAPONS;
        let script = "WeaponData { TextureData {} }";
        for &key in &group[..group.len() - 1] {
            plan.scan.scripts.insert(key.into(), script.into());
        }
        let other = "tf_weapon_scattergun.txt";
        plan.scan.scripts.insert(other.into(), script.into());
        plan.set_effect(Some(other), effect);
        assert!(plan.effects.is_empty());
        plan.set_effect(None, effect);
        assert_eq!(plan.effects.len(), group.len() - 1);
        assert!(!plan.effects.contains_key(other));
        plan.set_effect(Some(group[0]), "");
        assert!(!plan.effects.contains_key(group[0]));
        assert!(plan.effects.contains_key(group[1]));
        plan.set_effect(None, "");
        assert!(plan.pending_keys().is_empty());
    }

    #[test]
    fn selecting_the_world_particle_also_unifies_hit_and_water() {
        let mut plan = Loadout::from(None);
        let key = effects::WEAPONS[0];
        let effect = custom_effect();
        assert_eq!(plan.current_effect(key), None);
        for field in ["ExplosionPlayerEffect", "ExplosionWaterEffect"] {
            let mixed = format!("WeaponData {{ ExplosionEffect {effect} {field} other_effect }}");
            plan.scan.scripts.insert(key.into(), mixed);
            assert_eq!(plan.current_effect(key).as_deref(), Some("mixed"));
            plan.set_effect(Some(key), effect);
            assert_eq!(plan.current_effect(key).as_deref(), Some(effect));
            let files = plan.files(false).unwrap();
            assert_eq!(files.len(), 1);
            let patched = std::str::from_utf8(&files[0].1).unwrap();
            assert_eq!(kv::explosion(patched).as_deref(), Some(effect));
            plan.effects.clear();
            assert_eq!(plan.current_effect(key).as_deref(), Some("mixed"));
            plan.set_effect(Some(key), "");
            assert_eq!(plan.current_effect(key).as_deref(), Some(""));
            plan.effects.clear();
        }
    }

    #[test]
    fn effects_preserve_external_sprite_scale_then_explicit_assignment_bakes_it() {
        let tf = temporary_tf();
        fs::create_dir(tf.join("cfg")).unwrap();
        fs::write(tf.join("cfg/config.cfg"), "cl_crosshair_scale 46").unwrap();
        let old = tf.join("custom/_Other");
        let materials = old.join("materials/vgui/replay/thumbnails");
        fs::create_dir_all(&materials).unwrap();
        fs::create_dir(old.join("scripts")).unwrap();
        let src = Source::example();
        fs::write(
            materials.join("original.vtf"),
            vtf::encode(64, &src.pixels, true).unwrap(),
        )
        .unwrap();
        fs::write(materials.join("original.vmt"), vtf::material("original")).unwrap();
        let script = format!(
            "WeaponData {{ damage 50 TextureData {{ {} }} }}",
            vtf::script("original", 64, 64)
        );
        let a = effects::WEAPONS[0];
        let b = effects::WEAPONS[1];
        for key in [a, b] {
            fs::write(old.join("scripts").join(key), &script).unwrap();
        }
        let mut plan = Loadout::from(Some(tf.clone()));
        let expected = plan.installed(a).unwrap().settings;
        assert_eq!(expected.scale, 46);
        let effect = custom_effect();
        plan.set_effect(Some(a), effect);
        assert!(plan.changes(true).is_empty());
        assert_eq!(plan.pending_keys(), BTreeSet::from([a]));
        assert_eq!(plan.changed_keys(true), plan.pending_keys());
        let files = plan.files(true).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].0, format!("scripts/{a}"));
        assert_eq!(
            kv::crosshair(std::str::from_utf8(&files[0].1).unwrap()),
            kv::crosshair(&script)
        );
        plan.apply(true).unwrap();

        let mut plan = Loadout::from(Some(tf.clone()));
        assert_eq!(plan.scan.packs[a], "crosshairs");
        assert!(!plan.sized(a));
        assert_eq!(plan.installed(a).unwrap().settings, expected);
        assert_eq!(
            kv::explosion(&plan.scan.scripts[a]).as_deref(),
            Some(effect)
        );
        plan.set_effect(Some(a), effect);
        assert!(plan.effects.is_empty());
        plan.current = WEAPONS.iter().position(|w| w.script == a).unwrap();
        plan.all(plan.installed(a).unwrap(), false, [false; 4]);
        assert!(plan.pending.contains_key(a));
        plan.set_effect(Some(a), "");
        assert_eq!(plan.pending_keys(), BTreeSet::from([a]));
        assert_eq!(plan.changed_keys(true), BTreeSet::from([a, b]));
        assert_eq!(plan.changed_keys(false), BTreeSet::from([a]));
        let files = plan.files(true).unwrap();
        assert_eq!(files.iter().filter(|(k, _)| k.ends_with(".vtf")).count(), 1);
        assert_eq!(
            files
                .iter()
                .filter(|(k, _)| k.starts_with("scripts/"))
                .count(),
            2
        );
        plan.apply(true).unwrap();
        let loaded = Loadout::from(Some(tf.clone()));
        assert_eq!(kv::explosion(&loaded.scan.scripts[a]).as_deref(), Some(""));
        assert_eq!(loaded.current_effect(b).as_deref(), Some(""));
        for key in [a, b] {
            assert!(loaded.sized(key));
            assert_eq!(loaded.scan.settings[key], expected);
            assert_eq!(kv::crosshair(&loaded.scan.scripts[key]).unwrap().width, 92);
            assert_eq!(
                fs::read_to_string(old.join("scripts").join(key)).unwrap(),
                script
            );
        }
        fs::remove_dir_all(tf).unwrap();
    }

    #[test]
    fn reject_changed_effect_only_script_before_install() {
        let tf = temporary_tf();
        let folder = tf.join("custom/Other/scripts");
        fs::create_dir_all(&folder).unwrap();
        let key = effects::WEAPONS[0];
        fs::write(folder.join(key), "WeaponData { TextureData {} }").unwrap();
        let mut plan = Loadout::from(Some(tf.clone()));
        plan.set_effect(Some(key), custom_effect());
        fs::write(folder.join(key), "WeaponData { damage 30 TextureData {} }").unwrap();
        assert!(plan
            .apply(false)
            .unwrap_err()
            .contains("changed since loading"));
        assert!(!tf.join("custom/crosshairs").exists());
        fs::remove_dir_all(tf).unwrap();
    }

    #[test]
    #[ignore = "Reads a local Venom loadout, writes only inside a new temporary directory"]
    fn detected_venom_effects_and_crosshairs_round_trip() {
        let custom = crate::steam::test_custom().unwrap();
        assert!(custom.ends_with("tf/custom"));
        let mut plan = Loadout::from(Some(custom.parent().unwrap().to_path_buf()));
        plan.tf = None;
        let tf = temporary_tf();
        for &key in effects::WEAPONS {
            let installed = kv::explosion(&plan.scan.scripts[key]).unwrap_or_default();
            let id = if installed.is_empty() {
                custom_effect()
            } else {
                ""
            };
            plan.set_effect(Some(key), id);
        }
        assert_eq!(plan.effects.len(), effects::WEAPONS.len());
        let files = plan.files(true).unwrap();
        assert_eq!(files.len(), effects::WEAPONS.len());
        install::apply(&tf, &files).unwrap();
        let after_effects = scan::scan(&tf);
        for (&key, &id) in &plan.effects {
            assert_eq!(
                kv::explosion(&after_effects.scripts[key]).as_deref(),
                Some(id)
            );
            assert_eq!(
                kv::crosshair(&after_effects.scripts[key]),
                kv::crosshair(&plan.scan.scripts[key])
            );
        }
        let active = effects::WEAPONS[0];
        let mut edit = plan.installed(active).unwrap();
        edit.settings.tint = Tint::Ink([0, 255, 0]);
        plan.stage(active, edit);
        install::apply(&tf, &plan.files(false).unwrap()).unwrap();
        let loaded = Loadout::from(Some(tf.clone()));
        assert_eq!(loaded.scan.settings[active], edit.settings);
        for (&key, &id) in &plan.effects {
            assert_eq!(
                kv::explosion(&loaded.scan.scripts[key]).as_deref(),
                Some(id)
            );
        }
        fs::remove_dir_all(tf).unwrap();
    }

    #[test]
    fn manual_filter_wins_over_the_artwork_default_and_survives_switches() {
        let mut plan = Loadout::from(None);
        let key = plan.active();
        plan.scan.library[plan.sample].preferred = Filter::Sharp;
        plan.scan.assignments.insert(key.into(), plan.sample);
        let mut current = plan.installed(key).unwrap();
        assert_eq!(current.settings.filter, Filter::Sharp);
        current.settings.filter = Filter::Crisp;
        current.settings.auto = false;
        plan.stage(key, current);
        plan.current = 1;
        assert_ne!(plan.active(), key);
        plan.current = 0;
        assert_eq!(plan.get(plan.active()), Some(current));
        plan.pending.clear();
        plan.scan.packs.insert(key.into(), "crosshairs".into());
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
        plan.all(current, false, [false; 4]);
        assert_eq!(plan.pending.len(), 1);
        assert_eq!(plan.pending[key], current);
        plan.scan.packs.insert(key.into(), "crosshairs".into());
        plan.scan.settings.insert(key.into(), current.settings);
        plan.all(current, false, [false; 4]);
        assert!(plan.pending.is_empty());
    }

    #[test]
    #[ignore = "Read-only local pack integration check, install only to new temp directory"]
    fn detected_pack_round_trip() {
        let custom = crate::steam::test_custom().unwrap();
        let tf = custom.parent().unwrap().to_path_buf();
        let mut plan = Loadout::from(Some(tf));
        println!(
            "{} scripts, {} assignments, {} sources. {:?} {:?}",
            plan.scan.scripts.len(),
            plan.scan.assignments.len(),
            plan.scan.library.len(),
            plan.cfg,
            plan.scan.warnings
        );
        for w in WEAPONS {
            assert!(plan.installed(w.script).is_some(), "Missing {}", w.script);
        }
        for s in &plan.scan.library[..plan.installed_count] {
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
        let tmp = temporary_tf();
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
        assert!(!tmp.join("custom/crosshairs").exists());
        std::fs::remove_dir_all(&tmp).unwrap();
    }
}
