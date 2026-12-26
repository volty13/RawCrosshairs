use crate::icons::{icon, Icon};
use eframe::egui::*;

pub(super) const WELL: Color32 = Color32::from_rgb(39, 49, 67);
const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
fn pick(ui: &Ui, light: u32, dark: u32) -> Color32 {
    rgb(if ui.visuals().dark_mode { dark } else { light })
}
pub(super) fn surface(ui: &Ui) -> Color32 {
    pick(ui, 0xffffff, 0x1b222e)
}
pub(super) fn ink(ui: &Ui) -> Color32 {
    pick(ui, 0x172239, 0xf2f5fc)
}
pub(super) fn muted(ui: &Ui) -> Color32 {
    pick(ui, 0x576880, 0xabb9d1)
}
pub(super) fn line(ui: &Ui) -> Color32 {
    pick(ui, 0xdbe2ed, 0x354158)
}
pub(super) fn accent(ui: &Ui) -> Color32 {
    pick(ui, 0x2053cf, 0x93baff)
}
pub(super) fn tinted(ui: &Ui) -> Color32 {
    pick(ui, 0xeaf1ff, 0x203758)
}
pub(super) fn soft(ui: &Ui) -> Color32 {
    pick(ui, 0xf1f4f9, 0x293345)
}
pub(super) fn danger(ui: &Ui) -> Color32 {
    pick(ui, 0xb11f39, 0xff9aab)
}
pub(super) fn warning(ui: &Ui) -> Color32 {
    pick(ui, 0x955209, 0xffc478)
}
pub(super) fn positive(ui: &Ui) -> Color32 {
    pick(ui, 0x097a53, 0x68dfb0)
}

pub(super) fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Semibold".into()))
}
pub(super) fn title(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(bold(size))
}
pub(super) fn label(text: impl Into<String>) -> RichText {
    RichText::new(text).size(13.).weak()
}
pub(super) fn style(ctx: &Context) {
    let mut defs = FontDefinitions::default();
    let mut heading = defs.families[&FontFamily::Proportional].clone();
    if let Some(dir) = std::env::var_os("WINDIR").map(|v| std::path::PathBuf::from(v).join("Fonts"))
    {
        for (face, file) in [("Segoe", "segoeui.ttf"), ("Semibold", "seguisb.ttf")] {
            if let Ok(bytes) = std::fs::read(dir.join(file)) {
                defs.font_data
                    .insert(face.into(), FontData::from_owned(bytes).into());
                let list = if face == "Segoe" {
                    defs.families.get_mut(&FontFamily::Proportional).unwrap()
                } else {
                    &mut heading
                };
                list.insert(0, face.into());
            }
        }
    }
    defs.families
        .insert(FontFamily::Name("Semibold".into()), heading);
    crate::icons::register(&mut defs);
    ctx.set_fonts(defs);
    theme(ctx, false);
}
pub(super) fn theme(ctx: &Context, dark: bool) {
    ctx.set_theme(if dark { Theme::Dark } else { Theme::Light });
    let swatch = |a, b| rgb(if dark { b } else { a });
    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let surface = swatch(0xffffff, 0x1b222e);
    let border = swatch(0xdbe2ed, 0x354158);
    let text = swatch(0x172239, 0xf2f5fc);
    let accent = swatch(0x2053cf, 0x93baff);
    v.panel_fill = swatch(0xf2f5fa, 0x101622);
    v.window_fill = surface;
    v.extreme_bg_color = swatch(0xf4f7fb, 0x111a26);
    v.faint_bg_color = swatch(0xf5f8fc, 0x232e41);
    v.window_stroke = Stroke::new(1_f32, border);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(9);
    v.hyperlink_color = accent;
    v.selection.bg_fill = swatch(0xc8dcff, 0x335991);
    v.selection.stroke = Stroke::new(1.6_f32, accent);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1_f32, text);
    v.widgets.noninteractive.bg_fill = swatch(0xe4ebf3, 0x374155);
    v.widgets.noninteractive.weak_bg_fill = surface;
    for (state, fill, edge, fg) in [
        (&mut v.widgets.inactive, surface, border, text),
        (
            &mut v.widgets.hovered,
            swatch(0xeef4ff, 0x293e61),
            swatch(0x92b5ff, 0x5274b2),
            accent,
        ),
        (
            &mut v.widgets.active,
            swatch(0xdce9ff, 0x38527b),
            accent,
            accent,
        ),
        (
            &mut v.widgets.open,
            swatch(0xe5efff, 0x293e61),
            accent,
            accent,
        ),
    ] {
        state.weak_bg_fill = fill;
        state.bg_fill = fill;
        state.bg_stroke = Stroke::new(1_f32, edge);
        state.fg_stroke = Stroke::new(1.35_f32, fg);
        state.corner_radius = CornerRadius::same(6);
        state.expansion = 0.;
    }
    v.widgets.inactive.bg_fill = swatch(0xdce5f3, 0x3c4b65);
    v.slider_trailing_fill = true;
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(8., 8.);
        s.spacing.button_padding = vec2(10., 5.);
        s.spacing.interact_size.y = 29.;
        s.spacing.slider_width = 170.;
        s.spacing.slider_rail_height = 5.;
        s.spacing.scroll.floating_width = 5.;
        s.spacing.scroll.floating_allocated_width = 7.;
        s.spacing.scroll.dormant_handle_opacity = 0.5;
        s.spacing.scroll.dormant_background_opacity = 0.;
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
        s.text_styles.insert(TextStyle::Heading, bold(19.));
        s.visuals.interact_cursor = Some(CursorIcon::PointingHand);
    });
}

