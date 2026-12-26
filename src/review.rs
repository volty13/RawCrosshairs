use super::*;
use crate::icons::{icon, Icon};
use std::collections::BTreeSet;

fn count(n: usize, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

#[derive(Clone)]
enum ReviewNotice {
    Installed(Receipt),
    Failed(String),
}

#[derive(Clone, Copy)]
struct Receipt {
    total: usize,
    crosshairs: bool,
    overlaps: bool,
    copied: bool,
}

enum Action {
    Open(usize),
    Remove(&'static str),
    Discard,
    Setup,
    Install(Receipt),
}

// An effect and a replacement sprite can target the same script. Present each
// script once, with its final edit, including optional scale preservation.
struct Plan {
    edits: BTreeMap<&'static str, Edit>,
    queued: BTreeSet<&'static str>,
    extra: BTreeSet<&'static str>,
    overlaps: BTreeSet<String>,
    protected: Option<String>,
    missing: usize,
    templates: usize,
}

impl Plan {
    fn new(loadout: &Loadout, preserve: bool) -> Self {
        let edits = loadout.changes(preserve);
        let queued = loadout.pending_keys();
        let writes: BTreeSet<_> = edits
            .keys()
            .chain(loadout.effects.keys())
            .copied()
            .collect();
        let extra = writes.difference(&queued).copied().collect();
        let overlaps = writes
            .iter()
            .filter_map(|&key| loadout.scan.other_packs.get(key).cloned())
            .collect();
        let protected = loadout.tf.as_deref().and_then(blocked_destination);
        let missing = writes
            .iter()
            .filter(|&&key| loadout.script(key).is_none())
            .count();
        let templates = writes
            .iter()
            .filter(|&&key| {
                !loadout.scan.scripts.contains_key(key) && loadout.script(key).is_some()
            })
            .count();
        Self {
            edits,
            queued,
            extra,
            overlaps,
            protected,
            missing,
            templates,
        }
    }

    fn receipt(&self) -> Receipt {
        Receipt {
            total: self.queued.len() + self.extra.len(),
            crosshairs: !self.edits.is_empty(),
            overlaps: !self.overlaps.is_empty(),
            copied: false,
        }
    }

    fn notices(&self, ui: &mut Ui, loadout: &Loadout, error: Option<&str>) {
        if let Some(error) = error {
            note(ui, error, danger(ui));
        }
        if let Some(ref reason) = self.protected {
            note(ui, reason, danger(ui));
        }
        if loadout.tf.is_none() {
            note(ui,"Choose your TF2 folder to load installed scripts and enable installation. Queued work will stay in the editor.",warning(ui));
        } else if self.missing > 0 {
            note(
                ui,
                &format!(
                    "{} unavailable. Remove the affected edits or check your TF2 folder.",
                    count(self.missing, "weapon script")
                ),
                danger(ui),
            );
        }
        if !self.overlaps.is_empty() {
            let names = self
                .overlaps
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            note(ui,&format!("Overlapping scripts in {names}. TF2 may load an earlier pack first. The originals will stay in place."),warning(ui));
        }
        if !self.queued.is_empty() && loadout.scan.managed.contains(install::LEGACY) {
            note(ui,"Installing moves your existing !Reticle pack to crosshairs. Undo restores the previous location.",muted(ui));
        }
    }
}

// This is an early explanation for the user. The installer still inspects the
// actual tree under its own lock, including junctions and unexpected files.
fn blocked_destination(tf: &Path) -> Option<String> {
    let custom = tf.join("custom");
    let folder = custom.join(install::PACK);
    match std::fs::symlink_metadata(&folder) {
        Ok(_) if !install::owns(&folder) => Some(format!(
            "Protected folder. RawCrosshairs does not own tf/custom/{}. Back it up and move it outside custom before installing. Your queue is safe.",
            install::PACK
        )),
        Ok(_) if install::owns(&custom.join(install::LEGACY)) => Some(format!(
            "Two RawCrosshairs packs are active. Keep one of {} or {} in tf/custom, then rescan.",
            install::PACK, install::LEGACY
        )),
        Err(e) if e.kind()!=std::io::ErrorKind::NotFound =>
            Some(format!("Cannot inspect the installation folder. {e}")),
        _ => None,
    }
}

fn short(ui: &mut Ui, text: &str, color: Color32) {
    ui.add(Label::new(RichText::new(text).size(12.).color(color)).truncate())
        .on_hover_text(text);
}

fn heading(ui: &mut Ui, title: &str, done: bool) -> bool {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(32., 32.), Sense::hover());
        ui.painter().rect_filled(r, 8, tinted(ui));
        icon(
            ui.painter(),
            r.center(),
            18.,
            if done { Icon::Check } else { Icon::Layers },
            accent(ui),
        );
        ui.label(theme::title(title, 22.).color(ink(ui)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            theme::button(ui, "Close   Esc", Some(Icon::Close), 111., false).clicked()
        })
        .inner
    })
    .inner
}

