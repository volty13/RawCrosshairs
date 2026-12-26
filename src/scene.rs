//! Preview backgrounds. Keep only the selected scene resident on the GPU.

use eframe::egui::{self, Color32, ColorImage, Context, Rect, TextureHandle, TextureOptions};
use std::path::{Path, PathBuf};
use std::sync::Arc;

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

pub struct Scene {
    current: Background,
    texture: Option<SceneTexture>,
    // Keep just the last rendered patch. None inside the tuple means the
    // original had no partial alpha and needs no additional GPU allocation.
    correction: Option<(CorrectionKey, Option<TextureHandle>)>,
    custom: Option<PathBuf>,
    lens: bool,
}

impl Scene {
    pub fn new() -> Self {
        Self {
            current: Background::Shot(0),
            texture: None,
            correction: None,
            custom: None,
            lens: true,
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
        ui.horizontal(|ui| {
            let label = ui.label(egui::RichText::new("Scene").size(13.0));
            let menu = egui::ComboBox::from_id_salt("reticle_scene")
                .width(ui.available_width())
                .height(310.0)
                .truncate()
                .selected_text(self.current.title())
                .show_ui(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.spacing_mut().button_padding.y = 3.0;
                    ui.spacing_mut().interact_size.y = 24.0;
                    for (i, &(title, _)) in SHOTS.iter().enumerate() {
                        ui.selectable_value(&mut next, Background::Shot(i), title);
                    }
                    ui.separator();
                    if let Some(path) = &self.custom {
                        ui.selectable_value(&mut next, Background::Custom, "Custom image")
                            .on_hover_text(path.display().to_string());
                    }
                    browse = ui.selectable_label(false, "Open image…").clicked();
                    ui.separator();
                    for color in [Background::Dark, Background::Light] {
                        ui.selectable_value(&mut next, color, color.title());
                    }
                });
            let response = menu.response.labelled_by(label.id);
            if self.current == Background::Custom {
                if let Some(path) = &self.custom {
                    response.on_hover_text(path.display().to_string());
                }
            }
        });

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
