//! Preview backgrounds. Keep only one full-resolution texture and small picker thumbnails.

use crate::icons::{icon, Icon};
use eframe::egui::{self, vec2, Color32, ColorImage, Context, Rect, TextureHandle, TextureOptions};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};

// A single static table prevents separate codegen units from embedding
// another complete copy of the bundled JPEG files.
static SHOTS: &[(&str, &[u8])] = &[
    ("Sunshine", include_bytes!("../scenes/sunshine.jpg")),
    ("Snakewater", include_bytes!("../scenes/snakewater.jpg")),
    ("Scout · Near", include_bytes!("../scenes/scout_near.jpg")),
    ("Scout · Mid", include_bytes!("../scenes/scout_mid.jpg")),
    ("Scout · Far", include_bytes!("../scenes/scout_far.jpg")),
    (
        "Soldier · Near",
        include_bytes!("../scenes/soldier_near.jpg"),
    ),
    ("Soldier · Mid", include_bytes!("../scenes/soldier_mid.jpg")),
    ("Soldier · Far", include_bytes!("../scenes/soldier_far.jpg")),
    (
        "Sniper · Distant headshot",
        include_bytes!("../scenes/scope.jpg"),
    ),
    (
        "Soldier · High rocket jump",
        include_bytes!("../scenes/jump.jpg"),
    ),
];
const SCOPED: usize = 8;
const SCENE_NAMES: &[&str] = &[
    "sunshine",
    "snakewater",
    "scout_near",
    "scout_mid",
    "scout_far",
    "soldier_near",
    "soldier_mid",
    "soldier_far",
    "scope",
    "jump",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Background {
    Shot(usize),
    Custom,
    Dark,
    Light,
}

impl Background {
    fn matte(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgb(39, 45, 54),
            Self::Light => Color32::from_rgb(226, 230, 233),
            _ => Color32::from_gray(10),
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Shot(i) => SHOTS[i].0,
            Self::Custom => "Custom image",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
}

struct SceneTexture {
    handle: TextureHandle,
    image: Arc<ColorImage>,
}

impl SceneTexture {
    fn new(ctx: &Context, image: ColorImage) -> Self {
        let image = Arc::new(image);
        let handle = ctx.load_texture("reticle_scene", image.clone(), TextureOptions::LINEAR);
        Self { handle, image }
    }
}

#[derive(PartialEq)]
struct CorrectionKey {
    source: egui::TextureId,
    scene: Background,
    image: Option<egui::TextureId>,
    dst: Rect,
    image_rect: Rect,
    dpi: f32,
    lens: bool,
}

#[derive(Default)]
struct Thumbnails {
    handles: [Option<TextureHandle>; SHOTS.len()],
    pending: Option<mpsc::Receiver<(usize, ColorImage)>>,
}

impl Thumbnails {
    // Start on first hover or keyboard activation. A single worker decodes
    // one JPEG at a time, never blocking the picker or retaining full scenes.
    fn prepare(&mut self, ctx: &Context) {
        if self.pending.is_none() {
            let (send, receive) = mpsc::channel();
            self.pending = Some(receive);
            let ctx = ctx.clone();
            let _ = std::thread::Builder::new()
                .name("scene-thumbnails".into())
                .spawn(move || {
                    for (i, &(_, bytes)) in SHOTS.iter().enumerate() {
                        let Ok(image) = image::load_from_memory(bytes) else {
                            continue;
                        };
                        let rgb = image.thumbnail_exact(256, 144).into_rgb8();
                        let small = ColorImage::from_rgb([256, 144], rgb.as_raw());
                        if send.send((i, small)).is_err() {
                            break;
                        }
                        ctx.request_repaint();
                    }
                });
        }
        if let Some(pending) = &self.pending {
            for (i, image) in pending.try_iter() {
                self.handles[i] =
                    Some(ctx.load_texture(SCENE_NAMES[i], image, TextureOptions::LINEAR));
            }
        }
    }
}

pub struct Scene {
    current: Background,
    texture: Option<SceneTexture>,
    // Keep just the last rendered patch. None inside the tuple means the
    // original had no partial alpha and needs no additional GPU allocation.
    correction: Option<(CorrectionKey, Option<TextureHandle>)>,
    custom: Option<PathBuf>,
    lens: bool,
    thumbnails: Thumbnails,
}

impl Scene {
    pub fn new() -> Self {
        Self {
            current: Background::Shot(0),
            texture: None,
            correction: None,
            custom: None,
            lens: true,
            thumbnails: Thumbnails::default(),
        }
    }

    pub fn select(&mut self, name: &str) {
        if let Some(i) = SCENE_NAMES.iter().position(|&s| s == name) {
            self.current = Background::Shot(i);
            self.texture = None;
        }
    }

    pub fn selector(&mut self, ui: &mut egui::Ui) {
        let mut next = self.current;
        let mut browse = false;
        let id = ui.make_persistent_id("scene_picker");
        let button = ui
            .horizontal(|ui| {
                let label = ui.label(egui::RichText::new("Scene").size(13.0));
                self.trigger(ui, ui.memory(|m| m.is_popup_open(id)))
                    .labelled_by(label.id)
            })
            .inner;
        if button.clicked() {
            ui.memory_mut(|m| m.toggle_popup(id));
        }
        let open = ui.memory(|m| m.is_popup_open(id));
        if button.hovered() || open {
            self.thumbnails.prepare(ui.ctx());
        }
        let screen = ui.ctx().screen_rect();
        let above = button.rect.top() - screen.top();
        let below = screen.bottom() - button.rect.bottom();
        let direction = if below >= above {
            egui::AboveOrBelow::Below
        } else {
            egui::AboveOrBelow::Above
        };
        egui::popup::popup_above_or_below_widget(
            ui,
            id,
            &button,
            direction,
            egui::popup::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                ui.set_width((screen.width() - 42.).clamp(210., 380.));
                ui.spacing_mut().item_spacing = vec2(8., 7.);
                ui.spacing_mut().button_padding = vec2(9., 5.);
                let top = ui.cursor().top();
                let mut picked = None;
                ui.horizontal_wrapped(|ui| {
                    for color in [Background::Dark, Background::Light] {
                        if ui
                            .selectable_label(color == self.current, color.title())
                            .clicked()
                        {
                            picked = Some(color);
                        }
                    }
                    if let Some(path) = &self.custom {
                        if ui
                            .selectable_label(self.current == Background::Custom, "Custom image")
                            .on_hover_text(path.display().to_string())
                            .clicked()
                        {
                            picked = Some(Background::Custom);
                        }
                    }
                    browse = ui.button("Open image…").clicked();
                });
                ui.separator();
                let height = (above.max(below) - 32. - (ui.cursor().top() - top)).clamp(96., 684.);
                egui::ScrollArea::vertical()
                    .id_salt("scene_images")
                    .max_height(height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let width = ((ui.available_width() - 18.) * 0.5).floor();
                        for row in (0..SHOTS.len()).step_by(2) {
                            ui.horizontal(|ui| {
                                for i in row..(row + 2).min(SHOTS.len()) {
                                    if self.tile(ui, i, width) {
                                        picked = Some(Background::Shot(i));
                                    }
                                }
                            });
                        }
                    });
                if picked.is_some() || browse {
                    next = picked.unwrap_or(self.current);
                    ui.memory_mut(|m| m.close_popup());
                    ui.ctx().request_repaint();
                }
            },
        );

        if browse || (next == Background::Custom && self.current != Background::Custom) {
            let file = if browse {
                rfd::FileDialog::new()
                    .set_title("Choose a preview background")
                    .add_filter("Image", &["png", "jpg", "jpeg"])
                    .pick_file()
            } else {
                self.custom.clone()
            };
            if let Some(path) = file {
                match open_custom(&path) {
                    Ok(image) => {
                        self.texture = Some(upload(ui.ctx(), image));
                        self.custom = Some(path);
                        self.current = Background::Custom;
                    }
                    Err(error) => {
                        rfd::MessageDialog::new()
                            .set_level(rfd::MessageLevel::Error)
                            .set_title("Could not open this background")
                            .set_description(error.to_string())
                            .show();
                    }
                }
            }
        } else if next != self.current {
            self.current = next;
            self.texture = None;
        }
        if self.current == Background::Shot(SCOPED) {
            ui.checkbox(&mut self.lens, "Show scope rim").on_hover_text(
                "The screenshot stays at TF2’s scoped FOV. Only the rim and guide lines change.",
            );
        }
    }

    fn trigger(&self, ui: &mut egui::Ui, open: bool) -> egui::Response {
        let (r, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 28.), egui::Sense::click());
        let title = self.current.title();
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, ui.is_enabled(), title)
        });
        let p = ui.painter();
        let visuals = ui.style().interact(&response);
        let stroke = if open || response.has_focus() {
            egui::Stroke::new(1.5_f32, crate::accent(ui))
        } else {
            visuals.bg_stroke
        };
        p.rect(r, 6, visuals.weak_bg_fill, stroke, egui::StrokeKind::Inside);
        let mut start = r.left_center() + vec2(7., 0.);
        if r.width() > 152. {
            let mini = Rect::from_center_size(start + vec2(16., 0.), vec2(32., 18.));
            p.rect_filled(mini, 3, self.current.matte());
            if let Some(tex) = &self.texture {
                egui::Image::new(&tex.handle)
                    .corner_radius(3)
                    .paint_at(ui, fit(mini, tex.handle.size_vec2()));
            }
            start.x += 39.;
        }
        let c = r.right_center() - vec2(13., 0.);
        icon(
            p,
            c,
            15.,
            if open {
                Icon::ChevronUp
            } else {
                Icon::ChevronDown
            },
            visuals.text_color(),
        );
        let truncated = caption(ui, title, start, c.x - start.x - 10., visuals.text_color());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        if !open && self.current == Background::Custom {
            if let Some(path) = &self.custom {
                return response.on_hover_text(path.display().to_string());
            }
        }
        if !open && truncated {
            response.on_hover_text(title)
        } else {
            response
        }
    }

    fn tile(&self, ui: &mut egui::Ui, index: usize, width: f32) -> bool {
        let selected = self.current == Background::Shot(index);
        let title = SHOTS[index].0;
        let size = vec2(width - 8., (width - 8.) * 9. / 16.);
        let (r, response) = ui.allocate_exact_size(vec2(width, size.y + 29.), egui::Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                ui.is_enabled(),
                selected,
                title,
            )
        });
        if ui.is_rect_visible(r) {
            let accent = crate::accent(ui);
            let hover = response.hovered() || response.has_focus();
            let p = ui.painter();
            let (fill, text) = if selected {
                (accent.gamma_multiply(0.10), accent)
            } else if hover {
                (
                    ui.visuals().widgets.hovered.weak_bg_fill,
                    ui.visuals().strong_text_color(),
                )
            } else {
                (Color32::TRANSPARENT, ui.visuals().text_color())
            };
            p.rect_filled(r, 7, fill);
            if selected || hover {
                p.rect_stroke(
                    r,
                    7,
                    (if selected { 1.5 } else { 1. }, accent),
                    egui::StrokeKind::Inside,
                );
            }
            let photo = Rect::from_min_size(r.min + vec2(4., 4.), size);
            let tex = self.thumbnails.handles[index].as_ref().or_else(|| {
                self.texture
                    .as_ref()
                    .filter(|_| selected)
                    .map(|t| &t.handle)
            });
            if let Some(tex) = tex {
                egui::Image::new(tex).corner_radius(4).paint_at(ui, photo);
            } else {
                p.rect_filled(photo, 4, ui.visuals().faint_bg_color);
            }
            if selected {
                let center = photo.right_top() + vec2(-14., 14.);
                p.circle_filled(center, 9., accent);
                icon(
                    p,
                    center,
                    15.,
                    Icon::Check,
                    if ui.visuals().dark_mode {
                        Color32::BLACK
                    } else {
                        Color32::WHITE
                    },
                );
            }
            if caption(
                ui,
                title,
                r.left_bottom() + vec2(7., -13.),
                width - 14.,
                text,
            ) {
                return response.on_hover_text(title).clicked();
            }
        }
        response.clicked()
    }

    /// Return the image area, excluding letterboxing. Solid colors fill the viewport.
    pub fn paint(&mut self, p: &egui::Painter, r: Rect) -> Rect {
        if !r.is_positive() {
            return r;
        }
        p.rect_filled(r, 0.0, self.current.matte());
        if let Background::Shot(i) = self.current {
            if self.texture.is_none() {
                match image::load_from_memory(SHOTS[i].1) {
                    Ok(image) => self.texture = Some(upload(p.ctx(), image)),
                    Err(_) => self.current = Background::Dark,
                }
            }
        }
        let Some(texture) = &self.texture else {
            return r;
        };
        let dst = fit(r, texture.handle.size_vec2());
        p.image(
            texture.handle.id(),
            dst,
            Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        if self.lens && self.current == Background::Shot(SCOPED) {
            scope_rim(&p.with_clip_rect(dst), dst);
        }
        dst
    }

    #[cfg(test)]
    pub fn displayed_id(&self, source: &TextureHandle) -> egui::TextureId {
        let (key, corrected) = self.correction.as_ref().expect("preview rendered");
        assert_eq!(key.source, source.id());
        corrected.as_ref().unwrap_or(source).id()
    }

    #[cfg(test)]
    pub fn set_rgb(&mut self, ctx: &Context, rgb: &[u8], w: usize, h: usize) {
        self.current = Background::Custom;
        self.texture = Some(SceneTexture::new(ctx, ColorImage::from_rgb([w, h], rgb)));
    }

    /// egui blends translucent meshes in display space. Bake only partial
    /// crosshair pixels against the current scene in linear light instead.
    /// Sources are immutable and receive a new texture ID on each edit.
    pub fn corrected(
        &mut self,
        ctx: &Context,
        dst: Rect,
        image_rect: Rect,
        tex: &TextureHandle,
        crop: &[u8],
    ) -> TextureHandle {
        let [n, h] = tex.size();
        if n == 0
            || n != h
            || crop.len() != 4 * n * n
            || !dst.is_positive()
            || !image_rect.is_positive()
            || (self.texture.is_none()
                && !matches!(self.current, Background::Dark | Background::Light))
        {
            return tex.clone();
        }
        let dpi = ctx.pixels_per_point();
        let key = CorrectionKey {
            source: tex.id(),
            scene: self.current,
            image: self.texture.as_ref().map(|t| t.handle.id()),
            dst,
            image_rect,
            dpi,
            lens: self.lens,
        };
        if let Some((prev, result)) = &self.correction {
            if prev == &key {
                return result.as_ref().unwrap_or(tex).clone();
            }
        }
        let pixels = crop.as_chunks::<4>().0;
        let corrected = pixels.iter().any(|p| matches!(p[3], 1..=254)).then(|| {
            let matte = self.current.matte().to_array();
            let image = self.texture.as_ref().map(|t| &*t.image);
            let mut out = ColorImage::new([n, n], Color32::TRANSPARENT);
            // Use one scene sample per crosshair texel even when zoomed.
            // Nearest filtering keeps the magnified pixel boundaries intact.
            let origin = (dst.min.to_vec2() * dpi).round();
            let step = (dst.size() * dpi).round() / n as f32;
            for (i, &fg) in pixels.iter().enumerate() {
                let [r, g, b] = match fg[3] {
                    0 => continue,
                    255 => [fg[0], fg[1], fg[2]],
                    _ => {
                        let xy = egui::vec2((i % n) as f32 + 0.5, (i / n) as f32 + 0.5);
                        let pos = ((origin + xy * step) / dpi).to_pos2();
                        let bg = sample(image, image_rect, pos, matte);
                        crate::blend::composite(fg, bg)
                    }
                };
                out.pixels[i] = Color32::from_rgb(r, g, b);
            }
            ctx.load_texture("reticle_preview", out, TextureOptions::NEAREST)
        });
        let result = corrected.as_ref().unwrap_or(tex).clone();
        self.correction = Some((key, corrected));
        result
    }
}

