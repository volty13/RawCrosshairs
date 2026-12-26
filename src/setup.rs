use super::*;
use crate::icons::Icon;
use crate::interface::confirm;
use crate::theme as palette;

fn heading(ui: &mut Ui, text: &str) {
    ui.label(palette::title(text, 16.));
}

fn note(ui: &mut Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).size(13.).color(muted(ui)));
}

impl Studio {
    pub(super) fn setup_dialog(&mut self, ctx: &Context) {
        if !self.details {
            return;
        }
        let response = Modal::new(Id::new("tf2_setup"))
            .frame(
                Frame::window(&ctx.style())
                    .corner_radius(14)
                    .inner_margin(20),
            )
            .show(ctx, |ui| {
                ui.set_width((ctx.screen_rect().width() - 80.).clamp(480., 590.));
                ui.spacing_mut().item_spacing.y = 7.;
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(22.), Sense::hover());
                    crate::icons::icon(ui.painter(), r.center(), 22., Icon::Settings, accent(ui));
                    ui.label(palette::title("TF2 setup", 22.));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if palette::button(ui, "Close   Esc", Some(Icon::Close), 111., false)
                            .clicked()
                        {
                            self.details = false;
                        }
                    });
                });
                ui.separator();
                // Keep the title and close button in reach even with many scan warnings.
                ScrollArea::vertical()
                    .id_salt("setup_content")
                    .max_height((ctx.screen_rect().height() - 136.).clamp(180., 640.))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width() - 8.);
                        self.setup_folder(ui, ctx);
                        self.stock_controls(ui);
                        ui.separator();
                        self.setup_console(ui, ctx);
                        if !self.loadout.scan.warnings.is_empty() {
                            ui.separator();
                            heading(
                                ui,
                                &format!("Scan warnings ({})", self.loadout.scan.warnings.len()),
                            );
                            for item in &self.loadout.scan.warnings {
                                ui.add(Label::new(RichText::new(item).size(13.)).wrap());
                            }
                        }
                    });
            });
        if response.should_close() {
            self.details = false;
        }
    }

    fn setup_folder(&mut self, ui: &mut Ui, ctx: &Context) {
        let found = self.loadout.tf.is_some();
        let pending = !self.loadout.pending_keys().is_empty();
        let can_choose = !found || self.loadout.effects.is_empty();
        ui.horizontal(|ui| {
            heading(ui, "Game folder");
            if found {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let n = self.loadout.scan.scripts.len();
                    note(
                        ui,
                        format!("{n} weapon script{} loaded", if n == 1 { "" } else { "s" }),
                    );
                    let warnings = self.loadout.scan.warnings.len();
                    if warnings > 0 {
                        note(
                            ui,
                            format!(
                                "{warnings} warning{} below   ·",
                                if warnings == 1 { "" } else { "s" }
                            ),
                        );
                    }
                });
            }
        });
        if let Some(tf) = &self.loadout.tf {
            let path = tf.display().to_string();
            ui.add(Label::new(RichText::new(path.as_str()).monospace().size(13.)).truncate())
                .on_hover_text(path);
        } else {
            note(
                ui,
                "TF2 not detected. Select the Team Fortress 2 folder or its tf subfolder.",
            );
        }

        ui.horizontal(|ui| {
            let choose = if found {
                ui.add_enabled_ui(can_choose, |ui| palette::button(ui, "Choose TF2 folder", None, 159., false))
                    .inner.on_disabled_hover_text("Install or discard queued explosion edits before switching folders.")
            } else {
                primary(ui, "Choose TF2 folder", 162.)
            };
            if choose.clicked() {
                let mut dialog = rfd::FileDialog::new().set_title("Choose Team Fortress 2 or its tf folder");
                if let Some(tf) = &self.loadout.tf {
                    dialog = dialog.set_directory(tf);
                }
                if let Some(dir) = dialog.pick_folder() {
                    if let Some(tf) = Self::resolve_tf(&dir) {
                        self.message = None;
                        self.rebind(ctx, Some(tf));
                    } else {
                        self.message = Some(("Choose Team Fortress 2 or its tf folder.".into(), true));
                    }
                }
            }
            if ui.add_enabled_ui(found && !pending, |ui| palette::button(ui, "Rescan", Some(Icon::Reset), 100., false)).inner
                .on_hover_text("Read the TF2 settings and custom folder again")
                .clicked()
            {
                self.message = None;
                self.rebind(ctx, self.loadout.tf.clone());
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let undo = !pending && self.loadout.tf.as_deref().is_some_and(install::can_restore);
                if ui.add_enabled_ui(undo, |ui| palette::button(ui, "Undo last install", Some(Icon::Undo), 158., false)).inner
                    .on_disabled_hover_text(if pending {
                        "Install or discard pending edits before restoring a previous pack."
                    } else {
                        "No RawCrosshairs install found in this game folder."
                    })
                    .clicked()
                    && confirm("Undo the last RawCrosshairs install? Close TF2 first. Other packs will stay in place.")
                {
                    if let Some(tf) = self.loadout.tf.clone() {
                        match install::restore(&tf) {
                            Ok(msg) => {
                                self.rebind(ctx, Some(tf));
                                self.message = Some((msg, false));
                                self.details = false;
                            }
                            Err(e) => self.message = Some((e, true)),
                        }
                    }
                }
            });
        });
        if let Some((msg, true)) = &self.message {
            ui.add(Label::new(RichText::new(msg).size(13.).color(palette::danger(ui))).wrap());
        }
        if pending {
            ui.horizontal(|ui| {
                note(
                    ui,
                    if !can_choose {
                        "Install or discard edits before rescanning or switching folders."
                    } else if found {
                        "Install or discard edits before rescanning or undoing an install."
                    } else {
                        "Choosing a game folder keeps queued crosshair edits."
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if palette::button(ui, "Review changes", None, 132., false).clicked() {
                        self.details = false;
                        self.review = true;
                    }
                });
            });
        }
    }

    fn stock_controls(&mut self, ui: &mut Ui) {
        if self.loadout.stock.ids.is_empty() {
            return;
        }
        // One entry per script, including scripts shared by multiple weapons.
        let keys: Vec<_> = self
            .loadout
            .stock
            .weapons
            .keys()
            .copied()
            .filter(|&key| {
                !self.loadout.scan.assignments.contains_key(key)
                    && !self.loadout.scan.scripts.contains_key(key)
                    && !self.loadout.pending.contains_key(key)
                    && !self.drafts.contains_key(key)
            })
            .collect();
        ui.separator();
        ui.horizontal(|ui| {
            heading(ui, "Stock crosshairs");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let n = keys.len();
                note(
                    ui,
                    format!("{n} eligible weapon group{}", if n == 1 { "" } else { "s" }),
                );
            });
        });
        note(ui, "Resize each weapon’s own TF2 crosshair. Custom scripts, drafts and queued edits stay intact.");
        ui.horizontal(|ui| {
            ui.label("Scale");
            ui.spacing_mut().slider_width = (ui.available_width() - 340.).clamp(86., 172.);
            ui.add(Slider::new(&mut self.stock_scale, 8..=96).show_value(false));
            ui.add_sized([48., 30.], DragValue::new(&mut self.stock_scale).range(8..=96));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let hint = "Review these stock crosshairs before installation.";
                let response = ui.add_enabled_ui(!keys.is_empty(), |ui| {
                    primary(ui, "Queue for unassigned weapons", 244.)
                }).inner;
                if response.on_hover_text(hint)
                    .on_disabled_hover_text("Every stock weapon group already has a script, assignment, draft or pending crosshair.")
                    .clicked()
                {
                    let refresh_active = keys.contains(&self.loadout.active());
                    let before = self.loadout.pending.len();
                    self.remember();
                    for key in keys {
                        if let Some(edit) = self.loadout.stock_edit(key, self.stock_scale) {
                            self.loadout.stage(key, edit);
                        }
                    }
                    self.finish_action();
                    if self.loadout.pending.len() > before {
                        if refresh_active {
                            self.reset_weapon(self.loadout.current);
                        }
                        self.details = false;
                        self.review = true;
                    }
                }
            });
        });
    }

    fn setup_console(&self, ui: &mut Ui, ctx: &Context) {
        ui.horizontal(|ui| {
            heading(ui, "TF2 console");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let id = ui.id().with("copied_console");
                let now = ctx.input(|i| i.time);
                let copied = ctx
                    .data(|d| d.get_temp::<f64>(id))
                    .is_some_and(|end| now < end);
                let title = if copied {
                    "Copied"
                } else {
                    "Copy console settings"
                };
                if palette::button(ui, title, copied.then_some(Icon::Check), 180., false).clicked()
                {
                    ctx.copy_text(config::console().into());
                    ctx.data_mut(|d| d.insert_temp(id, now + 1.6));
                    ctx.request_repaint_after(std::time::Duration::from_millis(1650));
                }
            });
        });
        let cfg = &self.loadout.cfg;
        if self.loadout.tf.is_some() {
            ui.horizontal(|ui| {
                let [r, g, b] = cfg.rgb;
                note(
                    ui,
                    format!("Saved scale  {}      ·      RGB  {r}  {g}  {b}", cfg.scale),
                );
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.), Sense::hover());
                ui.painter().circle(
                    rect.center(),
                    6.,
                    Color32::from_rgb(r, g, b),
                    Stroke::new(1_f32, line(ui)),
                );
                if cfg.file.is_empty() && cfg.scale == 32 && cfg.rgb == [255; 3] {
                    ui.label(
                        RichText::new("Matches recommended settings")
                            .size(13.)
                            .color(accent(ui)),
                    );
                }
            });
            if !cfg.file.is_empty() {
                ui.label(
                    RichText::new("Your global crosshair file may override weapon assignments.")
                        .color(palette::warning(ui)),
                )
                .on_hover_text(cfg.file.as_str());
            }
        }
        note(ui, "Paste in TF2 to use the exported sizes and colors. RawCrosshairs leaves your config unchanged.");
        Frame::new()
            .fill(palette::soft(ui))
            .stroke(Stroke::new(1_f32, line(ui)))
            .corner_radius(8)
            .inner_margin(Margin::symmetric(12, 9))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(Label::new(RichText::new(config::console()).monospace().size(12.)).wrap());
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_actions_fit_smallest_window_with_pending_edits_and_long_warnings() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(900., 610.));
        let ctx = Context::default();
        palette::style(&ctx);
        let mut editor = Studio::at(&ctx, None);
        editor.details = true;
        let sample = editor.loadout.sample;
        editor.loadout.stock.ids.push(sample);
        editor
            .loadout
            .stock
            .weapons
            .insert(WEAPONS[0].script, sample);
        let preview = editor.edit();
        editor.loadout.stage(WEAPONS[1].script, preview);
        editor
            .loadout
            .stock
            .weapons
            .insert(WEAPONS[2].script, sample);
        editor.drafts.insert(WEAPONS[2].script, preview);
        editor
            .loadout
            .scan
            .warnings
            .push("script_path_".repeat(300));
        for dark in [true, false] {
            palette::theme(&ctx, dark);
            let mut draw = || {
                ctx.run(
                    RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    },
                    |ctx| editor.setup_dialog(ctx),
                )
            };
            for _ in 0..3 {
                let _ = draw();
            }
            let output = draw();
            for caption in [
                "Choose TF2 folder",
                "Rescan",
                "Undo last install",
                "Review changes",
                "1 eligible weapon group",
                "Queue for unassigned weapons",
                "Copy console settings",
                "Close   Esc",
            ] {
                assert!(
                    output.shapes.iter().any(|s| match &s.shape {
                        Shape::Text(t) if t.galley.text() == caption => {
                            let r = Rect::from_min_size(t.pos, t.galley.size());
                            s.clip_rect.contains_rect(r) && screen.contains_rect(r)
                        }
                        _ => false,
                    }),
                    "Clipped control: {caption}"
                );
            }
        }
    }
}
