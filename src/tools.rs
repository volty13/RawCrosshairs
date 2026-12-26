use super::*;

const GREEN: Color32 = Color32::from_rgb(35, 63, 54);
const FILTERS: [&str; 4] = ["Auto", "Crisp", "Smooth", "Pixel"];

fn target_checkbox(ui: &mut Ui, checked: &mut bool, enabled: bool, name: &str) -> Response {
    let active = *checked;
    ui.scope(|ui| {
        ui.spacing_mut().icon_width = 16.;
        if active {
            let widget = &mut ui.visuals_mut().widgets.inactive;
            widget.fg_stroke = Stroke::new(1.7_f32, BG);
            widget.bg_fill = ACCENT;
        }
        let text = RichText::new(name).color(if active { ACCENT } else { TEXT });
        ui.add_enabled(enabled, Checkbox::new(checked, text))
    })
    .inner
}

impl Studio {
    fn source_picker(&mut self, ui: &mut Ui) {
        self.complete_thumbs(ui.ctx());
        let mut id = self.id;
        let total = self.thumbs.len();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Crosshair").size(19.).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .small_button("Reset")
                    .on_hover_text("Return to the assigned crosshair for this weapon")
                    .clicked()
                {
                    self.choose_weapon(self.loadout.current);
                    id = self.id;
                }
            });
        });
        ui.horizontal(|ui| {
            ComboBox::from_id_salt("sprite")
                .truncate()
                .width(ui.available_width() - 76.)
                .height(320.)
                .selected_text(&self.src().title)
                .show_ui(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.;
                    for (j, src) in self.loadout.scan.library.iter().enumerate() {
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    Image::new((self.thumbs[j].id(), vec2(34., 34.)))
                                        .sense(Sense::click()),
                                )
                                .clicked()
                            {
                                id = j;
                                ui.close_menu();
                            }
                            ui.selectable_value(&mut id, j, &src.title);
                        });
                    }
                });
            for (step, caption, info) in [
                (total - 1, "‹", "Previous crosshair"),
                (1, "›", "Next crosshair"),
            ] {
                if ui
                    .add_sized([30., 28.], Button::new(RichText::new(caption).size(18.)))
                    .on_hover_text(info)
                    .clicked()
                {
                    id = (id + step) % total;
                }
            }
        });
        let columns = if total == 7 { 7 } else { 6 };
        let side = ((ui.available_width() - 5. * (columns - 1) as f32) / columns as f32).floor();
        ScrollArea::vertical()
            .id_salt("art")
            .max_height(side * 2. + 6.)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(5.);
                for start in (0..total).step_by(columns) {
                    ui.horizontal(|ui| {
                        for j in start..total.min(start + columns) {
                            let (r, resp) =
                                ui.allocate_exact_size(Vec2::splat(side), Sense::click());
                            let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                            p.rect_filled(
                                r,
                                5,
                                if j == id {
                                    GREEN
                                } else if resp.hovered() {
                                    WELL
                                } else {
                                    BG
                                },
                            );
                            if j == id {
                                p.rect_stroke(
                                    r,
                                    5,
                                    Stroke::new(1.25_f32, ACCENT),
                                    StrokeKind::Inside,
                                );
                            }
                            p.image(
                                self.thumbs[j].id(),
                                r.shrink(1.),
                                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                Color32::WHITE,
                            );
                            if resp
                                .on_hover_text(&self.loadout.scan.library[j].title)
                                .clicked()
                            {
                                id = j;
                            }
                        }
                    });
                }
            });
        if id != self.id {
            self.choose_source(id);
        }
        if self.src().opaque {
            ui.colored_label(
                Color32::LIGHT_YELLOW,
                "This image has an opaque background.",
            );
        }
    }
    fn appearance(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label("Scale");
            ui.spacing_mut().slider_width = ui.available_width() - 72.;
            ui.add(Slider::new(&mut self.scale, 8..=96).show_value(false));
            ui.add_sized(
                [ui.available_width(), 27.],
                DragValue::new(&mut self.scale).range(8..=96),
            );
        });
        self.refresh(ui.ctx());
        ui.horizontal(|ui|{
            ui.label("Filter");
            ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                let title=if self.auto {format!("Auto uses {}",FILTERS[self.filter+1])} else { "Manual".to_string() };
                ui.label(label(title)).on_hover_text("Auto checks the artwork and size. Pixel keeps hard edges. Crisp smooths curves. Smooth softens transitions.");
            });
        });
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
        ui.separator();
        ui.label("Color");
        let mut override_on = usize::from(self.mode != 0);
        tabs(ui, &["Original", "Override"], &mut override_on);
        if override_on == 0 {
            self.mode = 0;
        } else if self.mode == 0 {
            self.mode = 1;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = (ui.available_width() - 7. * 29.) / 6.;
            for c in [
                [255, 255, 255],
                [0, 255, 0],
                [0, 226, 255],
                [255, 76, 151],
                [255, 221, 24],
                [255, 82, 56],
                [139, 138, 255],
            ] {
                let (r, res) = ui.allocate_exact_size(vec2(29., 28.), Sense::click());
                let color = Color32::from_rgb(c[0], c[1], c[2]);
                ui.painter().circle_filled(r.center(), 10., color);
                if self.mode != 0 && c == self.rgb || res.hovered() {
                    ui.painter()
                        .circle_stroke(r.center(), 13., Stroke::new(1.5_f32, TEXT));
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
        });
        if self.mode != 0 {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.;
                for (idx, ch) in ["R", "G", "B"].iter().enumerate() {
                    ui.label(label(*ch));
                    ui.add_sized(
                        [58., 26.],
                        DragValue::new(&mut self.rgb[idx]).range(0..=255),
                    );
                }
                ui.color_edit_button_srgb(&mut self.rgb)
                    .on_hover_text("Custom color");
            });
            if self.mode == 2 {
                ui.horizontal(|ui| {
                    ui.label(label("Solid fill is on."));
                    if ui.small_button("Restore outlines").clicked() {
                        self.mode = 1;
                    }
                });
            }
        }
        ui.separator();
        ui.collapsing("Fine tuning", |ui| {
            if self.mode != 0 {
                let mut fill = self.mode == 2;
                if ui
                    .checkbox(&mut fill, "Fill dark outlines too")
                    .on_hover_text(
                        "Solid fill replaces shading and may make the strokes look thicker.",
                    )
                    .changed()
                {
                    self.mode = if fill { 2 } else { 1 };
                }
            }
            ui.horizontal(|ui| {
                ui.label("Canvas at scale 32")
                    .on_hover_text("Transparent margins count toward the total size.");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add(DragValue::new(&mut self.base).range(2..=768).suffix(" px"));
                });
            });
            let n = self.settings().region();
            ui.label(label(format!("Sprite region   {n} × {n} px")));
        });
        self.refresh(ui.ctx());
        if self.result.visible.0 == 0 {
            ui.colored_label(
                Color32::LIGHT_RED,
                "Empty crosshair. Try Auto or a larger size.",
            );
        } else if (self.scale * self.base + 16) / 32 > 768 {
            ui.colored_label(Color32::LIGHT_YELLOW, "Output is capped at 768 pixels.");
        }
    }
    fn assignments(&mut self, ui: &mut Ui) {
        let w = WEAPONS[self.loadout.current];
        let class = CLASSES[w.class];
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Apply crosshair").size(17.).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(!self.history.is_empty(), Button::new("Undo").small())
                    .on_hover_text("Undo the last assignment or effect change")
                    .clicked()
                {
                    self.undo();
                }
            });
        });
        let mut available = [false; 4];
        ui.horizontal(|ui| {
            target_checkbox(ui, &mut self.only_class, true, &format!("Only {class}"))
                .on_hover_text(
                    "Limit checked slots to the current class. Leave unchecked for every class.",
                );
            for (j, present) in available.iter_mut().enumerate() {
                *present = WEAPONS.iter().any(|o| {
                    (!self.only_class || o.class == w.class)
                        && o.slot == ["Primary", "Secondary", "Melee", "Utility"][j]
                });
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(self.slots.contains(&true), Button::new("Clear").small())
                    .on_hover_text("Clear the slot selection to apply to one weapon")
                    .clicked()
                {
                    self.slots = [false; 4];
                }
                if ui.small_button("All slots").clicked() {
                    self.slots = available;
                }
            });
        });
        for row in 0..2 {
            ui.columns(2, |cols| {
                for (j, ui) in cols.iter_mut().enumerate() {
                    let i = 2 * row + j;
                    let label = ["Primaries", "Secondaries", "Melee", "Misc"][i];
                    let enabled = available[i] || self.slots[i];
                    let response = target_checkbox(ui, &mut self.slots[i], enabled, label);
                    if !available[i] {
                        response.on_disabled_hover_text(format!(
                            "{class} has no weapons in this slot."
                        ));
                    } else if i == 3 {
                        response.on_hover_text("Building and sapper placement");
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
        let can_apply = n != 0 && self.result.visible.0 > 0;
        let apply = Button::new(RichText::new(target).strong().color(BG))
            .fill(ACCENT)
            .corner_radius(6);
        let response = ui
            .add_enabled_ui(can_apply, |ui| {
                ui.add_sized([ui.available_width(), 35.], apply)
            })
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
        let count = self.loadout.pending_keys().len();
        let text = if count == 0 {
            "Review loadout".to_string()
        } else {
            format!("Review & install   ·   {count}")
        };
        let b = Button::new(RichText::new(text).color(if count == 0 { TEXT } else { ACCENT }))
            .fill(if count == 0 { WELL } else { GREEN })
            .corner_radius(6);
        if ui.add_sized([ui.available_width(), 34.], b).clicked() {
            self.review = true;
        }
    }
    pub(super) fn draw_panel(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 7.;
        if self.full {
            ui.horizontal(|ui| {
                section(ui, "RETICLE");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("Exit   Esc").clicked() {
                        self.set_full(ui.ctx(), false);
                    }
                    if ui.small_button("Hide   H").clicked() {
                        self.panel = false;
                    }
                    if ui.small_button("Setup").clicked() {
                        self.details = true;
                    }
                });
            });
        }
        let short = ui.available_height() < 625.;
        if short {
            ui.spacing_mut().item_spacing.y = 4.;
        }
        let height = (ui.available_height() - if short { 216. } else { 240. }).max(95.);
        ScrollArea::vertical()
            .id_salt("edit_controls")
            .max_height(height)
            .auto_shrink([false, self.full])
            .show(ui, |ui| {
                if short {
                    ui.spacing_mut().item_spacing.y = 3.;
                    ui.spacing_mut().interact_size.y = 23.;
                }
                if self.full {
                    self.loadout_picker(ui);
                    ui.horizontal(|ui| {
                        if ui.button("Additional settings").clicked() {
                            self.open_extra();
                        }
                        self.file_buttons(ui, true);
                    });
                    ui.separator();
                }
                self.source_picker(ui);
                ui.separator();
                self.appearance(ui);
            });
        self.assignments(ui);
    }
    pub(super) fn open_extra(&mut self) {
        self.extra = true;
        self.effect_target = None;
        self.sync_effect();
    }
    fn sync_effect(&mut self) {
        let mut current = effects::WEAPONS
            .iter()
            .filter(|&&k| self.effect_target.is_none_or(|t| t == k))
            .filter_map(|&k| self.loadout.current_effect(k));
        self.effect_choice = current
            .next()
            .filter(|id| current.all(|v| v.eq_ignore_ascii_case(id)))
            .and_then(|id| {
                effects::OPTIONS
                    .iter()
                    .find(|(_, v)| v.eq_ignore_ascii_case(&id))
                    .map(|(_, v)| *v)
            });
    }
    pub(super) fn explosion_dialog(&mut self, ctx: &Context) {
        if !self.extra {
            return;
        }
        let panel = Modal::new(Id::new("extras"))
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(20)
                    .corner_radius(10)
                    .stroke(Stroke::new(1_f32, LINE)),
            )
            .show(ctx, |ui| {
                ui.set_width(480.);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Additional settings").size(21.).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Close   Esc").clicked() {
                            self.extra = false;
                        }
                    });
                });
                ui.separator();
                ui.label(RichText::new("Explosion effect").size(17.).strong());
                ui.label(label(
                    "One preset for every impact and detonation. Sounds stay unchanged.",
                ));
                let choices: Vec<_> = effects::WEAPONS
                    .iter()
                    .map(|&k| (k, self.loadout.current_effect(k)))
                    .collect();
                let available = choices.iter().filter(|(_, v)| v.is_some()).count();
                let mut target = self.effect_target;
                ui.horizontal(|ui| {
                    ui.add_sized([85., 26.], Label::new("Weapons").halign(Align::LEFT));
                    ComboBox::from_id_salt("explosive_weapons")
                        .width(ui.available_width())
                        .selected_text(target.map_or_else(
                            || format!("All supported weapons ({available})"),
                            |k| effects::weapon(k).to_string(),
                        ))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut target,
                                None,
                                format!("All supported weapons ({available})"),
                            );
                            for (k, v) in &choices {
                                ui.add_enabled_ui(v.is_some(), |ui| {
                                    ui.selectable_value(&mut target, Some(*k), effects::weapon(k));
                                });
                            }
                        });
                });
                if target != self.effect_target {
                    self.effect_target = target;
                    self.sync_effect();
                }
                ui.horizontal(|ui| {
                    ui.add_sized([85., 26.], Label::new("Effect").halign(Align::LEFT));
                    ComboBox::from_id_salt("particle")
                        .width(ui.available_width())
                        .selected_text(self.effect_choice.map_or("Choose a preset", effects::label))
                        .show_ui(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 3.;
                            for &(title, id) in effects::OPTIONS {
                                ui.selectable_value(&mut self.effect_choice, Some(id), title);
                            }
                        });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    section(ui, "WEAPON");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        section(ui, "CURRENT EFFECT");
                    });
                });
                let mut count = 0;
                for (key, current) in choices {
                    let selected = target.is_none_or(|k| k == key);
                    let changed = selected
                        && current.as_ref().is_some_and(|v| {
                            self.effect_choice
                                .is_some_and(|c| !c.eq_ignore_ascii_case(v))
                        });
                    if changed {
                        count += 1;
                    }
                    ui.horizontal(|ui| {
                        let name = effects::weapon(key);
                        ui.label(RichText::new(name).color(if selected { TEXT } else { MUTED }));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let title = current
                                .as_deref()
                                .map_or("Script unavailable", effects::label);
                            let queued = self.loadout.effects.contains_key(key);
                            if queued {
                                ui.colored_label(ACCENT, "Queued")
                                    .on_hover_text("Queued for review");
                            }
                            ui.add(
                                Label::new(RichText::new(title).color(if queued {
                                    ACCENT
                                } else {
                                    MUTED
                                }))
                                .truncate(),
                            )
                            .on_hover_text(title);
                        });
                    });
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if available == 0 {
                        ui.label(label("Load a weapon pack in TF2 setup."));
                    } else if count == 0 {
                        ui.label(label(if self.effect_choice.is_some() {
                            "Already selected"
                        } else {
                            "Choose an effect above."
                        }));
                    } else {
                        ui.label(label(format!(
                            "Changing {count} of {available} weapon groups"
                        )));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let button = Button::new(RichText::new("Queue effect").strong().color(BG))
                            .min_size(vec2(145., 35.))
                            .fill(ACCENT);
                        if ui.add_enabled(count > 0, button).clicked() {
                            if let Some(id) = self.effect_choice {
                                self.remember();
                                self.loadout.set_effect(target, id);
                                self.finish_action();
                                self.extra = false;
                            }
                        }
                    });
                });
            });
        if panel.should_close() {
            self.extra = false;
        }
    }
}