fn caption(ui: &egui::Ui, text: &str, pos: egui::Pos2, width: f32, color: Color32) -> bool {
    let mut job = egui::text::LayoutJob::simple_singleline(
        text.to_owned(),
        egui::FontId::proportional(13.),
        color,
    );
    job.wrap.max_width = width.max(1.);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    let truncated = galley.elided;
    ui.painter()
        .galley(pos - vec2(0., galley.size().y * 0.5), galley, color);
    truncated
}

fn sample(image: Option<&ColorImage>, bounds: Rect, pos: egui::Pos2, matte: [u8; 4]) -> [u8; 3] {
    let Some(image) = image.filter(|_| bounds.contains(pos)) else {
        return [matte[0], matte[1], matte[2]];
    };
    let [w, h] = image.size;
    let uv = (pos - bounds.min) / bounds.size();
    let x = (uv.x * w as f32 - 0.5).clamp(0., (w - 1) as f32);
    let y = (uv.y * h as f32 - 0.5).clamp(0., (h - 1) as f32);
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let pixel = |x, y| image[(x, y)].to_array();
    let p = if x.fract() == 0. && y.fract() == 0. {
        pixel(x0, y0)
    } else {
        crate::blend::bilinear(
            [pixel(x0, y0), pixel(x1, y0), pixel(x0, y1), pixel(x1, y1)],
            x.fract(),
            y.fract(),
        )
    };
    // Custom images may themselves be transparent. egui stores their RGB
    // premultiplied and composites them onto the matte in display space.
    std::array::from_fn(|i| {
        p[i].saturating_add(((u16::from(matte[i]) * (255 - u16::from(p[3])) + 127) / 255) as u8)
    })
}

