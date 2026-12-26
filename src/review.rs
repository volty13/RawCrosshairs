use super::*;
use std::collections::BTreeSet;

fn count(n: usize, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

impl Studio {
    pub(super) fn review_dialog(&mut self, ctx: &Context) {
        if !self.review {
            return;
        }
        let queued = self.loadout.pending_keys();
        let pending = !queued.is_empty();
        let crosshairs = !self.loadout.pending.is_empty();
        let mut select = None;
        let mut remove = None;
        let response = Modal::new(Id::new("review_install"))
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(18)
                    .corner_radius(10)
                    .stroke(Stroke::new(1_f32, LINE)),
            )
            .show(ctx, |ui| {
                ui.set_width(540.);
                ui.spacing_mut().item_spacing.y = 7.;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if pending {
                            "Review changes"
                        } else {
                            "Installed loadout"
                        })
                        .strong()
                        .size(21.),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Close   Esc").clicked() {
                            self.review = false;
                        }
                    });
                });
                if pending {
                    ui.label(label(format!(
                        "{}   /   {}   /   {}",
                        count(queued.len(), "weapon group"),
                        count(self.loadout.pending.len(), "crosshair edit"),
                        count(self.loadout.effects.len(), "explosion edit")
                    )));
                } else {
                    ui.label(label(
                        "No pending changes. Select a weapon to edit its crosshair.",
                    ));
                }
                ui.separator();

                // Each shared script gets one row. Prefer the selected class when
                // clicking a multi-class entry to return to the editor.
                let mut seen = BTreeSet::new();
                let max_h = (ctx.screen_rect().height() - if pending { 378. } else { 162. })
                    .clamp(107., 410.);
                ScrollArea::vertical()
                    .id_salt(("review_rows", pending))
                    .max_height(max_h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 5.;
                        for (i, w) in WEAPONS.iter().enumerate() {
                            let k = w.script;
                            if (pending && !queued.contains(k)) || !seen.insert(k) {
                                continue;
                            }
                            let edit = if pending {
                                self.loadout.pending.get(k).copied()
                            } else {
                                self.loadout.installed(k).or_else(||self.loadout.stock_edit(k,32))
                            };
                            let effect = self.loadout.effects.get(k).copied();
                            let shared = WEAPONS
                                .iter()
                                .filter(|o| o.script == k)
                                .map(|o| CLASSES[o.class])
                                .collect::<Vec<_>>()
                                .join(" / ");
                            let aliases = w.shared_names();
                            let hint = if aliases.is_empty() {
                                k.to_owned()
                            } else {
                                format!("Also affects {aliases}\n{k}")
                            };
                            let missing = self.loadout.script(k).is_none();
                            if seen.len() > 1 {
                                ui.separator();
                            }
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.;
                                ui.allocate_ui_with_layout(
                                    vec2(176., 36.),
                                    Layout::top_down(Align::Min),
                                    |ui| {
                                        ui.set_width(176.);
                                        ui.add(Label::new(label(&shared)).truncate())
                                            .on_hover_text(&shared);
                                        let title = RichText::new(w.name).color(if missing {
                                            Color32::LIGHT_RED
                                        } else {
                                            ACCENT
                                        });
                                        if ui
                                            .add(Label::new(title).truncate().sense(Sense::click()))
                                            .on_hover_text(hint)
                                            .on_hover_cursor(CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            select = Some(if self.loadout.active() == k {
                                                self.loadout.current
                                            } else {
                                                i
                                            });
                                        }
                                    },
                                );
                                let width = if pending { 244. } else { 328. };
                                ui.allocate_ui_with_layout(
                                    vec2(width, 36.),
                                    Layout::top_down(Align::Min),
                                    |ui| {
                                        ui.set_width(width);
                                        if let Some(e) = edit {
                                            let name = &self.loadout.scan.library[e.id].title;
                                            let color = match e.settings.tint {
                                                Tint::Original => "Original".to_string(),
                                                Tint::Ink([r, g, b]) => {
                                                    format!("Override #{r:02X}{g:02X}{b:02X}")
                                                }
                                                Tint::Solid([r, g, b]) => {
                                                    format!("Solid #{r:02X}{g:02X}{b:02X}")
                                                }
                                            };
                                            let filter = if e.settings.native {"TF2 scaling"} else {["Crisp", "Smooth", "Pixel"][e.settings.filter.tab()]};
                                            let detail = format!(
                                                "Scale {}   ·   {filter}   ·   {color}",
                                                e.settings.scale
                                            );
                                            ui.add(
                                                Label::new(format!("Crosshair   {name}"))
                                                    .truncate(),
                                            )
                                            .on_hover_text(name);
                                            ui.add(Label::new(label(&detail)).truncate())
                                                .on_hover_text(detail);
                                        } else if !pending {
                                            ui.label(label("No crosshair assigned"));
                                        }
                                        if let Some(id) = effect {
                                            let text =
                                                format!("Explosion   {}", effects::label(id));
                                            ui.add(
                                                Label::new(RichText::new(&text).color(ACCENT))
                                                    .truncate(),
                                            )
                                            .on_hover_text(text);
                                        }
                                        if missing && pending {
                                            ui.colored_label(
                                                Color32::LIGHT_RED,
                                                "Weapon script missing",
                                            );
                                        }
                                    },
                                );
                                if pending
                                    && ui
                                        .add_sized([74., 28.], Button::new("Remove"))
                                        .on_hover_text(
                                            "Remove all pending edits for this weapon group",
                                        )
                                        .clicked()
                                {
                                    remove = Some(k);
                                }
                            });
                        }
                    });
                if !pending {
                    return;
                }
                ui.separator();
                if crosshairs
                    && self.loadout.cfg.scale != 32
                    && self.loadout.changes(true).len() > self.loadout.pending.len()
                {
                    ui.checkbox(
                        &mut self.preserve,
                        format!(
                            "Also bake other crosshairs at their current scale ({})",
                            self.loadout.cfg.scale
                        ),
                    );
                    if !self.preserve {
                        ui.label(label(
                            "Switching TF2 to scale 32 will resize unbaked crosshairs.",
                        ));
                    }
                }
                let preserve = crosshairs && self.preserve;
                let writes = self.loadout.changed_keys(preserve);
                let extra = writes.difference(&queued).count();
                let missing = writes
                    .iter()
                    .filter(|k| self.loadout.script(k).is_none())
                    .count();
                let total = writes.len();
                let note = if extra == 0 {
                    String::new()
                } else {
                    format!("   ·   {extra} extra to preserve size")
                };
                ui.label(format!(
                    "{} in tf/custom/{}{note}",
                    count(total, "script"),install::PACK
                ));
                let templates = writes.iter().filter(|k| !self.loadout.scan.scripts.contains_key(**k)).count();
                if templates > 0 && missing == 0 {
                    ui.label(label(format!("{} from built-in templates. Close TF2 before installing.", count(templates, "script"))));
                } else {
                    ui.label(label("Close TF2 before installing. Other packs stay intact."));
                }
                let overlap:BTreeSet<_>=writes.iter().filter_map(|k| self.loadout.scan.other_packs.get(*k).map(String::as_str)).collect();
                if !overlap.is_empty(){
                    let names=overlap.into_iter().collect::<Vec<_>>().join(", ");
                    ui.add(Label::new(label(format!("Overlapping weapon scripts in {names}"))).truncate())
                        .on_hover_text(format!("TF2 may load an earlier pack first. Check for conflicts with {names} if changes don't appear."));
                }
                if self.loadout.tf.is_none() {
                    ui.colored_label(
                        Color32::LIGHT_RED,
                        "Choose a TF2 folder in setup before installing.",
                    );
                } else if missing > 0 {
                    ui.colored_label(
                        Color32::LIGHT_RED,
                        format!(
                            "{}. Remove affected edits or load a complete pack.",
                            count(missing, "missing weapon script")
                        ),
                    );
                }
                if crosshairs {
                    ui.horizontal(|ui| {
                        ui.label(label(
                            "Global settings   ·   Scale 32, white RGB, file empty",
                        ));
                        if ui
                            .small_button("Copy console settings")
                            .on_hover_text(config::console())
                            .clicked()
                        {
                            ctx.copy_text(config::console().into());
                        }
                    });
                }
                ui.add_space(3.);
                ui.horizontal(|ui| {
                    if ui.button("Discard all").clicked()
                        && crate::interface::confirm(
                            "Discard all pending crosshair and explosion changes?",
                        )
                    {
                        self.loadout.pending.clear();
                        self.loadout.effects.clear();
                        self.history.clear();
                        self.choose_weapon(self.loadout.current);
                        self.review = false;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let install =
                            Button::new(RichText::new("Install / Update").strong().color(BG))
                                .fill(ACCENT)
                                .min_size(vec2(164., 36.))
                                .corner_radius(6);
                        if ui
                            .add_enabled(
                                missing == 0 && self.loadout.tf.is_some() && total > 0,
                                install,
                            )
                            .clicked()
                        {
                            match self.loadout.apply(preserve) {
                                Ok(mut msg) => {
                                    let index = self.loadout.current;
                                    self.replace(ctx, self.loadout.tf.clone());
                                    self.history.clear();
                                    self.choose_weapon(index);
                                    if crosshairs {
                                        msg.push_str(" Copy console settings from TF2 setup.");
                                    }
                                    self.message = Some((msg, false));
                                }
                                Err(e) => self.message = Some((e, true)),
                            }
                            self.review = false;
                        }
                    });
                });
            });
        if let Some(k) = remove {
            self.remember();
            self.loadout.pending.remove(k);
            self.loadout.effects.remove(k);
            if self.loadout.active() == k {
                self.choose_weapon(self.loadout.current);
            }
            if self.loadout.pending_keys().is_empty() {
                self.review = false;
            }
        }
        if let Some(i) = select {
            self.choose_weapon(i);
            self.review = false;
        }
        if response.should_close() {
            self.review = false;
        }
    }
}
