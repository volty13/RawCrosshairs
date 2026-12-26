//! Preview backgrounds. Keep only the selected scene resident on the GPU.

use eframe::egui::{self, Color32, ColorImage, Context, Rect, TextureHandle, TextureOptions};
use std::path::{Path, PathBuf};

const SHOTS: &[(&str, &[u8])] = &[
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
    fn title(self) -> &'static str {
        match self {
            Self::Shot(i) => SHOTS[i].0,
            Self::Custom => "Custom image",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
}

pub struct Scene {
    current: Background,
    texture: Option<TextureHandle>,
    custom: Option<PathBuf>,
    lens: bool,
}

impl Scene {
    pub fn new() -> Self {
        Self {
            current: Background::Shot(0),
            texture: None,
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
        let matte = match self.current {
            Background::Dark => Color32::from_rgb(39, 45, 54),
            Background::Light => Color32::from_rgb(226, 230, 233),
            _ => Color32::from_gray(10),
        };
        p.rect_filled(r, 0.0, matte);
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
        let dst = fit(r, texture.size_vec2());
        p.image(
            texture.id(),
            dst,
            Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        if self.lens && self.current == Background::Shot(SCOPED) {
            scope_rim(&p.with_clip_rect(dst), dst);
        }
        dst
    }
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

fn upload(ctx: &Context, mut image: image::DynamicImage) -> TextureHandle {
    let limit = ctx.input(|i| i.max_texture_side) as u32;
    if image.width().max(image.height()) > limit {
        image = image.resize(limit, limit, image::imageops::FilterType::Triangle);
    }
    let dims = [image.width() as usize, image.height() as usize];
    let pixels = match image {
        image::DynamicImage::ImageRgb8(rgb) => ColorImage::from_rgb(dims, rgb.as_raw()),
        other => ColorImage::from_rgba_unmultiplied(dims, other.into_rgba8().as_raw()),
    };
    ctx.load_texture("reticle_scene", pixels, TextureOptions::LINEAR)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2};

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
