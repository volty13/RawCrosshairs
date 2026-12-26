#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod arcs;
mod assets;
mod blend;
mod catalog;
#[cfg(test)]
mod color_tests;
mod config;
mod decode;
mod defaults;
mod effects;
mod gallery;
mod install;
mod interface;
mod kv;
mod loadout;
mod native;
mod raster;
mod recipe;
mod review;
mod scan;
mod scene;
mod steam;
mod stock;
mod templates;
mod tools;
mod vpk;
mod vtf;

use assets::{Baked, Settings, Source};
use catalog::{CLASSES, WEAPONS};
use eframe::egui::*;
use loadout::{Edit, Loadout};
use raster::{Filter, Tint};
use std::path::{Path, PathBuf};

mod class_icons;
mod effects_ui;
mod icons;
mod prefs;
mod setup;
mod theme;
use std::collections::BTreeMap;
use theme::*;

fn main() -> eframe::Result<()> {
    let full = std::env::args_os().any(|a| a == "--fullscreen");
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1280., 856.])
            .with_min_inner_size([900., 610.])
            .with_icon(class_icons::app_icon())
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        concat!("RawCrosshairs  ·  ", env!("CARGO_PKG_VERSION")),
        opts,
        Box::new(move |cc| {
            let mut app = Studio::new(&cc.egui_ctx);
            app.full = full;
            if let Some(scene) = std::env::args_os()
                .find_map(|s| s.to_str()?.strip_prefix("--scene=").map(str::to_owned))
            {
                app.scene.select(&scene);
            }
            app.panel = !full || !std::env::args_os().any(|a| a == "--clean");
            if let Some(key) = std::env::args_os()
                .find_map(|s| s.to_str()?.strip_prefix("--weapon=").map(str::to_owned))
            {
                let file = format!("tf_weapon_{key}.txt");
                if let Some(i) = WEAPONS.iter().position(|w| w.script == file) {
                    app.choose_weapon(i);
                }
            }
            Ok(Box::new(app))
        }),
    )
}

type Snapshot = (
    std::collections::BTreeMap<&'static str, Edit>,
    std::collections::BTreeMap<&'static str, &'static str>,
    BTreeMap<&'static str, Edit>,
);
struct Studio {
    artwork: class_icons::Artwork,
    prefs: prefs::Prefs,
    drafts: BTreeMap<&'static str, Edit>,
    last_weapon: [usize; 9],
    advanced: bool,
    hex: String,
    saved_mark: Option<(String, std::time::Instant)>,
    loadout: Loadout,
    id: usize,
    thumbs: Vec<TextureHandle>,
    gallery: bool,
    browse_anchor: Rect,
    collection: usize,
    search: String,
    motion: defaults::Motion,
    weapon_thumbs: std::collections::BTreeMap<&'static str, (Edit, TextureHandle)>,
    panel: bool,
    review: bool,
    preserve: bool,
    history: Vec<Snapshot>,
    only_class: bool,
    slots: [bool; 4],
    auto: bool,
    native: bool,
    stock_scale: u32,
    extra: bool,
    effect_target: Option<&'static str>,
    effect_choice: Option<&'static str>,
    original: Baked,
    details: bool,
    quit_pending: bool,
    base: u32,
    scale: u32,
    rgb: [u8; 3],
    mode: usize,
    filter: usize,
    result: Baked,
    texture: TextureHandle,
    before: TextureHandle,
    dirty: bool,
    scene: scene::Scene,
    zoom: usize,
    full: bool,
    message: Option<(String, bool)>,
}

fn upload(ctx: &Context, b: &Baked) -> TextureHandle {
    let n = b.settings.region() as usize;
    ctx.load_texture(
        "reticle",
        ColorImage::from_rgba_unmultiplied([n, n], &b.crop),
        TextureOptions::NEAREST,
    )
}

