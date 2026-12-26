//! Use Phosphor in an isolated font family so UI fonts never intercept its glyphs.
use eframe::egui::{self, Align2, Color32, FontFamily, FontId, Painter, Pos2};
use egui_phosphor::{regular as glyph, Variant};
use std::sync::LazyLock;

const NAME: &str = "Phosphor";
static FAMILY: LazyLock<FontFamily> = LazyLock::new(|| FontFamily::Name(NAME.into()));

pub fn register(defs: &mut egui::FontDefinitions) {
    defs.font_data
        .insert(NAME.into(), Variant::Regular.font_data().into());
    defs.families.insert(FAMILY.clone(), vec![NAME.into()]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Import,
    Export,
    Expand,
    Settings,
    Layers,
    Grid,
    Undo,
    Reset,
    Check,
    Close,
    Search,
    ChevronDown,
    ChevronUp,
    ChevronRight,
    Sun,
    Moon,
    EyeSlash,
    Star,
    Sliders,
    Plus,
    Minus,
}

pub fn icon(painter: &Painter, center: Pos2, size: f32, kind: Icon, color: Color32) {
    use Icon::*;
    let symbol = match kind {
        Import => glyph::DOWNLOAD,
        Export => glyph::UPLOAD,
        Expand => glyph::ARROWS_OUT,
        Settings => glyph::GEAR,
        Layers => glyph::STACK,
        Grid => glyph::SQUARES_FOUR,
        Undo => glyph::ARROW_U_UP_LEFT,
        Reset => glyph::ARROW_COUNTER_CLOCKWISE,
        Check => glyph::CHECK,
        Close => glyph::X,
        Search => glyph::MAGNIFYING_GLASS,
        ChevronDown => glyph::CARET_DOWN,
        ChevronUp => glyph::CARET_UP,
        ChevronRight => glyph::CARET_RIGHT,
        Sun => glyph::SUN,
        Moon => glyph::MOON,
        EyeSlash => glyph::EYE_SLASH,
        Star => glyph::STAR,
        Sliders => glyph::SLIDERS_HORIZONTAL,
        Plus => glyph::PLUS,
        Minus => glyph::MINUS,
    };
    painter.text(
        center,
        Align2::CENTER_CENTER,
        symbol,
        FontId::new(size, FAMILY.clone()),
        color,
    );
}
