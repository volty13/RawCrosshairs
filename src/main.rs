#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod arcs;
mod assets;
mod catalog;
mod config;
mod decode;
mod install;
mod interface;
mod kv;
mod loadout;
mod raster;
mod recipe;
mod scan;
mod scene;
mod steam;
mod vpk;
mod vtf;

use assets::{Baked, Settings, Source};
use catalog::{CLASSES, WEAPONS};
use eframe::egui::*;
use loadout::{Edit, Loadout};
use raster::{Filter, Tint};
use std::path::{Path, PathBuf};

const BG: Color32 = Color32::from_rgb(19, 22, 26);
const PANEL: Color32 = Color32::from_rgb(28, 32, 38);
const WELL: Color32 = Color32::from_rgb(40, 46, 54);
const LINE: Color32 = Color32::from_rgb(57, 65, 74);
const MUTED: Color32 = Color32::from_rgb(171, 182, 193);
const TEXT: Color32 = Color32::from_rgb(240, 243, 245);
const ACCENT: Color32 = Color32::from_rgb(145, 239, 188);

fn main() -> eframe::Result<()> {
    let full = std::env::args_os().any(|a| a == "--fullscreen");
    let mut icon = raster::example().0;
    for pixel in icon.as_chunks_mut::<4>().0 {
        *pixel = if pixel[0] > 0 {
            [22, 33, 37, 255]
        } else {
            [145, 239, 188, 255]
        };
    }
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1216., 812.])
            .with_min_inner_size([832., 568.])
            .with_icon(IconData {
                rgba: icon,
                width: 64,
                height: 64,
            })
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        concat!("Reticle  /  TF2 crosshairs  ·  ", env!("CARGO_PKG_VERSION")),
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

fn style(ctx: &Context) {
    let mut v = Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = BG;
    v.override_text_color = Some(TEXT);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, LINE);
    v.widgets.inactive.weak_bg_fill = WELL;
    v.widgets.inactive.bg_fill = LINE;
    v.widgets.hovered.weak_bg_fill = LINE;
    v.widgets.hovered.bg_stroke = Stroke::new(1_f32, ACCENT);
    v.widgets.active.bg_stroke = Stroke::new(1_f32, ACCENT);
    v.selection.bg_fill = Color32::from_rgb(43, 83, 70);
    v.selection.stroke = Stroke::new(1_f32, ACCENT);
    v.slider_trailing_fill = true;
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(8., 9.);
        s.spacing.button_padding = vec2(11., 6.);
        s.spacing.interact_size.y = 28.;
        s.spacing.slider_width = 180.;
        s.spacing.slider_rail_height = 5.;
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
    });
}

fn label(s: impl Into<String>) -> RichText {
    RichText::new(s).size(13.).color(MUTED)
}
fn section(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).color(ACCENT).size(12.).strong());
}
fn tabs(ui: &mut Ui, labels: &[&str], v: &mut usize) {
    let w = (ui.available_width() - 4. * (labels.len() - 1) as f32) / labels.len() as f32;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        for (i, text) in labels.iter().enumerate() {
            let on = i == *v;
            let btn =
                Button::new(
                    RichText::new(*text)
                        .size(13.)
                        .color(if on { ACCENT } else { TEXT }),
                )
                .fill(if on {
                    Color32::from_rgb(38, 67, 59)
                } else {
                    WELL
                })
                .stroke(if on {
                    Stroke::new(1_f32, ACCENT)
                } else {
                    Stroke::NONE
                });
            if ui.add_sized([w, 30.], btn).clicked() {
                *v = i;
            }
        }
    });
}

