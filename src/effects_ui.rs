//! Pick a weapon group and its explosion preset without touching the crosshair.
use super::*;
use crate::icons::{icon, Icon};

struct WeaponEffect {
    key: &'static str,
    current: Option<String>,
    queued: bool,
}

fn common_preset(rows: &[WeaponEffect], target: Option<&str>) -> Option<&'static str> {
    let mut ids = rows
        .iter()
        .filter(|row| target.is_none_or(|key| row.key == key))
        .filter_map(|row| row.current.as_deref());
    let first = ids.next()?;
    if ids.any(|id| !id.eq_ignore_ascii_case(first)) {
        return None;
    }
    effects::OPTIONS
        .iter()
        .find(|(_, id)| id.eq_ignore_ascii_case(first))
        .map(|(_, id)| *id)
}

/// A full-width radio row. Detail text can include a custom particle ID of arbitrary length.
fn choice(
    ui: &mut Ui,
    title: &str,
    detail: Option<(&str, Color32)>,
    selected: bool,
    height: f32,
) -> Response {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::RadioButton, ui.is_enabled(), selected, title)
    });
    let p = ui.painter();
    let focus = response.has_focus();
    let hover = response.hovered();
    let fg = if selected { accent(ui) } else { ink(ui) };
    if selected || hover || focus {
        p.rect_filled(
            r,
            7,
            if selected {
                tinted(ui)
            } else {
                ui.visuals().widgets.hovered.weak_bg_fill
            },
        );
    }
    if focus {
        p.rect_stroke(r, 7, Stroke::new(1.0_f32, accent(ui)), StrokeKind::Inside);
    }
    let x = r.left() + 12.;
    p.text(
        pos2(x, r.center().y - if detail.is_some() { 8. } else { 0. }),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(14.),
        fg,
    );
    if let Some((note, color)) = detail {
        let mut job =
            text::LayoutJob::simple_singleline(note.to_string(), FontId::proportional(12.), color);
        job.wrap.max_width = r.width() - 50.;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let galley = p.layout_job(job);
        let y = r.center().y + 9. - galley.size().y / 2.;
        p.galley(pos2(x, y), galley, color);
    }
    if selected {
        icon(p, r.right_center() - vec2(19., 0.), 18., Icon::Check, fg);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

impl Studio {
    fn weapon_effects(&self) -> Vec<WeaponEffect> {
        effects::WEAPONS
            .iter()
            .map(|&key| WeaponEffect {
                key,
                current: self.loadout.current_effect(key),
                queued: self.loadout.effects.contains_key(key),
            })
            .collect()
    }

    pub(super) fn open_extra(&mut self) {
        self.extra = true;
        self.effect_target = None;
        self.effect_choice = common_preset(&self.weapon_effects(), None);
    }

    fn effect_weapons(&mut self, ui: &mut Ui, rows: &[WeaponEffect], row_height: f32) {
        ui.label(
            RichText::new("Weapon group")
                .strong()
                .size(16.)
                .color(ink(ui)),
        );
        ui.spacing_mut().item_spacing.y = 3.;
        ui.add_space(4.);
        let available = rows.iter().filter(|row| row.current.is_some()).count();
        let mut target = self.effect_target;
        let all = format!("All supported weapons ({available})");
        if choice(ui, &all, None, target.is_none(), 36.).clicked() {
            target = None;
        }
        let mut last_class = None;
        for row in rows {
            let Some(weapon) = WEAPONS.iter().find(|w| w.script == row.key) else {
                continue;
            };
            if last_class != Some(weapon.class) {
                ui.add_space(3.);
                ui.label(
                    RichText::new(CLASSES[weapon.class])
                        .size(13.)
                        .strong()
                        .color(muted(ui)),
                );
                last_class = Some(weapon.class);
            }
            let (detail, color) = match row.current.as_deref() {
                None => (String::from("Script unavailable"), warning(ui)),
                Some(id) if row.queued => {
                    (format!("Queued  ·  {}", effects::label(id)), accent(ui))
                }
                Some(id) => (format!("Current  ·  {}", effects::label(id)), muted(ui)),
            };
            let selected = target == Some(row.key);
            let mut help = detail.clone();
            if !weapon.shared_names().is_empty() {
                help.push_str(&format!("\nAlso affects {}", weapon.shared_names()));
            }
            let clicked = ui
                .add_enabled_ui(row.current.is_some(), |ui| {
                    choice(
                        ui,
                        effects::weapon(row.key),
                        Some((&detail, color)),
                        selected,
                        row_height,
                    )
                    .on_hover_text(help)
                    .on_disabled_hover_text("This group needs a readable TF2 weapon script.")
                    .clicked()
                })
                .inner;
            if clicked {
                target = Some(row.key);
            }
        }
        if target != self.effect_target {
            self.effect_target = target;
            self.effect_choice = common_preset(rows, target);
        }
    }

    fn effect_presets(&mut self, ui: &mut Ui, row_height: f32) {
        ui.label(
            RichText::new("Effect preset")
                .strong()
                .size(16.)
                .color(ink(ui)),
        );
        ui.spacing_mut().item_spacing.y = 3.;
        ui.add_space(4.);
        for &(name, id) in effects::OPTIONS {
            let selected = self.effect_choice == Some(id);
            let hint = if id.is_empty() {
                "Restore the original TF2 effects for surfaces, players and water."
            } else {
                id
            };
            if choice(ui, name, None, selected, row_height)
                .on_hover_text(hint)
                .clicked()
            {
                self.effect_choice = Some(id);
            }
        }
    }

    pub(super) fn explosion_dialog(&mut self, ctx: &Context) {
        if !self.extra {
            return;
        }
        let rows = self.weapon_effects();
        let available = rows.iter().filter(|r| r.current.is_some()).count();
        let short = ctx.screen_rect().height() < 660.;
        let modal = Modal::new(Id::new("extras"))
            .frame(Frame::window(&ctx.style()).inner_margin(if short { 16 } else { 22 }).corner_radius(12))
            .show(ctx, |ui| {
                ui.set_width((ctx.screen_rect().width() - 88.).clamp(540., 660.));
                ui.spacing_mut().item_spacing = vec2(28., if short { 6. } else { 9. });
                ui.horizontal(|ui| {
                    ui.label(title("Explosion effects", 22.).color(ink(ui)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (rect, close) = ui.allocate_exact_size(vec2(30., 30.), Sense::click());
                        close.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Close"));
                        if close.hovered() || close.has_focus() {
                            ui.painter().rect_filled(rect, 6, tinted(ui));
                        }
                        icon(ui.painter(), rect.center(), 18., Icon::Close, ink(ui));
                        if close.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Close  ·  Esc").clicked() {
                            self.extra = false;
                        }
                    });
                });
                ui.label(RichText::new("One preset covers hits, misses and underwater explosions. Sounds stay unchanged.").size(13.).color(muted(ui)));
                ui.separator();
                let area = ui.available_rect_before_wrap();
                let top = area.top();
                ui.columns(2, |cols| {
                    self.effect_weapons(&mut cols[0], &rows, if short { 40. } else { 45. });
                    self.effect_presets(&mut cols[1], if short { 40. } else { 44. });
                });
                let bottom = ui.min_rect().bottom();
                ui.painter().vline(area.center().x, top..=bottom, Stroke::new(1_f32, line(ui)));
                ui.separator();
                let changed = rows.iter().filter(|r| {
                    self.effect_target.is_none_or(|key| key == r.key)
                        && r.current.as_deref().zip(self.effect_choice)
                            .is_some_and(|(current, id)| !current.eq_ignore_ascii_case(id))
                }).count();
                let summary = if available == 0 {
                    "Locate TF2 to load weapon scripts.".to_string()
                } else if self.effect_choice.is_none() {
                    "Choose a preset to replace the current effects.".to_string()
                } else if changed == 0 {
                    "This preset is already selected.".to_string()
                } else if changed == 1 {
                    "1 weapon group will change.".to_string()
                } else {
                    format!("{changed} weapon groups will change.")
                };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(summary).size(13.).color(if available == 0 { warning(ui) } else { muted(ui) }));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let confirm = ui.add_enabled_ui(changed > 0, |ui| primary(ui, "Queue effect", 144.)).inner;
                        if confirm.on_hover_text("Review and install queued changes from the loadout.").clicked() {
                            if let Some(id) = self.effect_choice {
                                self.remember();
                                self.loadout.set_effect(self.effect_target, id);
                                self.finish_action();
                                self.extra = false;
                            }
                        }
                    });
                });
            });
        if modal.should_close() {
            self.extra = false;
        }
    }
}
