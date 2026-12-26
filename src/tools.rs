use super::*;
use crate::icons::{icon, Icon};

const FILTERS: [&str; 4] = ["Auto", "Crisp", "Smooth", "Pixel"];

impl Studio {
    pub(super) fn rgb_code(&self) -> String {
        let [r, g, b] = self.rgb;
        format!("{r:02X}{g:02X}{b:02X}")
    }
    fn source_picker(&mut self, ui: &mut Ui, short: bool) {
        self.complete_thumbs(ui.ctx());
        ui.horizontal(|ui| {
            ui.label(title("Crosshair", if short { 17. } else { 19. }));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if small_icon(
                    ui,
                    Icon::Reset,
                    "Reset to the queued or installed crosshair",
                    false,
                )
                .clicked()
                {
                    self.reset_weapon(self.loadout.current);
                }
                if let Some(edit) = self.loadout.stock_edit(self.loadout.active(), 32) {
                    if ui
                        .add(Button::new(title("Stock", 13.)).min_size(vec2(51., 25.)))
                        .on_hover_text("Preview this weapon's TF2 crosshair at scale 32")
                        .clicked()
                    {
                        self.choose_source(edit.id);
                        self.base = edit.settings.base;
                        self.scale = 32;
                        self.native = false;
                        self.collection = 4;
                    }
                }
            });
        });
        let name = self.src().title.clone();
        let id = self.id;
        let size = if short { 48. } else { 59. };
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), size), Sense::hover());
        if self.gallery && !ui.clip_rect().contains(r.center()) {
            ui.scroll_to_rect(r, Some(Align::Min));
        }
        self.browse_anchor = r;
        let well = Rect::from_min_size(r.min, Vec2::splat(size));
        let p = ui.painter();
        p.rect_filled(well, 9, WELL);
        if self.src().kind == defaults::Kind::Hidden {
            p.text(
                well.center(),
                Align2::CENTER_CENTER,
                "Off",
                bold(14.),
                Color32::WHITE,
            );
        } else {
            p.image(
                self.thumbs[id].id(),
                well.shrink(5.),
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        let star = Rect::from_center_size(r.right_center() - vec2(12., 0.), vec2(26., 34.));
        let browse = Rect::from_center_size(r.right_center() - vec2(69., 0.), vec2(76., 31.));
        let row = ui
            .interact(
                Rect::from_min_max(r.min, pos2(browse.left() - 5., r.max.y)),
                Id::new("source_name"),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        let hit = ui
            .interact(browse, Id::new("browse_now"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let fav = ui
            .interact(star, Id::new("fav_current"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let x = well.right() + 10.;
        let label = name.trim_start_matches("TF2 · ").replace('_', " ");
        let mut job = text::LayoutJob::simple_singleline(
            label,
            bold(14.),
            if row.hovered() { accent(ui) } else { ink(ui) },
        );
        job.wrap.max_width = browse.left() - x - 5.;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let full = p.layout_job(job);
        p.galley(pos2(x, r.center().y - 20.), full, ink(ui));
        let source = if self.loadout.stock.ids.contains(&id) {
            "TF2 stock"
        } else if self.loadout.ids(2).contains(&id) {
            "Installed"
        } else if self.loadout.defaults.contains(&id) {
            "Library"
        } else {
            "Imported"
        };
        p.text(
            pos2(x, r.center().y + 10.),
            Align2::LEFT_CENTER,
            format!("{source}  ·  {}×{}", self.src().width, self.src().height),
            FontId::proportional(11.8),
            muted(ui),
        );
        p.rect_filled(browse, 6, if hit.hovered() { soft(ui) } else { tinted(ui) });
        icon(
            p,
            browse.right_center() - vec2(13., 0.),
            14.,
            if self.gallery {
                Icon::ChevronUp
            } else {
                Icon::ChevronDown
            },
            accent(ui),
        );
        p.text(
            browse.center() - vec2(8., 0.5),
            Align2::CENTER_CENTER,
            "Browse",
            bold(13.),
            accent(ui),
        );
        let selected = self.prefs.favorites.contains(&name);
        if selected {
            p.circle_filled(
                star.center(),
                12.,
                if ui.visuals().dark_mode {
                    Color32::from_rgb(85, 62, 20)
                } else {
                    Color32::from_rgb(255, 244, 198)
                },
            );
        }
        icon(
            p,
            star.center(),
            18.,
            Icon::Star,
            if selected || fav.hovered() {
                Color32::from_rgb(211, 138, 4)
            } else {
                muted(ui)
            },
        );
        if fav
            .on_hover_text(if selected {
                "Remove favorite"
            } else {
                "Add to favorites"
            })
            .clicked()
        {
            self.toggle_star(id);
        }
        if hit
            .on_hover_text("Search all crosshairs   ·   Ctrl+F")
            .clicked()
            || row.on_hover_text(&name).clicked()
        {
            self.browse();
        }
        if !short {
            let mut ids = Vec::new();
            for index in self
                .collection_ids(5)
                .into_iter()
                .chain(self.collection_ids(6))
                .chain(self.loadout.stock.ids.iter().copied())
                .chain(self.loadout.defaults.iter().copied())
            {
                if !ids.contains(&index) {
                    ids.push(index);
                }
                if ids.len() == 7 {
                    break;
                }
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.;
                let side = ((ui.available_width() - 36.) / 7.).min(45.);
                for i in ids {
                    let (r, resp) = ui.allocate_exact_size(vec2(side, side), Sense::click());
                    let p = ui.painter();
                    let active = self.id == i;
                    if active {
                        p.rect_stroke(r, 7, Stroke::new(1.7_f32, accent(ui)), StrokeKind::Inside);
                    }
                    let well = if active { r.shrink(3.) } else { r.shrink(1.) };
                    p.rect_filled(
                        well,
                        6,
                        if resp.hovered() {
                            Color32::from_rgb(65, 83, 115)
                        } else {
                            WELL
                        },
                    );
                    if self.loadout.scan.library[i].kind == defaults::Kind::Hidden {
                        p.text(
                            r.center(),
                            Align2::CENTER_CENTER,
                            "Off",
                            bold(12.),
                            Color32::WHITE,
                        );
                    } else {
                        p.image(
                            self.thumbs[i].id(),
                            well.shrink(4.),
                            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                            Color32::WHITE,
                        );
                    }
                    let name = &self.loadout.scan.library[i].title;
                    if self.prefs.favorites.contains(name) {
                        p.circle_filled(well.right_top() + vec2(-5., 5.), 2., Color32::GOLD);
                    }
                    if resp
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(name)
                        .clicked()
                        && i != self.id
                    {
                        self.choose_source(i);
                    }
                }
            });
        }
        if self.src().opaque {
            ui.colored_label(warning(ui), "This image has an opaque background.");
        }
    }
    fn special_source(&mut self, ui: &mut Ui) {
        match self.src().kind {
            defaults::Kind::Static => return,
            defaults::Kind::Hidden => {
                ui.label("Hide crosshair");
                ui.label(label(
                    "This blank sprite hides the crosshair for the selected weapons.",
                ));
            }
            defaults::Kind::Reactive(_) => {
                let frames = self.src().kind.frames();
                ui.label("Movement-reactive crosshair");
                ui.label(label(format!(
                    "TF2 controls all {frames} frames in game. Preview one frame here."
                )));
                let mut frame = self.motion.frame + 1;
                ui.spacing_mut().slider_width = ui.available_width() - 105.;
                if ui
                    .add(Slider::new(&mut frame, 1..=frames).text("Frame"))
                    .changed()
                {
                    self.motion.frame = frame - 1;
                    self.dirty = true;
                }
                self.refresh(ui.ctx());
                if ui
                    .button("Edit this frame as a still")
                    .on_hover_text("Create a static copy for scaling and color overrides")
                    .clicked()
                {
                    let mut still = self.src().clone();
                    still.kind = defaults::Kind::Static;
                    still.title = format!("{} frame {frame}", still.title);
                    still.pixels = self.original.crop.clone();
                    still.preferred =
                        Filter::for_source(&[], &still.pixels, still.width, still.height);
                    let id = self.loadout.scan.library.len();
                    self.loadout.scan.library.push(still);
                    self.complete_thumbs(ui.ctx());
                    self.choose_source(id);
                }
                ui.label(label(
                    "Apply or export keeps the original VTF and its movement effects.",
                ));
            }
        }
        self.refresh(ui.ctx());
    }

    fn appearance(&mut self, ui: &mut Ui, short: bool) {
        ui.horizontal(|ui| {
            ui.label(title("Scale", 14.));
            if !short {
                ui.label(label(format!("{} px canvas", self.settings().region())))
                    .on_hover_text("Script region including transparent margins");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_sized(
                    [51., 28.],
                    DragValue::new(&mut self.scale).range(8..=96).speed(0.25),
                );
                if !short {
                    for v in [46, 38, 32] {
                        if ui
                            .add(
                                Button::new(title(v.to_string(), 12.).color(if self.scale == v {
                                    accent(ui)
                                } else {
                                    muted(ui)
                                }))
                                .min_size(vec2(26., 24.))
                                .frame(false),
                            )
                            .on_hover_text(format!("Set scale to {v}"))
                            .clicked()
                        {
                            self.scale = v;
                        }
                    }
                }
            });
        });
        ui.spacing_mut().slider_width = ui.available_width();
        ui.spacing_mut().interact_size.y = 22.;
        ui.scope(|ui| {
            ui.visuals_mut().selection.bg_fill = Color32::from_rgb(43, 102, 229);
            {
                let w = &mut ui.visuals_mut().widgets.inactive;
                w.corner_radius = CornerRadius::same(3);
                w.bg_stroke = Stroke::new(2_f32, Color32::from_rgb(43, 102, 229));
            }
            ui.add(
                Slider::new(&mut self.scale, 8..=96)
                    .show_value(false)
                    .trailing_fill(true),
            );
        });
        ui.spacing_mut().interact_size.y = 28.;
        ui.horizontal(|ui|{
            ui.label(title("Scaling",14.));
            ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                let mut selected=usize::from(self.native);
                let enabled=self.src().width.max(self.src().height)<=2048;
                ui.add_enabled_ui(enabled,|ui|{
                    segments(ui,&["Baked","TF2 native"],&mut selected,184.,30.);
                }).response.on_hover_text("Baked resizes the artwork in RawCrosshairs. TF2 native disables baking and lets the game scale the original pixels. Keep TF2 scale at 32.")
                  .on_disabled_hover_text("Native scaling supports sources up to 2048 px per side.");
                if self.native!=(selected==1){self.native=selected==1;self.dirty=true;}
            });
        });
        self.refresh(ui.ctx());
        if self.native {
            ui.label(label(format!(
                "Baking off   ·   {} sampling in TF2",
                if self.src().point {
                    "Nearest"
                } else {
                    "Linear"
                }
            )));
        } else {
            if !short {
                ui.horizontal(|ui| {
                    ui.label(title("Filter", 14.));
                    let text = if self.auto {
                        format!("Auto uses {}", FILTERS[self.filter + 1])
                    } else {
                        "Manual".into()
                    };
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(label(text));
                    });
                });
            }
            let mut choice = if self.auto { 0 } else { self.filter + 1 };
            tabs(ui, &FILTERS, &mut choice);
            if choice == 0 && !self.auto {
                self.auto = true;
                self.dirty = true;
            }
            if choice != 0 {
                self.filter = choice - 1;
                self.auto = false;
            }
        }
        rule(ui);
        ui.horizontal(|ui| {
            ui.label(title("Color", 14.));
            let mut new_mode = usize::from(self.mode != 0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                segments(ui, &["Original", "Override"], &mut new_mode, 184., 30.);
            });
            if new_mode == 0 {
                self.mode = 0;
            } else if self.mode == 0 {
                self.mode = 1;
            }
        });
        ui.horizontal(|ui| {
            let side = if short { 24. } else { 28. };
            ui.spacing_mut().item_spacing.x = (ui.available_width() - side * 8.) / 7.;
            for c in [
                [255, 255, 255],
                [0, 255, 0],
                [0, 226, 255],
                [255, 76, 151],
                [255, 221, 24],
                [255, 82, 56],
                [139, 138, 255],
            ] {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
                let color = Color32::from_rgb(c[0], c[1], c[2]);
                let rad = side / 2. - 3.;
                ui.painter().circle(
                    r.center(),
                    rad,
                    color,
                    Stroke::new(
                        1_f32,
                        if c == [255; 3] {
                            Color32::from_rgb(155, 170, 191)
                        } else {
                            Color32::from_black_alpha(30)
                        },
                    ),
                );
                if self.mode != 0 && self.rgb == c || resp.hovered() {
                    ui.painter().circle_stroke(
                        r.center(),
                        rad + 2.5,
                        Stroke::new(1.8_f32, accent(ui)),
                    );
                }
                if resp
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]))
                    .clicked()
                {
                    self.rgb = c;
                    self.hex = self.rgb_code();
                    self.mode = self.mode.max(1);
                }
            }
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
            ui.painter().circle(
                r.center(),
                side / 2. - 1.,
                soft(ui),
                Stroke::new(1_f32, line(ui)),
            );
            icon(ui.painter(), r.center(), 17., Icon::Plus, muted(ui));
            if resp
                .on_hover_text("Custom color")
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                self.mode = self.mode.max(1);
                self.hex = self.rgb_code();
                self.advanced = true;
            }
        });
        if self.mode != 0 {
            ui.horizontal(|ui| {
                let before = self.rgb;
                ui.color_edit_button_srgb(&mut self.rgb);
                ui.label(label("#"));
                let edit = ui.add_sized(
                    [72., 26.],
                    TextEdit::singleline(&mut self.hex).char_limit(7),
                );
                if edit.changed() {
                    let v = self.hex.trim_start_matches('#');
                    if v.len() == 6 {
                        if let Ok(code) = u32::from_str_radix(v, 16) {
                            self.rgb = [(code >> 16) as u8, (code >> 8) as u8, code as u8];
                        }
                    }
                }
                ui.spacing_mut().item_spacing.x = 4.;
                for i in 0..3 {
                    ui.add_sized([37., 25.], DragValue::new(&mut self.rgb[i]).range(0..=255))
                        .on_hover_text(["Red", "Green", "Blue"][i]);
                }
                if edit.lost_focus() || before != self.rgb && !edit.has_focus() {
                    self.hex = self.rgb_code();
                }
            });
        }
        if !self.native || self.mode != 0 {
            let (r, response) = ui.allocate_exact_size(vec2(106., 25.), Sense::click());
            let fg = if response.hovered() {
                accent(ui)
            } else {
                muted(ui)
            };
            icon(
                ui.painter(),
                r.left_center() + vec2(7., 0.),
                14.,
                if self.advanced {
                    Icon::Minus
                } else {
                    Icon::Plus
                },
                fg,
            );
            ui.painter().text(
                r.left_center() + vec2(21., -0.5),
                Align2::LEFT_CENTER,
                "Fine tuning",
                bold(13.),
                fg,
            );
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                self.advanced = !self.advanced;
            }
            if self.advanced {
                if self.mode != 0 {
                    let mut fill = self.mode == 2;
                    if ui
                        .checkbox(&mut fill, "Fill dark outlines too")
                        .on_hover_text("Replace edge shading and black outlines with a solid color")
                        .changed()
                    {
                        self.mode = if fill { 2 } else { 1 };
                    }
                }
                if !self.native {
                    ui.horizontal(|ui| {
                        ui.label("Canvas at scale 32");
                        ui.add(DragValue::new(&mut self.base).range(2..=768).suffix(" px"));
                    });
                }
            }
        }
        self.refresh(ui.ctx());
        if self.result.visible.0 == 0 {
            ui.colored_label(
                danger(ui),
                "Empty preview. Increase scale or change filter.",
            );
        } else if (self.scale * self.settings().base + 16) / 32 > 768 {
            ui.colored_label(warning(ui), "Output is capped at 768 pixels.");
        }
    }
    fn assignments(&mut self, ui: &mut Ui, short: bool) {
        let w = WEAPONS[self.loadout.current];
        let class = CLASSES[w.class];
        ui.spacing_mut().item_spacing.y = if short { 4. } else { 7. };
        ui.spacing_mut().interact_size.y = if short { 23. } else { 26. };
        rule(ui);
        ui.horizontal(|ui| {
            ui.label(title("Apply to", 16.));
            if let Some((text, at)) = &self.saved_mark {
                let elapsed = at.elapsed();
                if elapsed.as_millis() < 2400 {
                    ui.label(title(text, 12.).color(positive(ui)));
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(2400) - elapsed);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(
                        !self.history.is_empty(),
                        Button::new(title("Undo", 13.).color(accent(ui))).frame(false),
                    )
                    .on_hover_text("Undo the last assignment or effect batch   ·   Ctrl+Z")
                    .clicked()
                {
                    self.undo();
                }
            });
        });
        let mut available = [false; 4];
        ui.horizontal(|ui|{
            ui.visuals_mut().widgets.inactive.corner_radius = CornerRadius::same(3);
            ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1_f32, muted(ui));
            ui.checkbox(&mut self.only_class,format!("Only {class}")).on_hover_text("Limit selected slots to this class. With no slots selected, Apply changes only the current weapon.");
            for (j,present) in available.iter_mut().enumerate(){
                *present=WEAPONS.iter().any(|o|(!self.only_class||o.class==w.class)&&o.slot==["Primary","Secondary","Melee","Utility"][j]);
            }
            ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                ui.spacing_mut().item_spacing.x=14.;
                if ui.add(Button::new(title("Clear",13.).color(muted(ui))).frame(false)).clicked(){self.slots=[false;4];}
                if ui.add(Button::new(title("All slots",13.).color(accent(ui))).frame(false)).clicked(){self.slots=available;}
            });
        });
        for row in 0..2 {
            ui.columns(2, |cols| {
                for (j, u) in cols.iter_mut().enumerate() {
                    let i = 2 * row + j;
                    let name = ["Primaries", "Secondaries", "Melee", "Misc"][i];
                    let (r, resp) = u.allocate_exact_size(
                        vec2(u.available_width(), if short { 26. } else { 29. }),
                        Sense::click(),
                    );
                    let enabled = available[i] || self.slots[i];
                    let hover = resp.hovered() && enabled;
                    if enabled && resp.clicked() {
                        self.slots[i] = !self.slots[i];
                    }
                    let on = self.slots[i];
                    let color = if on { accent(u) } else { ink(u) };
                    u.painter().rect(
                        r,
                        6,
                        if on || hover { tinted(u) } else { surface(u) },
                        Stroke::new(1_f32, if on || hover { accent(u) } else { line(u) }),
                        StrokeKind::Inside,
                    );
                    let check =
                        Rect::from_center_size(r.left_center() + vec2(16., 0.), Vec2::splat(14.));
                    let blue = Color32::from_rgb(36, 95, 229);
                    u.painter().rect(
                        check,
                        3,
                        if on { blue } else { surface(u) },
                        Stroke::new(1_f32, if on { blue } else { muted(u) }),
                        StrokeKind::Inside,
                    );
                    if on {
                        icon(
                            u.painter(),
                            check.center(),
                            13.,
                            Icon::Check,
                            Color32::WHITE,
                        );
                    }
                    u.painter().text(
                        r.left_center() + vec2(30., -0.5),
                        Align2::LEFT_CENTER,
                        name,
                        bold(13.),
                        if enabled { color } else { muted(u) },
                    );
                    let mut group = [false; 4];
                    group[i] = true;
                    let count = self.loadout.targets(self.only_class, group).len();
                    u.painter().text(
                        r.right_center() - vec2(10., 0.5),
                        Align2::RIGHT_CENTER,
                        count.to_string(),
                        FontId::proportional(12.),
                        if on { color } else { muted(u) },
                    );
                    if enabled {
                        resp.on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(if i == 3 {
                                "Building and sapper placement"
                            } else {
                                "Combine slots, then click Apply"
                            });
                    } else {
                        resp.on_hover_text(format!("{class} has no weapons in this slot."));
                    }
                }
            });
        }
        let targets = self.loadout.targets(self.only_class, self.slots);
        let n = targets.len();
        let checked = self.slots.iter().filter(|&&on| on).count();
        let target = if checked == 0 {
            format!("Apply to {}", w.name)
        } else if n == 0 {
            format!("No matching {class} weapons")
        } else if checked == 1 {
            let slot = ["primaries", "secondaries", "melee", "misc"]
                [self.slots.iter().position(|&s| s).unwrap()];
            format!(
                "Apply to {} {slot}   ·   {n}",
                if self.only_class { class } else { "all" }
            )
        } else if self.only_class {
            format!("Apply to {n} {class} weapons")
        } else if self.slots.iter().all(|&s| s) {
            format!("Apply to all weapons   ·   {n}")
        } else {
            format!("Apply to {n} weapons")
        };
        let can_apply =
            n != 0 && (self.result.visible.0 > 0 || self.src().kind == defaults::Kind::Hidden);

        let response = ui
            .add_enabled_ui(can_apply, |ui| primary(ui, target, ui.available_width()))
            .inner;
        if response.clicked() {
            self.assign();
        }
        response.on_hover_ui(|ui| {
            ui.label("Queue this preview for review before installation.");
            if checked == 0 && !w.shared_names().is_empty() {
                ui.label(format!("Also affects {}", w.shared_names()));
            }
            if self.only_class || checked == 0 {
                let shared = WEAPONS
                    .iter()
                    .filter(|o| o.class != w.class && targets.contains(o.script))
                    .map(|o| o.name)
                    .collect::<Vec<_>>()
                    .join(", ");
                if !shared.is_empty() {
                    ui.label(format!("TF2 shares scripts with {shared}."));
                }
            }
        });

        if self.full {
            self.review_button(ui, ui.available_width());
        }
    }
    pub(super) fn draw_panel(&mut self, ui: &mut Ui) {
        let short = ui.available_height() < 673.;
        let space = if short { 5. } else { 9. };
        ui.spacing_mut().item_spacing.y = space;
        if self.full {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.;
                ui.spacing_mut().button_padding.x = 7.;
                ui.label(title("RawCrosshairs", 16.));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Exit   Esc").clicked() {
                        self.set_full(ui.ctx(), false);
                    }
                    if ui.button("Hide   H").clicked() {
                        self.panel = false;
                    }
                    self.preferences_buttons(ui);
                });
            });
        }
        let reserve = if short { 170. } else { 205. } + if self.full { 40. } else { 0. };
        let height = (ui.available_height() - reserve).max(86.);
        ScrollArea::vertical()
            .id_salt(("editor", self.full))
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = space;
                if self.full {
                    self.loadout_picker(ui);
                    ui.horizontal(|ui| {
                        self.file_buttons(ui, true);
                        if button(
                            ui,
                            "Effects",
                            Some(Icon::Sliders),
                            ui.available_width(),
                            false,
                        )
                        .clicked()
                        {
                            self.open_extra();
                        }
                    });
                    rule(ui);
                }
                self.source_picker(ui, short);
                rule(ui);
                if self.src().kind == defaults::Kind::Static {
                    self.appearance(ui, short);
                } else {
                    self.special_source(ui);
                }
            });
        self.assignments(ui, short);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::click;

    #[test]
    fn stock_preview_and_unassigned_queue_respect_existing_edits() {
        let ctx = Context::default();
        style(&ctx);
        let mut editor = Studio::at(&ctx, None);
        let stock = editor
            .loadout
            .scan
            .library
            .iter()
            .position(|src| src.title == "crosshair7")
            .unwrap();
        editor.loadout.stock.ids.push(stock);
        for w in &WEAPONS[..4] {
            editor.loadout.stock.weapons.insert(w.script, stock);
        }

        click(&ctx, &mut editor, "TF2 native");
        assert!(editor.native && editor.settings().native);
        assert_eq!(
            editor.settings().filter,
            if editor.src().point {
                Filter::Sharp
            } else {
                Filter::Smooth
            }
        );
        click(&ctx, &mut editor, "Override");
        assert!(editor.native);
        assert_eq!(editor.mode, 1);
        click(&ctx, &mut editor, "Stock");
        assert_eq!(editor.id, stock);
        assert_eq!(editor.scale, 32);
        assert!(!editor.native);
        assert_eq!(editor.mode, 0);
        assert!(editor.loadout.pending.is_empty());

        // Only the first script has no existing assignment, override or pending edit.
        editor
            .loadout
            .scan
            .assignments
            .insert(WEAPONS[1].script.into(), editor.loadout.sample);
        editor
            .loadout
            .scan
            .scripts
            .insert(WEAPONS[2].script.into(), String::new());
        let preview = editor.edit();
        editor.loadout.stage(WEAPONS[3].script, preview);
        let before = editor.loadout.pending.clone();
        editor.stock_scale = 42;
        click(&ctx, &mut editor, egui_phosphor::regular::GEAR);
        assert!(editor.details);
        click(&ctx, &mut editor, "Queue for unassigned weapons");
        assert!(editor.review && !editor.details);
        assert_eq!(editor.loadout.pending.len(), 2);
        assert_eq!(
            editor.loadout.pending[editor.loadout.active()]
                .settings
                .scale,
            42
        );
        assert_eq!(editor.loadout.pending[WEAPONS[3].script], preview);
        editor.undo();
        assert_eq!(editor.loadout.pending, before);
    }
}