struct Studio {
    loadout: Loadout,
    id: usize,
    thumbs: Vec<TextureHandle>,
    panel: bool,
    review: bool,
    preserve: bool,
    scope: usize,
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
        Self::at(ctx, tf)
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
        let result = Baked::build(
            src,
            Settings {
                base: 64,
                scale: 46,
                tint: Tint::Ink(rgb),
                filter: Filter::Crisp,
            },
        );
        let texture = upload(ctx, &result);
        let mut studio = Self {
            id,
            loadout,
            thumbs,
            panel: true,
            review: false,
            preserve: true,
            scope: 0,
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
        studio.choose_weapon(0);
        studio.refresh(ctx);
        studio
    }
    fn settings(&self) -> Settings {
        let tint = match self.mode {
            0 => Tint::Original,
            1 => Tint::Ink(self.rgb),
            _ => Tint::Solid(self.rgb),
        };
        Settings {
            base: self.base,
            scale: self.scale,
            tint,
            filter: Filter::UI[self.filter],
        }
    }
    fn refresh(&mut self, ctx: &Context) {
        let next = self.settings();
        if self.dirty || self.result.settings != next {
            if self.dirty
                || self.result.settings.scale != next.scale
                || self.result.settings.base != next.base
                || self.result.settings.filter != next.filter
            {
                self.before = upload(
                    ctx,
                    &Baked::build(
                        self.src(),
                        Settings {
                            tint: Tint::Original,
                            ..next
                        },
                    ),
                );
            }
            self.result = Baked::build(self.src(), next);
            self.texture = upload(ctx, &self.result);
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
            self.message = Some(match self.result.export(&dir, &self.src().title) {
                Ok(path) => (format!("Exported to {}", path.display()), false),
                Err(e) => (e, true),
            });
        }
    }
    fn set_full(&mut self, ctx: &Context, on: bool) {
        self.full = on;
        self.panel = true;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(on));
        ctx.request_repaint();
    }
    fn controls(&mut self, ui: &mut Ui) {
        ui.set_width(282.);
        ui.spacing_mut().item_spacing.y = 6.;
        self.pickers(ui);
        ui.separator();
        section(ui, "SIZE");
        ui.horizontal(|ui| {
            ui.label("Canvas at scale 32");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(DragValue::new(&mut self.base).range(2..=768).suffix(" px"));
            });
        })
        .response
        .on_hover_text(
            "The longer side of your image fits this square. Transparent margins count.",
        );
        ui.horizontal(|ui| {
            ui.label("TF2 scale");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(DragValue::new(&mut self.scale).range(8..=96));
            });
        });
        ui.spacing_mut().slider_width = ui.available_width();
        ui.add(Slider::new(&mut self.scale, 8..=96).show_value(false));
        tabs(ui, &["Crisp", "Smooth", "Pixel"], &mut self.filter);
        ui.label(label(match Filter::UI[self.filter] {
            Filter::Crisp if self.src().preferred == Filter::Sharp => {
                "Try Pixel for thinner, harder edges."
            }
            Filter::Crisp => "Anti-aliased edges at the selected size.",
            Filter::Smooth => "Soft transitions between source pixels.",
            Filter::Sharp => "Keeps straight edges on the pixel grid.",
        }));
        ui.separator();
        section(ui, "COLOR");
        tabs(ui, &["Original", "Tint", "Solid"], &mut self.mode);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.;
            for c in [
                [255, 255, 255],
                [0, 255, 0],
                [0, 226, 255],
                [255, 76, 151],
                [255, 221, 24],
                [255, 82, 56],
            ] {
                let (rect, res) = ui.allocate_exact_size(vec2(27., 28.), Sense::click());
                let col = Color32::from_rgb(c[0], c[1], c[2]);
                ui.painter().circle_filled(rect.center(), 10., col);
                if self.mode != 0 && c == self.rgb || res.hovered() {
                    ui.painter()
                        .circle_stroke(rect.center(), 13., Stroke::new(1.5_f32, TEXT));
                }
                if res
                    .on_hover_text(format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]))
                    .clicked()
                {
                    self.rgb = c;
                    if self.mode == 0 {
                        self.mode = 1;
                    }
                }
            }
            let response = ui.color_edit_button_srgb(&mut self.rgb);
            if response.changed() && self.mode == 0 {
                self.mode = 1;
            }
            response.on_hover_text("Custom RGB");
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            for (idx, ch) in ["R", "G", "B"].iter().enumerate() {
                ui.label(label(*ch));
                if ui
                    .add_sized(
                        [57., 26.],
                        DragValue::new(&mut self.rgb[idx]).range(0..=255),
                    )
                    .changed()
                    && self.mode == 0
                {
                    self.mode = 1;
                }
            }
        });
        ui.label(label(match self.mode {
            0 => "Keep the original image colors.",
            1 => "Recolor white and keep dark outlines.",
            _ => "Recolor all visible pixels, including outlines.",
        }));
        ui.separator();
        self.actions(ui);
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
    fn press(key: Key) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }
    fn render(ctx: &Context, studio: &mut Studio, events: Vec<Event>) -> FullOutput {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1080., 688.))),
            events,
            ..Default::default()
        };
        ctx.run(input, |ctx| studio.show(ctx))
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
        assert!(out.shapes.iter().any(|sh|matches!(&sh.shape,Shape::Mesh(mesh) if mesh.texture_id==editor.before.id() && mesh.calc_bounds().size()==vec2(94.,94.))));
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
                    Shape::Mesh(m) if m.texture_id == editor.texture.id() => Some(m.calc_bounds()),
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
