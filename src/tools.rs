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
        let mut open = false;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Crosshair")
                    .size(if ui.available_width() < 307. {
                        16.
                    } else {
                        18.
                    })
                    .strong(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 5.;
                if ui
                    .small_button("Reset")
                    .on_hover_text("Return to the assigned crosshair")
                    .clicked()
                {
                    self.choose_weapon(self.loadout.current);
                }
                if let Some(edit) = self.loadout.stock_edit(self.loadout.active(), 32) {
                    if ui
                        .small_button("Stock")
                        .on_hover_text("Preview this weapon's original TF2 crosshair at scale 32")
                        .clicked()
                    {
                        self.choose_source(edit.id);
                        self.base = edit.settings.base;
                        self.scale = 32;
                        self.native = false;
                        self.collection = 4;
                    }
                }
                open = ui
                    .small_button(
                        RichText::new(format!("Browse   {}", self.loadout.scan.library.len()))
                            .color(ACCENT),
                    )
                    .on_hover_text("Search the crosshair library")
                    .clicked();
            });
        });
        let mut ids = self.loadout.ids(self.collection);
        if !ids.contains(&self.id) {
            ids = self.loadout.ids(0);
        }
        let total = ids.len();
        let pos = ids.iter().position(|&id| id == self.id).unwrap_or(0);
        let mut next = None;
        ui.horizontal(|ui| {
            let title = &self.src().title;
            open |= ui
                .add_sized(
                    [ui.available_width() - 76., 30.],
                    Button::new(title).truncate(),
                )
                .on_hover_text(format!("Browse crosshairs\n{title}"))
                .clicked();
            for (step, caption, info) in [
                (total - 1, "‹", "Previous crosshair"),
                (1, "›", "Next crosshair"),
            ] {
                if ui
                    .add_sized([30., 30.], Button::new(RichText::new(caption).size(18.)))
                    .on_hover_text(info)
                    .clicked()
                {
                    next = Some(ids[(pos + step) % total]);
                }
            }
        });
        let first = pos.saturating_sub(3).min(total.saturating_sub(7));
        let side = ((ui.available_width() - 30.) / 7.).floor();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            for &j in ids.iter().skip(first).take(7) {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
                let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                p.rect_filled(
                    r,
                    5,
                    if j == self.id {
                        GREEN
                    } else if resp.hovered() {
                        WELL
                    } else {
                        BG
                    },
                );
                if j == self.id {
                    p.rect_stroke(r, 5, Stroke::new(1.25_f32, ACCENT), StrokeKind::Inside);
                }
                let src = &self.loadout.scan.library[j];
                if src.kind == defaults::Kind::Hidden {
                    p.text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        "Off",
                        FontId::proportional(13.),
                        MUTED,
                    );
                } else {
                    p.image(
                        self.thumbs[j].id(),
                        r.shrink(1.),
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        Color32::WHITE,
                    );
                }
                if resp.on_hover_text(&src.title).clicked() {
                    next = Some(j);
                }
            }
        });
        if let Some(id) = next {
            if id != self.id {
                self.choose_source(id);
            }
        }
        if open {
            self.gallery = true;
            self.search.clear();
            if !self.loadout.ids(self.collection).contains(&self.id) {
                self.collection = 0;
            }
        }
        if self.src().opaque {
            ui.colored_label(
                Color32::LIGHT_YELLOW,
                "This image has an opaque background.",
            );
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
        ui.horizontal(|ui| {
            let supported = self.src().width.max(self.src().height) <= 2048;
            if target_checkbox(ui, &mut self.native, supported, "Disable baking")
                .on_hover_text("Keep the original texture resolution and let TF2 scale it. Color overrides still apply.")
                .on_disabled_hover_text("This requires an image no larger than 2048 px per side.")
                .changed()
            {
                self.dirty = true;
            }
            self.refresh(ui.ctx());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.native {
                    let src = self.src();
                    ui.label(label(format!("{} × {} px source", src.width, src.height)));
                } else {
                    let title = if self.auto {
                        format!("Auto uses {}", FILTERS[self.filter + 1])
                    } else {
                        "Manual filter".to_string()
                    };
                    ui.label(label(title)).on_hover_text("Auto checks the artwork and size. Pixel keeps hard edges. Crisp smooths curves. Smooth softens transitions.");
                }
            });
        });
        if self.native {
            let mode = if self.src().point {
                "Nearest"
            } else {
                "Linear"
            };
            ui.label(label(format!("TF2 sampling   ·   {mode}")));
        } else {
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
        if !self.native || self.mode != 0 {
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
                if !self.native {
                    ui.horizontal(|ui| {
                        ui.label("Canvas at scale 32")
                            .on_hover_text("Transparent margins count toward the total size.");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add(DragValue::new(&mut self.base).range(2..=768).suffix(" px"));
                        });
                    });
                    let n = self.settings().region();
                    ui.label(label(format!("Sprite region   {n} × {n} px")));
                }
            });
        }
        self.refresh(ui.ctx());
        if self.result.visible.0 == 0 {
            ui.colored_label(
                Color32::LIGHT_RED,
                if self.native {
                    "Empty preview. Increase scale or enable baking."
                } else {
                    "Empty crosshair. Try Auto or a larger size."
                },
            );
        } else if !self.native && (self.scale * self.base + 16) / 32 > 768 {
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
        let can_apply =
            n != 0 && (self.result.visible.0 > 0 || self.src().kind == defaults::Kind::Hidden);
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
                if self.src().kind == defaults::Kind::Static {
                    self.appearance(ui);
                } else {
                    self.special_source(ui);
                }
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

        click(&ctx, &mut editor, "Disable baking");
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
        click(&ctx, &mut editor, "Locate TF2");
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