fn note(ui: &mut Ui, text: &str, color: Color32) {
    Frame::new()
        .fill(color.gamma_multiply(0.08))
        .corner_radius(6)
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.add(Label::new(RichText::new(text).size(13.).color(color)).wrap());
        });
}

fn detail(loadout: &Loadout, edit: Edit) -> String {
    let source = &loadout.scan.library[edit.id];
    match source.kind {
        defaults::Kind::Hidden => return "Crosshair hidden".into(),
        defaults::Kind::Reactive(_) => return "Movement reactive".into(),
        defaults::Kind::Static => {}
    }
    let s = edit.settings;
    let color = match s.tint {
        Tint::Original => "Original".to_string(),
        Tint::Ink([r, g, b]) => format!("#{r:02X}{g:02X}{b:02X}"),
        Tint::Solid([r, g, b]) => format!("Solid #{r:02X}{g:02X}{b:02X}"),
    };
    let mode = if s.native {
        "TF2 scaling"
    } else {
        ["Crisp", "Smooth", "Pixel"][s.filter.tab()]
    };
    format!("Scale {}   ·   {mode}   ·   {color}", s.scale)
}

impl Studio {
    fn review_row(
        &mut self,
        ui: &mut Ui,
        i: usize,
        edit: Option<Edit>,
        queued: bool,
        reviewing: bool,
    ) -> Option<Action> {
        let w = WEAPONS[i];
        let key = w.script;
        let mut action = None;
        let texture = edit
            .or_else(|| self.loadout.get(key))
            .map(|e| self.weapon_thumbnail(ui.ctx(), key, e));
        let shared = WEAPONS
            .iter()
            .filter(|o| o.script == key)
            .map(|o| CLASSES[o.class])
            .collect::<Vec<_>>()
            .join(" / ");
        let source = self
            .loadout
            .scan
            .packs
            .get(key)
            .map(String::as_str)
            .unwrap_or(if self.loadout.tf.is_none() {
                "TF2 folder needed"
            } else if reviewing && self.loadout.script(key).is_none() {
                "Missing script"
            } else if reviewing {
                "Built-in template"
            } else {
                "TF2 stock"
            });
        let other = self.loadout.scan.other_packs.get(key).map(String::as_str);
        let missing = reviewing && self.loadout.tf.is_some() && self.loadout.script(key).is_none();
        let effect = if reviewing {
            self.loadout.effects.get(key).map(|&id| id.to_owned())
        } else {
            self.loadout.current_effect(key)
        };
        let current = WEAPONS[self.loadout.current].class;
        let select = WEAPONS
            .iter()
            .position(|o| o.class == current && o.script == key)
            .unwrap_or(i);
        ui.push_id(key, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(10., 2.);
                let full = ui.available_width();
                let left = (full * 0.32).min(202.);
                let middle = full - left - 60. - if queued { 82. } else { 0. };
                let (r, resp) = ui.allocate_exact_size(vec2(40., 40.), Sense::click());
                ui.painter().rect_filled(r, 7, WELL);
                if let Some(texture) = texture {
                    ui.painter().image(
                        texture,
                        r.shrink(2.),
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        Color32::WHITE,
                    );
                }
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    action = Some(Action::Open(select));
                }
                ui.allocate_ui_with_layout(vec2(left, 46.), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(left);
                    let hint = if w.shared_names().is_empty() {
                        key.to_string()
                    } else {
                        format!("Also affects {}\n{key}", w.shared_names())
                    };
                    let name =
                        theme::title(w.name, 14.).color(if missing { danger(ui) } else { ink(ui) });
                    if ui
                        .add(Label::new(name).truncate().sense(Sense::click()))
                        .on_hover_text(hint)
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        action = Some(Action::Open(select));
                    }
                    short(ui, &shared, muted(ui));
                    let c = if missing {
                        danger(ui)
                    } else if other == Some(source) && reviewing {
                        warning(ui)
                    } else {
                        muted(ui)
                    };
                    short(ui, source, c);
                });
                ui.allocate_ui_with_layout(vec2(middle, 46.), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(middle);
                    if let Some(edit) = edit {
                        let title = &self.loadout.scan.library[edit.id].title;
                        ui.add(
                            Label::new(RichText::new(title).color(ink(ui)).size(14.)).truncate(),
                        )
                        .on_hover_text(title);
                        let info = detail(&self.loadout, edit);
                        let info = if queued && !self.loadout.pending.contains_key(key) {
                            format!("Keep size   ·   {info}")
                        } else {
                            info
                        };
                        short(ui, &info, muted(ui));
                    } else if reviewing {
                        short(ui, "Crosshair unchanged", muted(ui));
                    } else {
                        short(ui, "No crosshair loaded", muted(ui));
                    }
                    if let Some(ref id) = effect {
                        short(
                            ui,
                            &format!("Explosion   ·   {}", effects::label(id)),
                            accent(ui),
                        );
                    }
                    if let Some(pack) = other.filter(|p| *p != source) {
                        short(ui, &format!("Also in {pack}"), warning(ui));
                    }
                });
                if queued
                    && ui
                        .add_sized([72., 28.], Button::new("Remove"))
                        .on_hover_text("Remove all queued edits for this weapon group")
                        .clicked()
                {
                    action = Some(Action::Remove(key));
                }
            });
        });
        action
    }

    fn remove_review_entry(&mut self, key: &'static str) {
        self.remember();
        let removed = self.loadout.pending.remove(key);
        self.loadout.effects.remove(key);
        // Only the queued value is being removed. A later draft may differ.
        if removed.as_ref() == self.drafts.get(key) {
            self.drafts.remove(key);
        }
        if self.loadout.active() == key {
            self.view_weapon(self.loadout.current);
        }
        if self.loadout.pending_keys().is_empty() {
            self.review = false;
        }
    }

    fn review_list(&mut self, ui: &mut Ui, plan: &Plan, error: Option<&str>) -> Option<Action> {
        let pending = !plan.queued.is_empty();
        let hidden_height = if pending {
            325.
        } else if self.loadout.tf.is_some() {
            175.
        } else {
            233.
        };
        let row_height = (ui.ctx().screen_rect().height() - hidden_height).clamp(112., 445.);
        let mut action = None;
        ScrollArea::vertical()
            .id_salt((
                "review_rows",
                pending,
                error.is_some(),
                plan.protected.is_some(),
            ))
            .max_height(row_height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.set_width(ui.available_width() - 8.);
                ui.spacing_mut().item_spacing.y = 6.;
                plan.notices(ui, &self.loadout, error);
                let mut seen = BTreeSet::new();
                for (group, keys) in [("Queued", &plan.queued), ("Keep current size", &plan.extra)]
                {
                    if pending && keys.is_empty() {
                        continue;
                    }
                    if pending {
                        ui.label(
                            theme::title(format!("{group}   ·   {}", keys.len()), 13.)
                                .color(accent(ui)),
                        );
                    }
                    let mut first = true;
                    for (i, w) in WEAPONS.iter().enumerate() {
                        let key = w.script;
                        if (pending && !keys.contains(key)) || !seen.insert(key) {
                            continue;
                        }
                        if !first {
                            ui.separator();
                        }
                        first = false;
                        let edit = if pending {
                            plan.edits.get(key).copied()
                        } else {
                            self.loadout.get(key)
                        };
                        if let Some(a) =
                            self.review_row(ui, i, edit, plan.queued.contains(key), pending)
                        {
                            action = Some(a);
                        }
                    }
                    if !pending {
                        break;
                    }
                }
            });
        action
    }

    fn review_actions(&self, ui: &mut Ui, plan: &Plan) -> Option<Action> {
        let receipt = plan.receipt();
        let pending = receipt.total > 0;
        if !pending && self.loadout.tf.is_some() {
            return None;
        }
        ui.separator();
        if pending {
            let templates = if plan.templates == 0 {
                String::new()
            } else {
                format!("   ·   {} from templates", plan.templates)
            };
            ui.label(
                theme::title(
                    format!(
                        "{} to tf/custom/{}{templates}",
                        count(receipt.total, "script"),
                        install::PACK
                    ),
                    14.,
                )
                .color(ink(ui)),
            );
            if receipt.crosshairs {
                ui.horizontal(|ui| {
                    short(
                        ui,
                        "Close TF2 first. After install use scale 32 and white RGB.",
                        muted(ui),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .small_button("Copy console settings")
                            .on_hover_text(config::console())
                            .clicked()
                        {
                            ui.ctx().copy_text(config::console().into());
                        }
                    });
                });
            } else {
                short(
                    ui,
                    "Close TF2 first. Effect edits need no console changes.",
                    muted(ui),
                );
            }
        }
        let mut action = None;
        ui.horizontal(|ui| {
            if pending
                && theme::button(ui, "Discard all", None, 106., false).clicked()
                && crate::interface::confirm("Discard all queued crosshair and explosion changes?")
            {
                action = Some(Action::Discard);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.loadout.tf.is_none() {
                    if primary(ui, "Locate TF2", 150.).clicked() {
                        action = Some(Action::Setup);
                    }
                } else {
                    let can_install = plan.protected.is_none() && plan.missing == 0 && pending;
                    if ui
                        .add_enabled_ui(can_install, |ui| primary(ui, "Install / Update", 172.))
                        .inner
                        .clicked()
                    {
                        action = Some(Action::Install(receipt));
                    }
                    if !can_install
                        && theme::button(ui, "TF2 setup", Some(Icon::Settings), 124., false)
                            .clicked()
                    {
                        action = Some(Action::Setup);
                    }
                }
            });
        });
        action
    }

    fn review_panel(&mut self, ui: &mut Ui, error: Option<&str>) -> Option<Action> {
        let pending = !self.loadout.pending.is_empty() || !self.loadout.effects.is_empty();
        if heading(
            ui,
            if pending {
                "Review changes"
            } else {
                "Current loadout"
            },
            false,
        ) {
            self.review = false;
        }
        if pending {
            let summary = format!(
                "{}   ·   {}   ·   {}",
                count(self.loadout.pending_keys().len(), "weapon group"),
                count(self.loadout.pending.len(), "crosshair edit"),
                count(self.loadout.effects.len(), "effect edit")
            );
            short(ui, &summary, muted(ui));
        } else {
            short(
                ui,
                "Select a weapon to edit it. Each row represents one shared TF2 script.",
                muted(ui),
            );
        }
        if !self.loadout.pending.is_empty()
            && self.loadout.cfg.scale != 32
            && self.loadout.changes(true).len() > self.loadout.pending.len()
        {
            let caption = format!(
                "Also keep other crosshairs at their current size (scale {})",
                self.loadout.cfg.scale
            );
            ui.checkbox(&mut self.preserve,caption)
                .on_hover_text("Bake other recognized crosshairs so they keep their size when the global scale changes to 32.");
            if !self.preserve {
                short(
                    ui,
                    "Switching TF2 to scale 32 will resize other unbaked crosshairs.",
                    warning(ui),
                );
            }
        }
        ui.separator();
        let plan = Plan::new(&self.loadout, self.preserve);
        let row_action = self.review_list(ui, &plan, error);
        self.review_actions(ui, &plan).or(row_action)
    }

    fn review_success(&mut self, ui: &mut Ui, receipt: Receipt, notice_id: Id) {
        if heading(ui, "Loadout installed", true) {
            self.review = false;
        }
        ui.label(format!(
            "{} saved to tf/custom/{}.",
            count(receipt.total, "weapon script"),
            install::PACK
        ));
        if receipt.crosshairs {
            ui.label("Restart TF2, then paste these settings into its console. Scale 32 keeps your chosen sizes and white RGB preserves the colors.");
            Frame::new()
                .fill(tinted(ui))
                .inner_margin(10)
                .corner_radius(7)
                .show(ui, |ui| {
                    let console = RichText::new(config::console())
                        .monospace()
                        .size(13.)
                        .color(ink(ui));
                    ui.add(Label::new(console).wrap().selectable(true));
                });
            if primary(
                ui,
                if receipt.copied {
                    "Copied"
                } else {
                    "Copy console settings"
                },
                196.,
            )
            .clicked()
            {
                ui.ctx().copy_text(config::console().into());
                let copied = ReviewNotice::Installed(Receipt {
                    copied: true,
                    ..receipt
                });
                ui.ctx().data_mut(|d| d.insert_temp(notice_id, copied));
            }
        } else {
            ui.label("Restart TF2 to load the new effects. Your crosshair settings are unchanged.");
        }
        if receipt.overlaps {
            note(ui,"Other packs contain some of the same scripts. If an edit is missing in TF2, check which pack loads first.",warning(ui));
        }
        ui.separator();
        short(
            ui,
            "To restore an earlier pack, open TF2 setup and choose Undo last install.",
            muted(ui),
        );
    }

    fn review_action(&mut self, ctx: &Context, action: Action, notice_id: Id) {
        ctx.data_mut(|d| d.remove::<ReviewNotice>(notice_id));
        match action {
            Action::Open(i) => {
                self.choose_weapon(i);
                self.review = false;
            }
            Action::Remove(key) => self.remove_review_entry(key),
            Action::Setup => {
                self.review = false;
                self.details = true;
            }
            Action::Discard => {
                let queued = self.loadout.pending_keys();
                self.drafts
                    .retain(|k, edit| self.loadout.pending.get(k) != Some(edit));
                self.loadout.pending.clear();
                self.loadout.effects.clear();
                self.history.clear();
                if queued.contains(self.loadout.active()) {
                    self.view_weapon(self.loadout.current);
                }
                self.review = false;
            }
            Action::Install(receipt) => {
                let notice = match self.loadout.apply(receipt.crosshairs && self.preserve) {
                    Ok(_) => {
                        self.loadout.pending.clear();
                        self.loadout.effects.clear();
                        self.history.clear();
                        self.rebind(ctx, self.loadout.tf.clone());
                        ReviewNotice::Installed(receipt)
                    }
                    Err(e) => ReviewNotice::Failed(e),
                };
                ctx.data_mut(|d| d.insert_temp(notice_id, notice));
                self.review = true;
                ctx.request_repaint();
            }
        }
    }

    pub(super) fn review_dialog(&mut self, ctx: &Context) {
        let notice_id = Id::new("review_install_notice");
        if !self.review {
            ctx.data_mut(|d| d.remove::<ReviewNotice>(notice_id));
            return;
        }
        let notice = ctx.data_mut(|d| d.get_temp::<ReviewNotice>(notice_id));
        let modal = Modal::new(Id::new("review_install"))
            .frame(
                Frame::window(&ctx.style())
                    .corner_radius(14)
                    .inner_margin(20),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 8.;
                ui.set_width((ctx.screen_rect().width() - 78.).clamp(460., 640.));
                match notice {
                    Some(ReviewNotice::Installed(receipt)) => {
                        self.review_success(ui, receipt, notice_id);
                        None
                    }
                    Some(ReviewNotice::Failed(ref error)) => self.review_panel(ui, Some(error)),
                    None => self.review_panel(ui, None),
                }
            });
        if modal.should_close() {
            self.review = false;
        }
        if let Some(action) = modal.inner {
            self.review_action(ctx, action, notice_id);
        }
        if !self.review {
            ctx.data_mut(|d| d.remove::<ReviewNotice>(notice_id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_row_resets_active_edit_and_keeps_unrelated_draft() {
        let ctx = Context::default();
        theme::style(&ctx);
        let mut editor = Studio::at(&ctx, None);
        let active = editor.loadout.active();
        let other = WEAPONS[1].script;
        let mut queued = editor.edit();
        queued.settings.tint = Tint::Ink([3, 5, 8]);
        editor.loadout.stage(active, queued);
        editor.reset_weapon(editor.loadout.current);
        editor.drafts.insert(active, queued);
        editor.drafts.insert(other, queued);
        editor.review = true;
        editor.remove_review_entry(active);
        assert!(editor.loadout.pending_keys().is_empty());
        assert!(!editor.drafts.contains_key(active));
        assert_ne!(editor.edit(), queued);
        assert_eq!(editor.drafts.get(other), Some(&queued));
        assert!(!editor.review);
    }

    #[test]
    fn removing_an_effect_or_discarding_the_queue_preserves_a_newer_crosshair_draft() {
        let ctx = Context::default();
        theme::style(&ctx);
        let mut editor = Studio::at(&ctx, None);
        let key = effects::WEAPONS[0];
        let index = WEAPONS.iter().position(|w| w.script == key).unwrap();
        editor.choose_weapon(index);
        let queued = editor.edit();
        editor.loadout.effects.insert(key, "mvm_shield_impact");
        let mut draft = queued;
        draft.settings.scale = 55;
        editor.drafts.insert(key, draft);
        editor.remove_review_entry(key);
        assert!(editor.loadout.pending_keys().is_empty());
        assert_eq!(editor.edit(), draft);
        editor.loadout.stage(key, queued);
        editor.review_action(&ctx, Action::Discard, Id::new("discard"));
        assert_eq!(editor.drafts[&key], draft);
        assert_eq!(editor.edit(), draft);
        assert!(editor.loadout.pending_keys().is_empty());
    }

    #[test]
    fn review_groups_and_install_controls_fit_small_window() {
        let ctx = Context::default();
        theme::style(&ctx);
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(900., 610.));
        let mut editor = Studio::at(&ctx, None);
        editor.review = true;
        editor.preserve = true;
        editor.loadout.cfg.scale = 46;
        let queued = editor.edit();
        let active = editor.loadout.active();
        editor.loadout.stage(active, queued);
        // Model another existing crosshair that needs scale preservation.
        let other = WEAPONS[1].script;
        let sample = editor.loadout.sample;
        editor
            .loadout
            .scan
            .assignments
            .insert(other.to_string(), sample);
        assert_eq!(
            Plan::new(&editor.loadout, true).extra,
            BTreeSet::from([other])
        );
        assert!(Plan::new(&editor.loadout, false).extra.is_empty());
        for dark in [false, true] {
            theme::theme(&ctx, dark);
            let mut draw = || {
                ctx.run(
                    RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    },
                    |ctx| editor.review_dialog(ctx),
                )
            };
            for _ in 0..3 {
                let _ = draw();
            }
            let output = draw();
            for caption in [
                "Close   Esc",
                "Queued   ·   1",
                "Keep current size   ·   1",
                "Remove",
                "Copy console settings",
                "Discard all",
                "Locate TF2",
            ] {
                assert!(
                    output.shapes.iter().any(|s| match &s.shape {
                        Shape::Text(t) if t.galley.text() == caption => {
                            let r = Rect::from_min_size(t.pos, t.galley.size());
                            s.clip_rect.contains_rect(r) && screen.contains_rect(r)
                        }
                        _ => false,
                    }),
                    "Clipped review control: {caption}"
                );
            }
        }
    }
}