// TF2 hides the entire scope HUD with cl_drawhud 0. Keep the actual zoomed
// view intact and draw just an optional rim, leaving the center unobstructed.
fn scope_rim(p: &egui::Painter, rect: Rect) {
    use egui::{epaint::Mesh, vec2, Vec2};
    use std::f32::consts::TAU;
    let c = rect.center();
    let radius = rect.height() / 2.0;
    let mut mesh = Mesh::default();
    const STEPS: u32 = 192;
    for (ring, (r, alpha)) in [
        (0.73, 0),
        (0.81, 24),
        (0.88, 98),
        (0.94, 225),
        (0.98, 255),
        (2.1, 255),
    ]
    .into_iter()
    .enumerate()
    {
        for i in 0..STEPS {
            let dir = Vec2::angled(TAU * i as f32 / STEPS as f32);
            mesh.colored_vertex(c + dir * (radius * r), Color32::from_black_alpha(alpha));
            if ring > 0 {
                let a = ring as u32 * STEPS + i;
                let b = ring as u32 * STEPS + (i + 1) % STEPS;
                mesh.add_triangle(a - STEPS, b - STEPS, a);
                mesh.add_triangle(a, b - STEPS, b);
            }
        }
    }
    p.add(mesh);
    for d in [vec2(0., 1.), vec2(0., -1.), vec2(1., 0.), vec2(-1., 0.)] {
        p.line_segment(
            [c + d * (radius * 0.59), c + d * radius],
            egui::Stroke::new((radius * 0.006).max(1.), Color32::from_black_alpha(140)),
        );
    }
}