pub(super) fn primary(ui: &mut Ui, text: impl Into<String>, width: f32) -> Response {
    button(ui, text.into().as_str(), None, width, true)
}
pub(super) fn button(
    ui: &mut Ui,
    caption: &str,
    kind: Option<Icon>,
    width: f32,
    solid: bool,
) -> Response {
    let height = 34.;
    let (r, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let hover = response.hovered() || response.has_focus();
    let pressed = response.is_pointer_button_down_on();
    let (fill, fg, edge) = if solid {
        (
            rgb(if pressed {
                0x1840b1
            } else if hover {
                0x184dda
            } else {
                0x245fe5
            }),
            Color32::WHITE,
            Stroke::NONE,
        )
    } else {
        (
            if hover { tinted(ui) } else { surface(ui) },
            if hover { accent(ui) } else { ink(ui) },
            Stroke::new(1_f32, if hover { accent(ui) } else { line(ui) }),
        )
    };
    let p = ui.painter();
    p.rect(r, 7, fill, edge, StrokeKind::Inside);
    let gap = if kind.is_some() && !caption.is_empty() {
        22.
    } else {
        0.
    };
    let mut size = if solid { 14. } else { 13.5 };
    let mut galley = p.layout_no_wrap(caption.to_owned(), bold(size), fg);
    while galley.size().x + gap > width - 9. && size > 11. {
        size -= 0.5;
        galley = p.layout_no_wrap(caption.to_owned(), bold(size), fg);
    }
    if let Some(k) = kind {
        let at = if caption.is_empty() {
            r.center()
        } else {
            r.center() - vec2((galley.size().x + gap) * 0.5 - 8., 0.)
        };
        icon(p, at, 17., k, fg);
    }
    if !caption.is_empty() {
        p.galley(
            r.center() - galley.size() * 0.5 + vec2(gap * 0.5, -0.5),
            galley,
            fg,
        );
    }
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), caption));
    response.on_hover_cursor(CursorIcon::PointingHand)
}
pub(super) fn small_icon(ui: &mut Ui, kind: Icon, hint: &str, active: bool) -> Response {
    let (r, res) = ui.allocate_exact_size(Vec2::splat(27.), Sense::click());
    if res.hovered() || active {
        ui.painter().rect_filled(r, 6, tinted(ui));
    }
    icon(
        ui.painter(),
        r.center(),
        18.,
        kind,
        if active || res.hovered() {
            accent(ui)
        } else {
            muted(ui)
        },
    );
    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), hint));
    res.on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(hint)
}
pub(super) fn tabs(ui: &mut Ui, labels: &[&str], v: &mut usize) {
    let area = ui.available_width();
    segments(ui, labels, v, area, 31.);
}
pub(super) fn segments(ui: &mut Ui, labels: &[&str], v: &mut usize, width: f32, height: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    ui.painter().rect_filled(r, 7, soft(ui));
    let step = (r.width() - 4.) / labels.len() as f32;
    for (i, &text) in labels.iter().enumerate() {
        let tile = Rect::from_min_size(
            r.min + vec2(2. + i as f32 * step, 2.),
            vec2(step, height - 4.),
        );
        let resp = ui
            .interact(tile, ui.next_auto_id().with((text, i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        resp.widget_info(|| {
            WidgetInfo::selected(WidgetType::SelectableLabel, ui.is_enabled(), *v == i, text)
        });
        if resp.clicked() {
            *v = i;
        }
        let active = *v == i;
        if active {
            ui.painter().rect(
                tile,
                5,
                surface(ui),
                Stroke::new(1_f32, line(ui)),
                StrokeKind::Inside,
            );
        } else if resp.hovered() {
            ui.painter().rect_filled(tile, 5, tinted(ui));
        }
        let color = if active || resp.hovered() {
            accent(ui)
        } else {
            muted(ui)
        };
        ui.painter().text(
            tile.center() - vec2(0., 0.5),
            Align2::CENTER_CENTER,
            text,
            bold(13.),
            color,
        );
    }
}
pub(super) fn rule(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.), Sense::hover());
    ui.painter()
        .hline(r.x_range(), r.center().y, Stroke::new(1_f32, line(ui)));
}
