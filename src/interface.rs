use super::*;

impl Studio {
    pub(super) fn resolve_tf(path: &Path) -> Option<PathBuf> {
        let parent = path.parent().unwrap_or(path);
        [
            path.to_path_buf(),
            path.join("tf"),
            parent.to_path_buf(),
            parent.parent().unwrap_or(parent).to_path_buf(),
        ]
        .into_iter()
        .find(|dir| {
            dir.join("gameinfo.txt").is_file()
                && (dir.join("tf2_misc_dir.vpk").exists() || dir.join("custom").is_dir())
        })
    }
    pub(super) fn thumbnail(ctx: &Context, src: &Source) -> TextureHandle {
        Self::tinted_thumbnail(ctx, src, Tint::Original)
    }
    fn tinted_thumbnail(ctx: &Context, src: &Source, tint: Tint) -> TextureHandle {
        let n = src.width.max(src.height).min(96);
        let p = raster::bake(
            &src.pixels,
            src.width,
            src.height,
            n,
            n,
            tint,
            Filter::Smooth,
        );
        ctx.load_texture(
            "thumbnail",
            ColorImage::from_rgba_unmultiplied([n as usize; 2], &p),
            TextureOptions::LINEAR,
        )
    }
    pub(super) fn src(&self) -> &Source {
        &self.loadout.scan.library[self.id]
    }
    fn weapon_thumbnail(&mut self, ctx: &Context, key: &'static str, edit: Edit) -> TextureId {
        if edit.settings.tint == Tint::Original {
            return self.thumbs[edit.id].id();
        }
        if let Some((previous, tex)) = self.weapon_thumbs.get(key) {
            if previous.id == edit.id && previous.settings.tint == edit.settings.tint {
                return tex.id();
            }
        }
        let tex =
            Self::tinted_thumbnail(ctx, &self.loadout.scan.library[edit.id], edit.settings.tint);
        let id = tex.id();
        self.weapon_thumbs.insert(key, (edit, tex));
        id
    }
    pub(super) fn edit(&self) -> Edit {
        Edit {
            id: self.id,
            settings: self.settings(),
        }
    }
    pub(super) fn choose_source(&mut self, id: usize) {
        self.id = id;
        if self.src().width.max(self.src().height) > 2048
            || self.src().kind != defaults::Kind::Static
        {
            self.native = false;
        }
        self.motion.frame = 0;
        self.base = self.src().width.max(self.src().height).clamp(8, 256);
        self.mode = 0;
        self.filter = self.src().preferred.tab();
        self.dirty = true;
        self.auto = true;
    }
    pub(super) fn choose_weapon(&mut self, i: usize) {
        self.loadout.current = i;
        self.motion.frame = 0;
        let e = self.loadout.get(self.loadout.active()).unwrap_or(Edit {
            id: self.loadout.sample,
            settings: Settings {
                native: false,
                base: 64,
                auto: true,
                scale: 46,
                tint: Tint::Original,
                filter: Filter::Crisp,
            },
        });
        self.native = e.settings.native;
        self.auto = e.settings.auto;
        self.id = e.id;
        self.base = e.settings.base;
        self.scale = e.settings.scale;
        self.filter = e.settings.filter.tab();
        self.mode = match e.settings.tint {
            Tint::Original => 0,
            Tint::Ink(rgb) => {
                self.rgb = rgb;
                1
            }
            Tint::Solid(rgb) => {
                self.rgb = rgb;
                2
            }
        };
        self.dirty = true;
    }
    pub(super) fn replace(&mut self, ctx: &Context, tf: Option<PathBuf>) {
        self.loadout = Loadout::from(tf);
        self.history.clear();
        self.slots = [false; 4];
        self.extra = false;
        self.gallery = false;
        self.collection = 1;
        self.search.clear();
        self.thumbs.clear();
        self.weapon_thumbs.clear();
        self.complete_thumbs(ctx);
        self.choose_weapon(0);
        self.review = false;
        self.refresh(ctx);
    }
    pub(super) fn complete_thumbs(&mut self, ctx: &Context) {
        for item in &self.loadout.scan.library[self.thumbs.len()..] {
            self.thumbs.push(Self::thumbnail(ctx, item));
        }
    }
    pub(super) fn remember(&mut self) {
        if self.history.len() >= 64 {
            self.history.remove(0);
        }
        self.history
            .push((self.loadout.pending.clone(), self.loadout.effects.clone()));
    }
    pub(super) fn finish_action(&mut self) {
        if self
            .history
            .last()
            .is_some_and(|(p, e)| *p == self.loadout.pending && *e == self.loadout.effects)
        {
            self.history.pop();
        }
    }
    pub(super) fn assign(&mut self) {
        self.remember();
        self.loadout.all(self.edit(), self.only_class, self.slots);
        self.finish_action();
    }
    pub(super) fn undo(&mut self) {
        if let Some((pending, effects)) = self.history.pop() {
            let key = self.loadout.active();
            let revert = self.loadout.pending.get(key) != pending.get(key)
                && self.loadout.pending.get(key) == Some(&self.edit());
            self.loadout.pending = pending;
            self.loadout.effects = effects;
            if revert {
                self.choose_weapon(self.loadout.current);
            }
        }
    }
    fn header(&mut self, ctx: &Context) {
        TopBottomPanel::top("bar")
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(20, 12)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(28., 32.), Sense::hover());
                    for d in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
                        ui.painter().line_segment(
                            [r.center() + d * 6., r.center() + d * 13.],
                            Stroke::new(3_f32, ACCENT),
                        );
                    }
                    ui.painter().circle_filled(r.center(), 2., ACCENT);
                    ui.label(RichText::new("Reticle").size(23.).strong());
                    ui.add_space(9.);
                    ui.separator();
                    ui.add_space(5.);
                    if self.loadout.tf.is_some() {
                        let (dot, _) = ui.allocate_exact_size(vec2(8., 12.), Sense::hover());
                        ui.painter().circle_filled(dot.center(), 3.5, ACCENT);
                        if ui
                            .button("TF2 setup")
                            .on_hover_text("Check folders, rescan or undo the last install")
                            .clicked()
                        {
                            self.details = true;
                        }
                    } else if ui.button("Locate TF2").clicked() {
                        self.details = true;
                    }
                    if ui.available_width() > 710. {
                        ui.label(label(format!(
                            "{} custom   /   {} stock",
                            self.loadout.scan.assignments.len(),
                            self.loadout
                                .stock
                                .weapons
                                .keys()
                                .filter(|&&key| !self.loadout.scan.assignments.contains_key(key))
                                .count()
                        )));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button("Additional settings")
                            .on_hover_text("Change explosion effects")
                            .clicked()
                        {
                            self.open_extra();
                        }
                        ui.separator();
                        self.file_buttons(ui, false);
                    });
                });
            });
    }
    pub(super) fn file_buttons(&mut self, ui: &mut Ui, compact: bool) {
        if ui
            .button("Export")
            .on_hover_text("Save the preview as a PNG, VTF, VMT and script block")
            .clicked()
        {
            self.refresh(ui.ctx());
            self.export();
        }
        if ui
            .button(if compact {
                "Import"
            } else {
                "Import PNG / VTF"
            })
            .clicked()
        {
            self.open();
        }
    }
    fn class_picker(&mut self, ui: &mut Ui, compact: bool) {
        let old = WEAPONS[self.loadout.current].class;
        let mut class = old;
        if compact || ui.available_width() < 682. {
            ui.horizontal(|ui| {
                ui.label(label("Class"));
                ComboBox::from_id_salt("class")
                    .width(ui.available_width())
                    .selected_text(CLASSES[class])
                    .show_ui(ui, |ui| {
                        for (i, c) in CLASSES.iter().enumerate() {
                            ui.selectable_value(&mut class, i, *c);
                        }
                    });
            });
        } else {
            let item = (ui.available_width() - 8. * 3.) / 9.;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                for (i, c) in CLASSES.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(vec2(item, 36.), Sense::click());
                    if resp.clicked() {
                        class = i;
                    }
                    let active = class == i;
                    if active || resp.hovered() {
                        ui.painter().rect_filled(
                            r,
                            5,
                            if active {
                                Color32::from_rgb(35, 63, 54)
                            } else {
                                WELL
                            },
                        );
                    }
                    ui.painter().text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        *c,
                        FontId::proportional(14.),
                        if active { ACCENT } else { TEXT },
                    );
                    if active {
                        ui.painter().hline(
                            r.x_range().shrink(4.),
                            r.bottom() - 1.,
                            Stroke::new(2_f32, ACCENT),
                        );
                    }
                }
            });
        }
        if old != class {
            self.choose_weapon(WEAPONS.iter().position(|w| w.class == class).unwrap());
            self.refresh(ui.ctx());
        }
    }
    pub(super) fn loadout_picker(&mut self, ui: &mut Ui) {
        self.class_picker(ui, true);
        let mut i = self.loadout.current;
        let class = WEAPONS[i].class;
        ui.horizontal(|ui| {
            ui.label(label("Weapon"));
            ComboBox::from_id_salt("weapon")
                .width(ui.available_width())
                .height(380.)
                .truncate()
                .selected_text(WEAPONS[i].name)
                .show_ui(ui, |ui| {
                    let mut slot = "";
                    ui.spacing_mut().item_spacing.y = 2.;
                    for (j, w) in WEAPONS.iter().enumerate().filter(|(_, w)| w.class == class) {
                        if slot != w.slot {
                            slot = w.slot;
                            ui.label(label(slot));
                        }
                        ui.selectable_value(&mut i, j, w.name)
                            .on_hover_text(w.script);
                    }
                });
        });
        if i != self.loadout.current {
            self.choose_weapon(i);
        }
        self.scene.selector(ui);
    }
    fn weapon_columns(&mut self, ui: &mut Ui, class: usize) {
        let slots: Vec<_> = ["Primary", "Secondary", "Melee", "Utility"]
            .into_iter()
            .filter(|s| WEAPONS.iter().any(|w| w.class == class && w.slot == *s))
            .collect();
        let mut selected = None;
        let keys = self.loadout.pending_keys();
        let height = ui.available_height().max(64.);
        ScrollArea::vertical()
            .id_salt(("weapon_list", class))
            .max_height(height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(10., 4.);
                ui.columns(slots.len(), |cols| {
                    for (ui, slot) in cols.iter_mut().zip(slots) {
                        let width = ui.available_width();
                        let count = WEAPONS
                            .iter()
                            .filter(|w| w.class == class && w.slot == slot)
                            .count();
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(slot).size(15.).strong());
                            ui.label(label(count.to_string()));
                        });
                        for (i, w) in WEAPONS
                            .iter()
                            .enumerate()
                            .filter(|(_, w)| w.class == class && w.slot == slot)
                        {
                            let (r, response) =
                                ui.allocate_exact_size(vec2(width, 34.), Sense::click());
                            let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                            let active = i == self.loadout.current;
                            p.rect_filled(
                                r,
                                5,
                                if active {
                                    Color32::from_rgb(35, 63, 54)
                                } else if response.hovered() {
                                    WELL
                                } else {
                                    PANEL
                                },
                            );
                            if active {
                                p.rect_stroke(r, 5, Stroke::new(1_f32, ACCENT), StrokeKind::Inside);
                            }
                            let mut title = "Unassigned";
                            if let Some(e) = self.loadout.get(w.script) {
                                if width >= 190. {
                                    p.image(
                                        self.weapon_thumbnail(ui.ctx(), w.script, e),
                                        Rect::from_center_size(
                                            r.left_center() + vec2(20., 0.),
                                            Vec2::splat(29.),
                                        ),
                                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                        Color32::WHITE,
                                    );
                                }
                                title = &self.loadout.scan.library[e.id].title;
                            }
                            let start = if width >= 190. { 39. } else { 9. };
                            let fg = if active { ACCENT } else { TEXT };
                            let galley = p.layout(
                                w.name.to_string(),
                                FontId::proportional(if width >= 190. { 14. } else { 13. }),
                                fg,
                                width - start - 14.,
                            );
                            p.galley(
                                r.left_center() + vec2(start, -galley.size().y * 0.5),
                                galley,
                                fg,
                            );
                            if keys.contains(w.script) {
                                p.circle_filled(r.right_center() - vec2(10., 0.), 3., ACCENT);
                            }
                            let mut info = format!("{} · {}\n{}", w.name, title, w.script);
                            if !w.shared_names().is_empty() {
                                info.push_str(&format!("\nAlso affects {}", w.shared_names()));
                            }
                            if response.on_hover_text(info).clicked() {
                                selected = Some(i);
                            }
                        }
                    }
                });
            });
        if let Some(i) = selected {
            self.choose_weapon(i);
            ui.ctx().request_repaint();
        }
    }
    fn normal(&mut self, ctx: &Context) {
        self.header(ctx);
        if self.message.is_some() {
            TopBottomPanel::bottom("notice")
                .frame(Frame::new().fill(WELL).inner_margin(9))
                .show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| self.notice(ui));
                });
        }
        SidePanel::right("edit")
            .exact_width(348.)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(18, 14)),
            )
            .show(ctx, |ui| self.draw_panel(ui));
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(BG)
                    .inner_margin(Margin::symmetric(20, 14)),
            )
            .show(ctx, |ui| {
                self.class_picker(ui, false);
                let w = WEAPONS[self.loadout.current];
                let width = ui.available_width();
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(w.name)
                            .size(if width < 558. { 16. } else { 20. })
                            .strong(),
                    );
                    if width > 630. {
                        ui.label(label(w.slot));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Fullscreen   F").clicked() {
                            self.set_full(ctx, true);
                        }
                        ui.separator();
                        for (i, z) in [(2, "8×"), (1, "4×"), (0, "1×")] {
                            ui.selectable_value(&mut self.zoom, i, z);
                        }
                    });
                });
                let reserve = if ui.available_height() > 550. {
                    246.
                } else {
                    194.
                };
                let h = (width * 9. / 16.)
                    .min(ui.available_height() - reserve)
                    .max(108.);
                let (r, response) = ui.allocate_exact_size(vec2(width, h), Sense::click());
                self.preview(ctx, ui.painter(), r, false);
                if response.double_clicked() {
                    self.set_full(ctx, true);
                }
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2((width * 0.56).min(375.), 28.),
                        Layout::top_down(Align::Min),
                        |ui| {
                            self.scene.selector(ui);
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if width > 660. {
                            ui.label(label("Hold Space for original color"));
                            ui.separator();
                        }
                        let (w, h) = self.result.visible;
                        ui.label(label(format!("{w} × {h} px")))
                            .on_hover_text("Visible crosshair at 1×");
                    });
                });
                ui.separator();
                self.weapon_columns(ui, w.class);
            });
    }
    pub(super) fn notice(&mut self, ui: &mut Ui) {
        if let Some((s, bad)) = &self.message {
            ui.colored_label(if *bad { Color32::LIGHT_RED } else { ACCENT }, s);
            if ui.small_button("Dismiss").clicked() {
                self.message = None;
            }
        }
    }
    fn full_view(&mut self, ctx: &Context) {
        let overlay = ctx.screen_rect().right() - 359.;
        let scroll = ctx.input(|i| i.raw_scroll_delta.y);
        if scroll != 0.
            && !self.gallery
            && self.src().kind == defaults::Kind::Static
            && !self.review
            && !self.details
            && !self.extra
            && !ctx.memory(|m| m.any_popup_open())
            && (!self.panel || ctx.pointer_hover_pos().is_some_and(|p| p.x < overlay))
        {
            self.scale = (self.scale as i32 + scroll.signum() as i32).clamp(8, 96) as u32;
        }
        self.refresh(ctx);
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            self.preview(ctx, ui.painter(), ui.max_rect(), true);
        });
        if self.panel {
            Area::new(Id::new("tools"))
                .anchor(Align2::RIGHT_TOP, vec2(-12., 12.))
                .movable(false)
                .order(Order::Middle)
                .show(ctx, |ui| {
                    Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(23, 27, 32, 243))
                        .stroke(Stroke::new(1_f32, LINE))
                        .corner_radius(10)
                        .inner_margin(14)
                        .show(ui, |ui| {
                            ui.set_width(312.);
                            ui.set_max_height((ctx.screen_rect().height() - 56.).max(200.));
                            if self.message.is_some() {
                                self.notice(ui);
                            }
                            self.draw_panel(ui);
                        });
                });
        } else if !self.review && !self.details && !self.extra {
            ctx.set_cursor_icon(CursorIcon::None);
        }
    }
    fn stock_controls(&mut self, ui: &mut Ui) {
        if self.loadout.stock.ids.is_empty() {
            return;
        }
        // The stock map is keyed by script, so shared weapons are counted once.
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
            })
            .collect();
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Stock scale");
            ui.add_sized([48., 28.], DragValue::new(&mut self.stock_scale).range(8..=96));
            ui.label(label(format!("{} eligible", keys.len())));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let hint = "Use each weapon's own TF2 crosshair. Skip weapons with an installed script, assignment or pending crosshair change.";
                if ui.add_enabled(!keys.is_empty(), Button::new("Queue for unassigned weapons"))
                    .on_hover_text(hint)
                    .on_disabled_hover_text(hint)
                    .clicked()
                {
                    let before = self.loadout.pending.len();
                    self.remember();
                    for key in keys {
                        if let Some(edit) = self.loadout.stock_edit(key, self.stock_scale) {
                            self.loadout.stage(key, edit);
                        }
                    }
                    self.finish_action();
                    if self.loadout.pending.len() > before {
                        self.choose_weapon(self.loadout.current);
                        self.details = false;
                        self.review = true;
                    }
                }
            });
        });
    }

    fn dialogs(&mut self, ctx: &Context) {
        if self.details {
            let mut open = true;
            Window::new("TF2 setup").open(&mut open).collapsible(false).resizable(false).default_width(470.).anchor(Align2::CENTER_CENTER,Vec2::ZERO).show(ctx,|ui|{
                ui.set_width(465.);
                let path=self.loadout.tf.as_ref().map(|p|p.display().to_string()).unwrap_or("TF2 not detected".into());
                ui.label(path);
                let cfg=&self.loadout.cfg;
                ui.label(label(format!("Saved scale {}   /   RGB {} {} {}   /   {} loaded scripts",cfg.scale,cfg.rgb[0],cfg.rgb[1],cfg.rgb[2],self.loadout.scan.scripts.len())));
                if !cfg.file.is_empty(){ui.colored_label(Color32::LIGHT_YELLOW,"A global crosshair file may override weapon assignments.");}
                if !self.loadout.pending_keys().is_empty(){ui.label("Install or discard pending edits before rescanning.");}
                ui.add_enabled_ui(self.loadout.pending_keys().is_empty(),|ui|{
                    ui.horizontal(|ui|{
                        if ui.button("Choose TF2 folder").clicked(){
                            if let Some(dir)=rfd::FileDialog::new().pick_folder(){
                                if let Some(tf)=Self::resolve_tf(&dir){self.replace(ctx,Some(tf));self.message=None;}
                                else{self.message=Some(("Choose Team Fortress 2 or its tf folder.".into(),true));}
                            }
                        }
                        if ui.button("Rescan").clicked(){self.replace(ctx,self.loadout.tf.clone());}
                        let undo=self.loadout.tf.as_deref().is_some_and(install::can_restore);
                        if ui.add_enabled(undo,Button::new("Undo last install")).clicked() && confirm("Restore the previous Reticle pack? Close TF2 first. Your other packs will stay in place.") {
                            match install::restore(self.loadout.tf.as_deref().unwrap()){
                                Ok(msg)=>{self.replace(ctx,self.loadout.tf.clone());self.message=Some((msg,false));self.details=false;}
                                Err(e)=>self.message=Some((e,true))
                            }
                        }
                    });
                });
                self.stock_controls(ui);
                ui.separator();
                ui.label("Use these TF2 console settings for weapon size and color. The editor leaves your config unchanged.");
                ui.monospace(config::console());
                if ui.button("Copy console settings").clicked(){ctx.copy_text(config::console().into());}
                if !self.loadout.scan.warnings.is_empty(){
                    ScrollArea::vertical().max_height(150.).show(ui,|ui|{
                        for item in &self.loadout.scan.warnings {ui.colored_label(Color32::LIGHT_YELLOW,item);}
                    });
                }
            });
            self.details &= open;
        }
        self.review_dialog(ctx);
        self.explosion_dialog(ctx);
        self.gallery_dialog(ctx);
    }
    pub(super) fn show(&mut self, ctx: &Context) {
        if ctx.input(|i| i.viewport().close_requested())
            && !self.quit_pending
            && !self.loadout.pending_keys().is_empty()
        {
            self.quit_pending = confirm("Close Reticle and discard the pending edits?");
            if !self.quit_pending {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
        }
        if !self.gallery && !ctx.wants_keyboard_input() && !ctx.memory(|m| m.any_popup_open()) {
            if ctx.input(|i| i.key_pressed(Key::F) || i.key_pressed(Key::F11)) {
                self.set_full(ctx, !self.full);
            }
            if ctx.input(|i| i.key_pressed(Key::H)) && self.full {
                self.panel = !self.panel;
            }
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                if self.review || self.details || self.extra {
                    self.extra = false;
                    self.review = false;
                    self.details = false;
                } else if self.full {
                    self.set_full(ctx, false);
                }
            }
        }
        if let Some(path) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
        {
            self.load(&path);
            self.panel = true;
        }
        self.complete_thumbs(ctx);
        if self.full {
            self.full_view(ctx);
        } else {
            self.normal(ctx);
        }
        self.dialogs(ctx);
    }
}
pub(super) fn confirm(prompt: &str) -> bool {
    rfd::MessageDialog::new()
        .set_title("Reticle")
        .set_description(prompt)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        == rfd::MessageDialogResult::Yes
}
