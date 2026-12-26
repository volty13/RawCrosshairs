use super::*;
use crate::icons::{icon, Icon};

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
    pub(super) fn weapon_thumbnail(
        &mut self,
        ctx: &Context,
        key: &'static str,
        edit: Edit,
    ) -> TextureId {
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
        let name = self.src().title.clone();
        if self.prefs.recent.first() != Some(&name) {
            self.prefs.remember(&name);
            self.save_prefs();
        }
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

    fn save_prefs(&mut self) {
        if let Err(e) = self.prefs.save() {
            self.message = Some((e, true));
        }
    }
    pub(super) fn toggle_star(&mut self, id: usize) {
        let key = self.loadout.scan.library[id].title.clone();
        if !self.prefs.favorites.remove(&key) {
            self.prefs.favorites.insert(key);
        }
        self.save_prefs();
    }
    pub(super) fn collection_ids(&self, i: usize) -> Vec<usize> {
        let art = &self.loadout.scan.library;
        match i {
            5 => art
                .iter()
                .enumerate()
                .filter(|(_, s)| self.prefs.favorites.contains(&s.title))
                .map(|(i, _)| i)
                .collect(),
            6 => self
                .prefs
                .recent
                .iter()
                .filter_map(|s| art.iter().position(|a| &a.title == s))
                .collect(),
            _ => self.loadout.ids(i),
        }
    }
    pub(super) fn browse(&mut self) {
        self.search.clear();
        // Always start in the full library so search can find another collection.
        self.collection = 0;
        self.panel = true;
        self.gallery = true;
    }
    fn assigned(&self, key: &str) -> Edit {
        self.loadout.get(key).unwrap_or(Edit {
            id: self.loadout.sample,
            settings: Settings {
                native: false,
                base: 64,
                auto: true,
                scale: 46,
                tint: Tint::Original,
                filter: Filter::Crisp,
            },
        })
    }
    fn save_draft(&mut self) {
        let key = self.loadout.active();
        let change = self.edit();
        if change == self.assigned(key) {
            self.drafts.remove(key);
        } else {
            self.drafts.insert(key, change);
        }
    }
    pub(super) fn reset_weapon(&mut self, i: usize) {
        self.drafts.remove(WEAPONS[i].script);
        self.view_weapon(i);
    }
    pub(super) fn choose_weapon(&mut self, i: usize) {
        self.save_draft();
        self.view_weapon(i);
    }
    pub(super) fn view_weapon(&mut self, i: usize) {
        if self.loadout.current != i {
            self.slots = [false; 4];
        }
        self.loadout.current = i;
        self.last_weapon[WEAPONS[i].class] = i;
        self.motion.frame = 0;
        let key = self.loadout.active();
        let e = self
            .drafts
            .get(key)
            .copied()
            .unwrap_or_else(|| self.assigned(key));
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
        self.hex = self.rgb_code();
        self.dirty = true;
    }

    fn map_source(old: &Loadout, new: &mut Loadout, idx: usize) -> usize {
        let src = &old.scan.library[idx];
        if let Some(i) = new.scan.library.iter().position(|other| {
            src.title == other.title
                && src.width == other.width
                && src.height == other.height
                && src.origin == other.origin
                && src.point == other.point
                && src.kind == other.kind
                && src.pixels == other.pixels
        }) {
            return i;
        }
        let i = new.scan.library.len();
        new.scan.library.push(src.clone());
        i
    }
    // Remap source IDs when switching from offline editing to the actual game,
    // or when rereading a pack after installation. No queue action writes to TF2.
    pub(super) fn rebind(&mut self, ctx: &Context, tf: Option<PathBuf>) {
        let mut next = Loadout::from(tf);
        let current = self.loadout.current;
        let mut remap = BTreeMap::new();
        let mut new_id = |id| {
            *remap
                .entry(id)
                .or_insert_with(|| Self::map_source(&self.loadout, &mut next, id))
        };
        for id in self.loadout.ids(3) {
            new_id(id);
        }
        let mut pending = self.loadout.pending.clone();
        for e in self.drafts.values_mut().chain(pending.values_mut()) {
            e.id = new_id(e.id);
        }
        for (prior, _, drafts) in &mut self.history {
            for edit in prior.values_mut().chain(drafts.values_mut()) {
                edit.id = new_id(edit.id);
            }
        }
        next.pending = pending;
        next.effects = self.loadout.effects.clone();
        self.loadout = next;
        self.slots = [false; 4];
        self.extra = false;
        self.gallery = false;
        self.collection = 0;
        self.search.clear();
        self.thumbs.clear();
        self.weapon_thumbs.clear();
        self.complete_thumbs(ctx);
        self.view_weapon(current);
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
        self.history.push((
            self.loadout.pending.clone(),
            self.loadout.effects.clone(),
            self.drafts.clone(),
        ));
    }
    pub(super) fn finish_action(&mut self) {
        if self
            .history
            .last()
            .is_some_and(|(p, e, _)| *p == self.loadout.pending && *e == self.loadout.effects)
        {
            self.history.pop();
        }
    }
    pub(super) fn assign(&mut self) {
        if self.result.visible.0 == 0 && self.src().kind != defaults::Kind::Hidden {
            return;
        }
        self.save_draft();
        let targets = self.loadout.targets(self.only_class, self.slots);
        if targets.is_empty() {
            return;
        }
        self.remember();
        self.loadout.all(self.edit(), self.only_class, self.slots);
        self.slots = [false; 4];
        // A repeated bulk assignment must leave newer, unapplied work intact.
        if let Some((before, _, _)) = self.history.last() {
            for &key in &targets {
                if before.get(key) != self.loadout.pending.get(key) {
                    self.drafts.remove(key);
                }
            }
        }
        self.finish_action();
        self.save_draft();
        let number = targets
            .iter()
            .filter(|&&key| self.loadout.pending.contains_key(key))
            .count();
        let message = match number {
            0 => "Already assigned".into(),
            1 => "1 weapon queued".into(),
            n => format!("{n} weapons queued"),
        };
        self.saved_mark = Some((message, std::time::Instant::now()));
    }
    pub(super) fn undo(&mut self) {
        if let Some((pending, effects, drafts)) = self.history.pop() {
            let mut active = false;
            for &key in self.loadout.pending.keys().chain(pending.keys()) {
                if self.loadout.pending.get(key) != pending.get(key)
                    && !self.drafts.contains_key(key)
                {
                    if let Some(&e) = drafts.get(key) {
                        self.drafts.insert(key, e);
                    }
                    active |= key == self.loadout.active();
                }
            }
            self.loadout.pending = pending;
            self.loadout.effects = effects;
            if active {
                self.view_weapon(self.loadout.current);
            }
            self.saved_mark = Some(("Undone".into(), std::time::Instant::now()));
        }
    }
    pub(super) fn flip_theme(&mut self, ctx: &Context) {
        self.prefs.dark = !self.prefs.dark;
        theme(ctx, self.prefs.dark);
        self.save_prefs();
    }
    pub(super) fn review_button(&mut self, ui: &mut Ui, width: f32) {
        let n = self.loadout.pending_keys().len();
        let text = if n == 0 {
            "Review loadout".to_string()
        } else {
            format!("Review & install   ·   {n}")
        };
        if button(ui, &text, Some(Icon::Layers), width, n > 0)
            .on_hover_text("Review the current loadout and install queued changes")
            .clicked()
        {
            self.review = true;
        }
    }
    pub(super) fn file_buttons(&mut self, ui: &mut Ui, compact: bool) {
        if button(
            ui,
            "Import",
            Some(Icon::Import),
            if compact { 87. } else { 92. },
            false,
        )
        .on_hover_text("Import a PNG or VTF   ·   Ctrl+O")
        .clicked()
        {
            self.open();
        }
        if button(
            ui,
            "Export",
            Some(Icon::Export),
            if compact { 87. } else { 92. },
            false,
        )
        .on_hover_text("Export the selected sprite, PNG, material and script block")
        .clicked()
        {
            self.refresh(ui.ctx());
            self.export();
        }
    }
    pub(super) fn preferences_buttons(&mut self, ui: &mut Ui) {
        let setup = if self.loadout.tf.is_some() {
            "TF2 setup  ·  Game folder, stock scale and backups"
        } else {
            "Locate TF2  ·  Choose your game folder"
        };
        if small_icon(ui, Icon::Settings, setup, self.details).clicked() {
            self.details = true;
        }
        let (glyph, hint) = if self.prefs.dark {
            (Icon::Sun, "Switch to light theme")
        } else {
            (Icon::Moon, "Switch to dark theme")
        };
        if small_icon(ui, glyph, hint, false).clicked() {
            self.flip_theme(ui.ctx());
        }
    }

    fn header(&mut self, ctx: &Context) {
        let width = ctx.screen_rect().width();
        let short = ctx.screen_rect().height() < 735.;
        let compact = width < 1040.;
        let margin = if compact { 14 } else { 22 };
        let chrome = ctx.style().visuals.window_fill;
        TopBottomPanel::top("bar")
            .frame(
                Frame::new()
                    .fill(chrome)
                    .inner_margin(Margin::symmetric(margin, 0)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = vec2(8., 0.);
                let h = if short { 53. } else { 62. };
                ui.horizontal(|ui| {
                    ui.set_height(h);
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(33.), Sense::hover());
                    Image::new(&self.artwork.logo).paint_at(ui, r);
                    ui.label(title("RawCrosshairs", if compact { 19. } else { 22. }));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.preferences_buttons(ui);
                        ui.add_space(3.);
                        self.review_button(
                            ui,
                            if self.loadout.pending_keys().is_empty() {
                                154.
                            } else {
                                184.
                            },
                        );

                        if button(
                            ui,
                            if compact {
                                "Effects"
                            } else {
                                "Explosion effects"
                            },
                            Some(Icon::Sliders),
                            if compact { 92. } else { 158. },
                            false,
                        )
                        .clicked()
                        {
                            self.open_extra();
                        }
                        if !compact {
                            ui.add_space(3.);
                        }
                        // Right-to-left order keeps Import before Export.
                        if button(
                            ui,
                            "Export",
                            Some(Icon::Export),
                            if compact { 84. } else { 91. },
                            false,
                        )
                        .on_hover_text("Export sprite and material")
                        .clicked()
                        {
                            self.refresh(ctx);
                            self.export();
                        }
                        if button(
                            ui,
                            "Import",
                            Some(Icon::Import),
                            if compact { 84. } else { 91. },
                            false,
                        )
                        .on_hover_text("Open PNG or VTF   ·   Ctrl+O")
                        .clicked()
                        {
                            self.open();
                        }
                    });
                });
                rule(ui);
                let h = if short { 40. } else { 49. };
                let class = WEAPONS[self.loadout.current].class;
                let w = ui.available_width() / 9.;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.;
                    for (i, c) in CLASSES.iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
                        let marked = WEAPONS.iter().any(|a| {
                            a.class == i
                                && (self.loadout.pending.contains_key(a.script)
                                    || self.loadout.effects.contains_key(a.script))
                        });
                        let active = class == i;
                        if resp.hovered() || active {
                            ui.painter().rect_filled(
                                r.shrink2(vec2(2., 5.)),
                                7,
                                if active { tinted(ui) } else { soft(ui) },
                            );
                        }
                        let color = if active { accent(ui) } else { ink(ui) };
                        let font = bold(if compact { 13. } else { 14.5 });
                        let galley = ui.painter().layout_no_wrap(c.to_string(), font, color);
                        let side = if compact { 22. } else { 27. };
                        let gap = if compact { 3. } else { 6. };
                        let x = r.center().x - (galley.size().x + gap + side) / 2.;
                        let badge = Rect::from_center_size(
                            pos2(x + side * 0.5, r.center().y),
                            Vec2::splat(side),
                        );
                        Image::new(&self.artwork.badges[i]).paint_at(ui, badge);
                        ui.painter().galley(
                            pos2(x + side + gap, r.center().y - galley.size().y * 0.5 - 0.5),
                            galley,
                            color,
                        );
                        if marked {
                            ui.painter().circle_filled(
                                r.right_top() + vec2(-9., 10.),
                                3.,
                                accent(ui),
                            );
                        }
                        if resp
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(format!("{c}   ·   {}", i + 1))
                            .clicked()
                            && !active
                        {
                            self.choose_weapon(self.last_weapon[i]);
                            self.refresh(ctx);
                        }
                    }
                });
            });
    }

    pub(super) fn loadout_picker(&mut self, ui: &mut Ui) {
        let weapon = WEAPONS[self.loadout.current];
        let mut class = weapon.class;
        let mut index = self.loadout.current;
        let available = ui.available_width();
        ui.horizontal(|ui| {
            ui.add(Image::new(&self.artwork.badges[class]).fit_to_exact_size(Vec2::splat(22.)));
            ComboBox::from_id_salt("class")
                .width(available * 0.32)
                .selected_text(CLASSES[class])
                .show_ui(ui, |ui| {
                    for (i, name) in CLASSES.iter().enumerate() {
                        ui.selectable_value(&mut class, i, *name);
                    }
                });
            if class != weapon.class {
                index = self.last_weapon[class];
            }
            ComboBox::from_id_salt("weapon")
                .width(ui.available_width())
                .height(380.)
                .truncate()
                .selected_text(WEAPONS[index].name)
                .show_ui(ui, |ui| {
                    let mut slot = "";
                    ui.spacing_mut().item_spacing.y = 2.;
                    for (j, w) in WEAPONS.iter().enumerate().filter(|(_, w)| w.class == class) {
                        if slot != w.slot {
                            slot = w.slot;
                            ui.label(label(slot));
                        }
                        ui.selectable_value(&mut index, j, w.name)
                            .on_hover_text(w.script);
                    }
                });
        });
        if index != self.loadout.current {
            self.choose_weapon(index);
            self.refresh(ui.ctx());
        }
        self.scene.selector(ui);
    }

    fn weapon_columns(&mut self, ui: &mut Ui, class: usize) {
        let groups = ["Primary", "Secondary", "Melee", "Utility"]
            .into_iter()
            .filter(|slot| WEAPONS.iter().any(|w| w.class == class && w.slot == *slot))
            .collect::<Vec<_>>();
        let mut selected = None;
        let compact = ui.available_width() < 710.;
        let height = ui.available_height();
        let row_h = ((height - 28.) / 4. - 4.).clamp(if compact { 30. } else { 33. }, 46.);
        let pending = self.loadout.pending_keys();
        ScrollArea::vertical()
            .id_salt(("weapon_list", class))
            .auto_shrink([false, true])
            .max_height(height)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(if compact { 7. } else { 11. }, 4.);
                ui.columns(groups.len(), |cols| {
                    for (ui, slot) in cols.iter_mut().zip(groups) {
                        let entries = WEAPONS
                            .iter()
                            .enumerate()
                            .filter(|(_, w)| w.class == class && w.slot == slot);
                        let count = entries.clone().count();
                        ui.horizontal(|ui| {
                            ui.set_height(21.);
                            ui.label(title(slot, 14.));
                            ui.label(label(count.to_string()));
                        });
                        for (i, w) in entries {
                            let key = w.script;
                            let (r, response) = ui.allocate_exact_size(
                                vec2(ui.available_width(), row_h),
                                Sense::click(),
                            );
                            let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                            let current = i == self.loadout.current;
                            let staged = pending.contains(key);
                            let draft = self.drafts.contains_key(key);
                            let color = if current { accent(ui) } else { ink(ui) };
                            p.rect(
                                r,
                                7,
                                if current { tinted(ui) } else { surface(ui) },
                                Stroke::new(
                                    if current { 1.5_f32 } else { 1. },
                                    if current || response.hovered() {
                                        accent(ui)
                                    } else {
                                        line(ui)
                                    },
                                ),
                                StrokeKind::Inside,
                            );
                            let edit = self
                                .drafts
                                .get(key)
                                .copied()
                                .or_else(|| self.loadout.get(key));
                            let mut start = 9.;
                            let mut name = "Unassigned";
                            if let Some(e) = edit {
                                if r.width() > 162. {
                                    let side = (row_h - 9.).min(30.);
                                    let well = Rect::from_center_size(
                                        r.left_center() + vec2(side * 0.5 + 5., 0.),
                                        Vec2::splat(side),
                                    );
                                    p.rect_filled(well, 5, WELL);
                                    if self.loadout.scan.library[e.id].kind
                                        != defaults::Kind::Hidden
                                    {
                                        p.image(
                                            self.weapon_thumbnail(ui.ctx(), key, e),
                                            well.shrink(2.5),
                                            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                            Color32::WHITE,
                                        );
                                    } else {
                                        p.text(
                                            well.center(),
                                            Align2::CENTER_CENTER,
                                            "–",
                                            FontId::proportional(13.),
                                            Color32::WHITE,
                                        );
                                    }
                                    start = side + 13.;
                                }
                                name = &self.loadout.scan.library[e.id].title;
                            }
                            let mut job = text::LayoutJob::simple_singleline(
                                w.name.to_owned(),
                                if current {
                                    bold(if compact { 13. } else { 14. })
                                } else {
                                    FontId::proportional(if compact { 13. } else { 14. })
                                },
                                color,
                            );
                            job.wrap.max_width = (r.width()
                                - start
                                - if draft || staged || current { 22. } else { 8. })
                            .max(20.);
                            job.wrap.max_rows = 1;
                            job.wrap.break_anywhere = true;
                            let galley = p.layout_job(job);
                            p.galley(
                                r.left_center() + vec2(start, -galley.size().y / 2. - 0.5),
                                galley,
                                color,
                            );
                            let pos = r.right_center() - vec2(13., 0.);
                            if draft {
                                p.circle_filled(pos, 3.8, Color32::from_rgb(221, 139, 27));
                            } else if staged {
                                p.circle_filled(pos, 7., positive(ui));
                                icon(&p, pos, 11., Icon::Check, Color32::WHITE);
                            } else if current {
                                icon(&p, pos, 15., Icon::ChevronRight, color);
                            }
                            let mut info = format!("{} · {}\n{}", w.name, name, key);
                            if !w.shared_names().is_empty() {
                                info.push_str(&format!("\nAlso affects {}", w.shared_names()));
                            }
                            if draft {
                                info.push_str("\nUnapplied draft");
                            } else if staged {
                                info.push_str("\nQueued for review");
                            }
                            if response
                                .on_hover_text(info)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                selected = Some(i);
                            }
                        }
                    }
                });
            });
        if let Some(i) = selected {
            if i != self.loadout.current {
                self.choose_weapon(i);
                self.refresh(ui.ctx());
                ui.ctx().request_repaint();
            }
        }
    }
    fn normal(&mut self, ctx: &Context) {
        self.header(ctx);
        let width = ctx.screen_rect().width();
        let short = ctx.screen_rect().height() < 735.;
        let compact = width < 1040.;
        let pad = if compact { 12 } else { 20 };
        if self.message.is_some() {
            TopBottomPanel::bottom("notice").show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| self.notice(ui));
            });
        }
        let panel_width = if compact {
            329.
        } else if width < 1200. {
            348.
        } else {
            374.
        };
        SidePanel::right("edit")
            .exact_width(panel_width)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(ctx.style().visuals.window_fill)
                    .inner_margin(Margin::symmetric(
                        if compact { 14 } else { 19 },
                        if short { 9 } else { 16 },
                    )),
            )
            .show(ctx, |ui| self.draw_panel(ui));
        CentralPanel::default().frame(Frame::new().fill(ctx.style().visuals.panel_fill).inner_margin(Margin::symmetric(pad,if short{9}else{13})))
            .show(ctx,|ui|{
            let w=WEAPONS[self.loadout.current];
            let width=ui.available_width();
            ui.spacing_mut().item_spacing.y=if short{5.}else{9.};
            ui.horizontal(|ui|{
                ui.set_height(if short{30.}else{36.});
                let tools_w=if compact{179.}else{255.};
                let title_w=width-tools_w-16.;
                ui.allocate_ui_with_layout(vec2(title_w,30.),Layout::left_to_right(Align::Center),|ui|{
                    let draft=self.drafts.contains_key(w.script);
                    let queued=self.loadout.pending.contains_key(w.script);
                    let (status,color)=if draft{("Draft",warning(ui))}else if queued{("Queued",positive(ui))}else if self.loadout.installed(w.script).is_some(){("Installed",muted(ui))}else if self.loadout.stock.weapons.contains_key(w.script){("Stock",muted(ui))}else{("Preview",muted(ui))};
                    ui.add(Label::new(title(w.name,if compact{19.}else{22.})).truncate()).on_hover_text(w.name);
                    if ui.available_width()>77. {
                        let group=Frame::new().fill(surface(ui)).stroke(Stroke::new(1_f32,line(ui))).inner_margin(Margin::symmetric(8,3)).corner_radius(10).show(ui,|ui|{ui.label(title(status,12.).color(color));});
                        group.response.on_hover_text(if draft{"Saved while you switch weapons. Apply to add this edit to review."}else if queued{"Ready for Review & install"}else{self.loadout.scan.packs.get(w.script).map_or("Current design",String::as_str)});
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    if button(ui,if compact{""}else{"Fullscreen"},Some(Icon::Expand),if compact{34.}else{111.},false).on_hover_text("Fullscreen preview   ·   F").clicked(){self.set_full(ctx,true);}
                    segments(ui,&["1×","4×","8×"],&mut self.zoom,if compact{128.}else{135.},32.);
                });
            });
            let reserve=if short{205.}else{(ui.available_height()*0.345).clamp(236.,288.)};
            let h=(ui.available_height()-reserve).max(117.);
            let (r,response)=ui.allocate_exact_size(vec2(width,h),Sense::click());
            // Center-crop only the windowed background. The overlay still uses physical pixels.
            let canvas=Rect::from_center_size(r.center(),vec2(width.max(h*16./9.),h.max(width*9./16.)));
            let p=ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
            self.preview(ctx,&p,canvas,false);
            if response.double_clicked(){self.set_full(ctx,true);}
            ui.horizontal(|ui|{
                ui.allocate_ui_with_layout(vec2((width*0.68).min(427.),29.),Layout::top_down(Align::Min),|ui|{
                    self.scene.selector(ui);
                });
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    let (w,h)=self.result.visible;
                    ui.label(title(format!("{w} × {h} px"),13.).color(muted(ui))).on_hover_text("Visible crosshair at 1×");
                    if width>720.{ui.label(label("Visible size"));}
                });
            });
            self.weapon_columns(ui,w.class);
        });
    }
    pub(super) fn notice(&mut self, ui: &mut Ui) {
        if let Some((s, bad)) = &self.message {
            ui.colored_label(if *bad { danger(ui) } else { positive(ui) }, s);
            if ui.small_button("Dismiss").clicked() {
                self.message = None;
            }
        }
    }
    fn full_view(&mut self, ctx: &Context) {
        let overlay = ctx.screen_rect().right() - 381.;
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
                        .fill(surface(ui))
                        .stroke(Stroke::new(1_f32, line(ui)))
                        .corner_radius(10)
                        .inner_margin(14)
                        .show(ui, |ui| {
                            ui.set_width(328.);
                            ui.set_height((ctx.screen_rect().height() - 56.).clamp(200., 924.));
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

    fn dialogs(&mut self, ctx: &Context) {
        self.setup_dialog(ctx);
        self.review_dialog(ctx);
        self.explosion_dialog(ctx);
        self.gallery_dialog(ctx);
    }
    pub(super) fn show(&mut self, ctx: &Context) {
        if ctx.input(|i| i.viewport().close_requested())
            && !self.quit_pending
            && (!self.loadout.pending_keys().is_empty() || !self.drafts.is_empty())
        {
            self.quit_pending =
                confirm("Close RawCrosshairs and discard edits that have not been installed?");
            if !self.quit_pending {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
        }
        if !self.gallery && !ctx.wants_keyboard_input() && !ctx.memory(|m| m.any_popup_open()) {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                if self.review || self.details || self.extra {
                    self.review = false;
                    self.details = false;
                    self.extra = false;
                } else if self.full {
                    self.set_full(ctx, false);
                }
            } else if !self.review && !self.details && !self.extra {
                if ctx.input(|i| {
                    i.key_pressed(Key::F11) || i.key_pressed(Key::F) && !i.modifiers.command
                }) {
                    self.set_full(ctx, !self.full);
                }
                if ctx.input(|i| i.key_pressed(Key::H)) && self.full {
                    self.panel = !self.panel;
                }
                if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::Z)) {
                    self.undo();
                }
                if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::Enter)) {
                    self.assign();
                }
                if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::O)) {
                    self.open();
                }
                if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::F)) {
                    self.browse();
                }
                if let Some(n) = ctx.input(|i| {
                    [
                        Key::Num1,
                        Key::Num2,
                        Key::Num3,
                        Key::Num4,
                        Key::Num5,
                        Key::Num6,
                        Key::Num7,
                        Key::Num8,
                        Key::Num9,
                    ]
                    .iter()
                    .position(|&k| i.key_pressed(k) && i.modifiers.is_none())
                }) {
                    self.choose_weapon(self.last_weapon[n]);
                }
            }
        }
        if !self.gallery && !self.review && !self.extra && !self.details {
            if let Some(path) =
                ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
            {
                self.load(&path);
                self.panel = true;
            }
        }
        self.complete_thumbs(ctx);
        self.refresh(ctx);
        if self.full {
            self.full_view(ctx);
        } else {
            self.normal(ctx);
        }
        self.dialogs(ctx);
        self.refresh(ctx);
        self.save_draft();
    }
}
pub(super) fn confirm(prompt: &str) -> bool {
    rfd::MessageDialog::new()
        .set_title("RawCrosshairs")
        .set_description(prompt)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        == rfd::MessageDialogResult::Yes
}