fn fit(bounds: Rect, pixels: egui::Vec2) -> Rect {
    let scale = (bounds.width() / pixels.x).min(bounds.height() / pixels.y);
    Rect::from_center_size(bounds.center(), pixels * scale)
}

fn open_custom(path: &Path) -> image::ImageResult<image::DynamicImage> {
    let mut reader = image::ImageReader::open(path)?.with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(192 * 1024 * 1024);
    reader.limits(limits);
    reader.decode()
}

fn upload(ctx: &Context, mut image: image::DynamicImage) -> SceneTexture {
    let limit = ctx.input(|i| i.max_texture_side) as u32;
    if image.width().max(image.height()) > limit {
        image = image.resize(limit, limit, image::imageops::FilterType::Triangle);
    }
    let dims = [image.width() as usize, image.height() as usize];
    let pixels = match image {
        image::DynamicImage::ImageRgb8(rgb) => ColorImage::from_rgb(dims, rgb.as_raw()),
        other => ColorImage::from_rgba_unmultiplied(dims, other.into_rgba8().as_raw()),
    };
    SceneTexture::new(ctx, pixels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2};

    #[test]
    fn sample_uses_texel_centers_and_letterbox() {
        let img = ColorImage::from_rgb([2, 1], &[0, 0, 0, 255, 255, 255]);
        let r = Rect::from_min_size(pos2(5., 8.), vec2(2., 1.));
        let at = |x| sample(Some(&img), r, pos2(x, 8.5), [10, 10, 10, 255]);
        assert_eq!(at(4.5), [10; 3]);
        assert_eq!(at(5.5), [0; 3]);
        assert_eq!(at(6.), [188; 3]);
        assert_eq!(at(6.5), [255; 3]);
    }

    #[test]
    fn correction_caches_only_matching_source_and_scene() {
        let mut scene = Scene::new();
        let ctx = Context::default();
        let r = Rect::from_min_size(pos2(0., 0.), vec2(2., 2.));
        let pixels = [255, 0, 0, 128].repeat(4);
        let source = ctx.load_texture(
            "src",
            ColorImage::from_rgba_unmultiplied([2, 2], &pixels),
            TextureOptions::NEAREST,
        );
        let corrected = |s: &mut Scene| s.corrected(&ctx, r, r, &source, &pixels).id();
        assert_eq!(corrected(&mut scene), source.id());
        scene.set_rgb(&ctx, &[0; 12], 2, 2);
        let id = corrected(&mut scene);
        assert_ne!(id, source.id());
        assert_eq!(corrected(&mut scene), id);
        scene.set_rgb(&ctx, &[255; 12], 2, 2);
        assert_ne!(corrected(&mut scene), id);
        let opaque = ctx.load_texture(
            "white",
            ColorImage::new([2, 2], Color32::WHITE),
            TextureOptions::NEAREST,
        );
        assert_eq!(
            scene.corrected(&ctx, r, r, &opaque, &[255; 16]).id(),
            opaque.id()
        );
    }

    #[test]
    fn letterbox_and_pillarbox_preserve_center() {
        let pixels = vec2(2560.0, 1440.0);
        let center = pos2(824.0, 539.0);
        for bounds in [vec2(1600.0, 1200.0), vec2(1920.0, 900.0)] {
            let image = fit(Rect::from_center_size(center, bounds), pixels);
            assert_eq!(image.center(), center);
            assert_eq!(image.size(), vec2(1600.0, 900.0));
        }
    }
}