impl Studio {
    fn new(ctx: &Context) -> Self {
        style(ctx);
        let tf = steam::find_custom().and_then(|p| Self::resolve_tf(&p));
        let mut studio = Self::at(ctx, tf);
        studio.prefs = prefs::Prefs::load();
        if studio.prefs.dark {
            theme(ctx, true);
        }
        studio
    }
    fn at(ctx: &Context, tf: Option<PathBuf>) -> Self {
        let loadout = Loadout::from(tf);
        let thumbs = loadout
            .scan
            .library
            .iter()
            .map(|src| Self::thumbnail(ctx, src))
            .collect();
        let id = loadout.sample;
        let src = &loadout.scan.library[id];
        let rgb = [0, 255, 0];
        let original = Baked::build(
            src,
            Settings {
                native: false,
                base: 64,
                auto: true,
                scale: 46,
                tint: Tint::Original,
                filter: Filter::Crisp,
            },
        );
        let texture = upload(ctx, &original);
        let result = original.recolored(Tint::Ink(rgb));
        let mut studio = Self {
            artwork: class_icons::Artwork::new(ctx),
            prefs: Default::default(),
            drafts: Default::default(),
            last_weapon: std::array::from_fn(|class| {
                WEAPONS.iter().position(|w| w.class == class).unwrap()
            }),
            advanced: false,
            hex: "00FF00".into(),
            saved_mark: None,
            id,
            loadout,
            thumbs,
            gallery: false,
            browse_anchor: Rect::ZERO,
            collection: 0,
            search: String::new(),
            motion: Default::default(),
            weapon_thumbs: Default::default(),
            panel: true,
            review: false,
            preserve: false,
            history: vec![],
            only_class: false,
            slots: [false; 4],
            auto: true,
            native: false,
            stock_scale: 32,
            extra: false,
            effect_target: None,
            effect_choice: None,
            original,
            details: false,
            quit_pending: false,
            base: 64,
            scale: 46,
            rgb,
            mode: 1,
            filter: 0,
            result,
            before: texture.clone(),
            texture,
            dirty: true,
            scene: scene::Scene::new(),
            zoom: 0,
            full: false,
            message: None,
        };
        studio.reset_weapon(0);
        studio.refresh(ctx);
        studio
    }
    fn settings(&self) -> Settings {
        if let Some(settings) = self.src().kind.fixed() {
            return settings;
        }
        let tint = match self.mode {
            0 => Tint::Original,
            1 => Tint::Ink(self.rgb),
            _ => Tint::Solid(self.rgb),
        };
        Settings {
            native: self.native,
            base: if self.native {
                self.src().width.max(self.src().height)
            } else {
                self.base
            },
            auto: self.auto,
            scale: self.scale,
            tint,
            filter: if self.native {
                if self.src().point {
                    Filter::Sharp
                } else {
                    Filter::Smooth
                }
            } else {
                Filter::UI[self.filter]
            },
        }
    }
    fn refresh(&mut self, ctx: &Context) {
        if self.auto
            && !self.native
            && self.src().kind == defaults::Kind::Static
            && (self.dirty
                || self.result.settings.scale != self.scale
                || self.result.settings.base != self.base)
        {
            let src = self.src();
            self.filter = raster::recommended(
                src.preferred,
                &src.pixels,
                src.width,
                src.height,
                self.settings().region(),
            )
            .tab();
        }
        let next = self.settings();
        if self.dirty || self.result.settings != next {
            if self.dirty
                || self.result.settings.native != next.native
                || self.result.settings.scale != next.scale
                || self.result.settings.base != next.base
                || self.result.settings.filter != next.filter
            {
                let source = &self.loadout.scan.library[self.id];
                let frame = self.motion.image(source);
                let before = Baked::build(
                    frame.as_ref().unwrap_or(source),
                    Settings {
                        tint: Tint::Original,
                        ..next
                    },
                );
                self.before = upload(ctx, &before);
                self.original = before;
            }
            self.original.settings.auto = next.auto;
            self.result = self.original.recolored(next.tint);
            self.texture = if next.tint == Tint::Original {
                self.before.clone()
            } else {
                upload(ctx, &self.result)
            };
            self.dirty = false;
        }
    }
    fn load(&mut self, path: &Path) {
        match Source::load(path) {
            Ok(src) => {
                let id = self.loadout.scan.library.len();
                self.loadout.scan.library.push(src);
                self.choose_source(id);
                self.message = None;
                self.dirty = true;
            }
            Err(e) => self.message = Some((e, true)),
        }
    }
    fn open(&mut self) {
        let picker = rfd::FileDialog::new().add_filter("Crosshair", &["png", "vtf"]);
        if let Some(path) = picker.pick_file() {
            self.load(&path);
        }
    }
    fn export(&mut self) {
        if let Some(dir) = rfd::FileDialog::new()
            .set_title("Choose where to create a new crosshair folder")
            .pick_folder()
        {
            self.message = Some(
                match self.result.export(&dir, &self.src().title, self.src().kind) {
                    Ok(path) => (format!("Exported to {}", path.display()), false),
                    Err(e) => (e, true),
                },
            );
        }
    }
    fn set_full(&mut self, ctx: &Context, on: bool) {
        self.full = on;
        self.panel = true;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(on));
        ctx.request_repaint();
    }
    fn preview(&mut self, ctx: &Context, canvas: &Painter, r: Rect, full: bool) {
        let p = canvas.with_clip_rect(r);
        let r = self.scene.paint(&p, r);
        let original = ctx.input(|i| i.key_down(Key::Space)) && !ctx.wants_keyboard_input();
        let tex = if original {
            &self.before
        } else {
            &self.texture
        };
        let dpi = ctx.pixels_per_point();
        let zoom = if full { 1 } else { [1, 4, 8][self.zoom] };
        let side = tex.size()[0] * zoom;
        let center = (r.center().to_vec2() * dpi).round();
        let origin = (center - Vec2::splat((side / 2) as f32)).to_pos2() / dpi;
        let dst = Rect::from_min_size(origin, Vec2::splat(side as f32 / dpi));
        let crop = if original {
            &self.original.crop
        } else {
            &self.result.crop
        };
        let tex = self.scene.corrected(ctx, dst, r, tex, crop);
        p.image(
            tex.id(),
            dst,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
    }
}
impl eframe::App for Studio {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        // Request fullscreen once the native window exists. On Windows,
        // specifying both the initial size and fullscreen can pin the surface
        // to the windowed resolution.
        if self.full && ctx.cumulative_pass_nr() == 0 {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(true));
        }
        self.show(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn press(key: Key) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }
    pub(super) fn render(ctx: &Context, studio: &mut Studio, events: Vec<Event>) -> FullOutput {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1080., 688.))),
            events,
            ..Default::default()
        };
        ctx.run(input, |ctx| studio.show(ctx))
    }
    pub(super) fn click(ctx: &Context, studio: &mut Studio, caption: &str) {
        for _ in 0..3 {
            render(ctx, studio, vec![]);
        }
        let out = render(ctx, studio, vec![]);
        let pos = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == caption => {
                    let center = t.pos + t.galley.size() / 2.;
                    s.clip_rect.contains(center).then_some(center)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Control outside the visible menu: {caption}"));
        let event = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        render(ctx, studio, vec![Event::PointerMoved(pos), event(true)]);
        render(ctx, studio, vec![event(false)]);
    }

    #[test]
    fn light_default_and_header_controls_work_without_a_game() {
        let ctx = Context::default();
        style(&ctx);
        let mut editor = Studio::at(&ctx, None);
        let out = render(&ctx, &mut editor, vec![]);
        assert!(!ctx.style().visuals.dark_mode && !editor.prefs.dark);
        assert!(!out.shapes.iter().any(|sh| matches!(&sh.shape,
            Shape::Text(t) if matches!(t.galley.text(), "Locate TF2" | "TF2 setup"))));
        click(&ctx, &mut editor, egui_phosphor::regular::MOON);
        render(&ctx, &mut editor, vec![]);
        assert!(ctx.style().visuals.dark_mode && editor.prefs.dark);
        click(&ctx, &mut editor, egui_phosphor::regular::SUN);
        render(&ctx, &mut editor, vec![]);
        assert!(!ctx.style().visuals.dark_mode && !editor.prefs.dark);
        click(&ctx, &mut editor, egui_phosphor::regular::GEAR);
        assert!(editor.details);
    }

    #[test]
    fn switching_classes_and_rebinding_preserves_imported_drafts_and_the_queue() {
        let ctx = Context::default();
        style(&ctx);
        let mut editor = Studio::at(&ctx, None);
        editor.choose_weapon(1);
        let first = editor.loadout.active();
        let mut sprite = Source::example();
        sprite.title = "My imported crosshair".into();
        let id = editor.loadout.scan.library.len();
        editor.loadout.scan.library.push(sprite);
        editor.choose_source(id);
        editor.scale = 50;
        render(&ctx, &mut editor, vec![]);
        editor.assign();
        editor.scale = 58;
        render(&ctx, &mut editor, vec![press(Key::Num2)]);
        assert_eq!(WEAPONS[editor.loadout.current].class, 1);
        let root =
            std::env::temp_dir().join(format!("rawcrosshairs-rebind-{}", std::process::id()));
        for path in [Some(root), None] {
            editor.rebind(&ctx, path);
            let draft = editor.drafts[first];
            let queued = editor.loadout.pending[first];
            assert_eq!(queued.settings.scale, 50);
            assert_eq!(draft.settings.scale, 58);
            assert_eq!(draft.id, queued.id);
            assert_eq!(
                editor.loadout.scan.library[draft.id].title,
                "My imported crosshair"
            );
        }
        render(&ctx, &mut editor, vec![press(Key::Num1)]);
        assert_eq!(editor.loadout.current, 1);
        assert_eq!(editor.scale, 58);
        editor.undo();
        assert!(editor.loadout.pending.is_empty());
        assert_eq!(editor.scale, 58);
    }

    #[test]
    fn repeated_bulk_apply_does_not_remove_a_newer_draft_on_an_unchanged_target() {
        let ctx = Context::default();
        style(&ctx);
        let mut editor = Studio::at(&ctx, None);
        editor.only_class = true;
        editor.slots[0] = true;
        editor.assign();
        editor.choose_weapon(1);
        editor.scale = 49;
        editor.choose_weapon(0);
        let previous = editor.loadout.pending.clone();
        editor.slots[0] = true;
        editor.assign();
        assert_eq!(editor.loadout.pending, previous);
        editor.choose_weapon(1);
        assert_eq!(editor.scale, 49);
    }

    #[test]
    fn overriding_and_resetting_rgb_reuses_the_same_unmodified_shape() {
        let ctx = Context::default();
        style(&ctx);
        let mut editor = Studio::at(&ctx, None);
        editor.choose_source(editor.id);
        editor.scale = 46;
        editor.refresh(&ctx);
        let texture = editor.before.id();
        let shape = editor.result.crop.clone();
        let settings = editor.settings();
        let bounds = editor.result.visible;
        click(&ctx, &mut editor, "Override");
        assert_eq!(editor.mode, 1);
        for rgb in [
            [255, 0, 0],
            [0, 255, 0],
            [2, 4, 8],
            [255, 76, 151],
            [0, 0, 0],
            [0, 255, 0],
        ] {
            editor.rgb = rgb;
            render(&ctx, &mut editor, vec![]);
            assert_eq!(editor.before.id(), texture);
            assert_eq!(
                editor.settings(),
                Settings {
                    tint: Tint::Ink(rgb),
                    ..settings
                }
            );
            assert_eq!(editor.result.visible, bounds);
            assert_eq!(
                editor.result.crop,
                Baked::build(editor.src(), editor.settings()).crop
            );
            for (p, q) in shape
                .as_chunks::<4>()
                .0
                .iter()
                .zip(editor.result.crop.as_chunks::<4>().0)
            {
                assert_eq!(p[3], q[3]);
                if p[..3] == [0; 3] && p[3] != 0 {
                    assert_eq!(q[..3], [0; 3]);
                }
            }
        }
        click(&ctx, &mut editor, "Original");
        assert_eq!(editor.result.crop, shape);
        assert_eq!(editor.texture.id(), texture);
        assert!(editor.loadout.pending.is_empty());
    }

    #[test]
    fn preview_then_assign_a_different_slot_and_undo() {
        let ctx = Context::default();
        style(&ctx);
        let mut editor = Studio::at(&ctx, None);
        click(&ctx, &mut editor, "Smooth");
        assert!(!editor.auto);
        assert!(editor.loadout.pending.is_empty());
        click(&ctx, &mut editor, "Melee");
        assert!(editor.loadout.pending.is_empty());
        click(&ctx, &mut editor, "Apply to all melee   ·   17");
        assert_eq!(
            editor.loadout.pending_keys(),
            editor.loadout.targets(false, [false, false, true, false])
        );
        assert!(!editor.loadout.pending.contains_key(editor.loadout.active()));
        click(&ctx, &mut editor, "Auto");
        click(&ctx, &mut editor, "Only Scout");
        click(&ctx, &mut editor, "All slots");
        click(&ctx, &mut editor, "Apply to 12 Scout weapons");
        assert!(
            editor.loadout.pending[editor.loadout.active()]
                .settings
                .auto
        );
        click(&ctx, &mut editor, "Undo");
        assert_eq!(
            editor.loadout.pending_keys(),
            editor.loadout.targets(false, [false, false, true, false])
        );
        click(&ctx, &mut editor, "Undo");
        assert!(editor.loadout.pending_keys().is_empty());
        click(&ctx, &mut editor, "Soldier");
        assert_eq!(WEAPONS[editor.loadout.current].class, 1);
        click(&ctx, &mut editor, "Air Strike");
        assert_eq!(
            editor.loadout.active(),
            "tf_weapon_rocketlauncher_airstrike.txt"
        );
        click(&ctx, &mut editor, "Clear");
        click(&ctx, &mut editor, "Apply to Air Strike");
        editor.choose_weapon(0);
        click(&ctx, &mut editor, "Soldier");
        click(&ctx, &mut editor, "Air Strike");
        assert!(editor.auto);
    }

    #[test]
    fn only_current_class_intersects_slot_choices_and_refreshes_when_class_changes() {
        let ctx = Context::default();
        style(&ctx);
        let mut editor = Studio::at(&ctx, None);
        click(&ctx, &mut editor, "Only Scout");
        click(&ctx, &mut editor, "Primaries");
        assert!(editor.loadout.pending_keys().is_empty());
        click(&ctx, &mut editor, "Apply to Scout primaries   ·   4");
        assert_eq!(editor.loadout.pending.len(), 4);
        for w in WEAPONS {
            assert_eq!(
                editor.loadout.pending.contains_key(w.script),
                w.class == 0 && w.slot == "Primary"
            );
        }
        click(&ctx, &mut editor, "Undo");
        assert_eq!(editor.slots, [false; 4]);
        click(&ctx, &mut editor, "Primaries");
        click(&ctx, &mut editor, "Secondaries");
        click(&ctx, &mut editor, "Apply to 8 Scout weapons");
        assert_eq!(editor.loadout.pending.len(), 8);
        click(&ctx, &mut editor, "Undo");
        click(&ctx, &mut editor, "Soldier");
        click(&ctx, &mut editor, "Primaries");
        click(&ctx, &mut editor, "Apply to Soldier primaries   ·   4");
        for w in WEAPONS {
            assert_eq!(
                editor.loadout.pending.contains_key(w.script),
                w.class == 1 && w.slot == "Primary"
            );
        }
        click(&ctx, &mut editor, "Undo");
        click(&ctx, &mut editor, "Only Soldier");
        click(&ctx, &mut editor, "Primaries");
        click(&ctx, &mut editor, "Apply to all primaries   ·   24");
        assert_eq!(editor.loadout.pending.len(), 24);
        assert!(editor.loadout.pending.keys().all(|&key| WEAPONS
            .iter()
            .any(|w| w.slot == "Primary" && w.script == key)));
    }

    #[test]
    fn use_single_effect_picker_and_undo_without_touching_crosshairs() {
        let ctx = Context::default();
        style(&ctx);
        let mut editor = Studio::at(&ctx, None);
        for &key in effects::WEAPONS {
            editor.loadout.scan.scripts.insert(
                key.into(),
                "WeaponData { ExplosionEffect ExplosionCore_wall }".into(),
            );
        }
        click(&ctx, &mut editor, "Explosion effects");
        assert!(editor.extra);
        click(&ctx, &mut editor, "TF2 default");
        click(&ctx, &mut editor, "Muzzle flash");
        click(&ctx, &mut editor, "Queue effect");
        assert!(!editor.extra);
        assert_eq!(editor.loadout.effects.len(), 6);
        assert!(editor.loadout.pending.is_empty());
        click(&ctx, &mut editor, "Review & install   ·   6");
        assert!(editor.review);
        click(&ctx, &mut editor, "Close   Esc");
        click(&ctx, &mut editor, "Undo");
        assert!(editor.loadout.pending_keys().is_empty());
    }

    #[test]
    fn fullscreen_keys_wheel_and_color_preview() {
        let ctx = Context::default();
        style(&ctx);
        let mut editor = Studio::at(&ctx, None);
        render(&ctx, &mut editor, vec![]);
        let out = render(&ctx, &mut editor, vec![press(Key::F)]);
        assert!(editor.full);
        assert!(out.viewport_output[&ViewportId::ROOT]
            .commands
            .iter()
            .any(|c| matches!(c, ViewportCommand::Fullscreen(true))));
        let out = render(
            &ctx,
            &mut editor,
            vec![
                Event::PointerMoved(pos2(200., 100.)),
                press(Key::Space),
                Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: vec2(0., 40.),
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        assert_eq!(editor.scale, 47);
        let actual = editor.scene.displayed_id(&editor.before);
        assert!(out.shapes.iter().any(|sh|matches!(&sh.shape,Shape::Mesh(mesh) if mesh.texture_id==actual && mesh.calc_bounds().size()==vec2(94.,94.))));
        assert!(editor.loadout.pending.is_empty());
        render(&ctx, &mut editor, vec![press(Key::Escape)]);
        assert!(!editor.full);
    }

    #[test]
    fn fullscreen_controls_edit_in_place_and_hide_without_moving_center() {
        let ctx = Context::default();
        style(&ctx);
        let mut editor = Studio::at(&ctx, None);
        editor.full = true;
        editor.scene.select("scope");
        let frame = |studio: &mut Studio, events| {
            let mut input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(2560., 1440.) / 1.5)),
                events,
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(1.5);
            ctx.run(input, |ctx| studio.show(ctx))
        };
        for _ in 0..5 {
            frame(&mut editor, vec![]);
        }
        let view = frame(&mut editor, vec![]);
        let hide = view
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text().starts_with("Hide") => {
                    Some(t.pos + t.galley.size() / 2.)
                }
                _ => None,
            })
            .expect("visible toolbar");
        assert!(hide.x > 1400. && hide.y < 100.);
        let click = |pressed| Event::PointerButton {
            pos: hide,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(&mut editor, vec![Event::PointerMoved(hide), click(true)]);
        frame(&mut editor, vec![click(false)]);
        assert!(!editor.panel);
        let hidden = frame(&mut editor, vec![]);
        for out in [&view, &hidden] {
            let bounds = out
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Mesh(m)
                        if m.texture_id == editor.scene.displayed_id(&editor.texture) =>
                    {
                        Some(m.calc_bounds())
                    }
                    _ => None,
                })
                .unwrap();
            assert_eq!((bounds.center().to_vec2() * 1.5).round(), vec2(1280., 720.));
            assert_eq!((bounds.size() * 1.5).round(), vec2(92., 92.));
        }
        frame(&mut editor, vec![press(Key::H)]);
        assert!(editor.panel);
    }
}
