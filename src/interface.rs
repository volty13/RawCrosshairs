use super::*;
use std::collections::BTreeSet;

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
        let n = src.width.max(src.height).min(96);
        let p = raster::bake(
            &src.pixels,
            src.width,
            src.height,
            n,
            n,
            Tint::Original,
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
    fn edit(&self) -> Edit {
        Edit {
            id: self.id,
            settings: self.settings(),
        }
    }
    fn commit(&mut self) {
        let k = self.loadout.active();
        self.loadout.stage(k, self.edit());
    }
    pub(super) fn choose_source(&mut self, id: usize) {
        self.id = id;
        self.base = self.src().width.max(self.src().height).clamp(8, 256);
        self.mode = 0;
        self.filter = self.src().preferred.tab();
        self.dirty = true;
        self.commit();
    }
    pub(super) fn choose_weapon(&mut self, i: usize) {
        self.loadout.current = i;
        let e = self.loadout.get(self.loadout.active()).unwrap_or(Edit {
            id: self.loadout.sample,
            settings: Settings {
                base: 64,
                scale: 46,
                tint: Tint::Ink([0, 255, 0]),
                filter: Filter::Crisp,
            },
        });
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
    fn replace(&mut self, ctx: &Context, tf: Option<PathBuf>) {
        self.loadout = Loadout::from(tf);
        self.thumbs.clear();
        self.complete_thumbs(ctx);
        self.choose_weapon(0);
        self.review = false;
        self.refresh(ctx);
    }
    fn complete_thumbs(&mut self, ctx: &Context) {
        for item in &self.loadout.scan.library[self.thumbs.len()..] {
            self.thumbs.push(Self::thumbnail(ctx, item));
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
                    ui.add_space(6.);
                    let count = self.loadout.scan.assignments.len();
                    ui.label(label(format!(
                        "{count} weapon scripts    /    {} crosshairs",
                        self.loadout.sample
                    )));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button(if self.loadout.tf.is_some() {
                                "TF2 setup"
                            } else {
                                "Locate TF2"
                            })
                            .clicked()
                        {
                            self.details = true;
                        }
                        if ui.button("Import PNG or VTF").clicked() {
                            self.open();
                        }
                    });
                });
            });
    }
    pub(super) fn pickers(&mut self, ui: &mut Ui) {
        self.complete_thumbs(ui.ctx());
        let mut i = self.loadout.current;
        let mut class = WEAPONS[i].class;
        if self.full {
            ui.horizontal(|ui| {
                section(ui, "LOADOUT");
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
        } else {
            section(ui, "LOADOUT");
        }
        let combo = |ui: &mut Ui, id: &str, name: &str| {
            ui.add_sized([63., 25.], Label::new(label(id)).halign(Align::LEFT));
            ComboBox::from_id_salt(id)
                .width(ui.available_width())
                .height(380.)
                .truncate()
                .selected_text(name)
        };
        ui.horizontal(|ui| {
            combo(ui, "Class", CLASSES[class]).show_ui(ui, |ui| {
                for (j, name) in CLASSES.iter().enumerate() {
                    ui.selectable_value(&mut class, j, *name);
                }
            });
        });
        if WEAPONS[i].class != class {
            i = WEAPONS.iter().position(|w| w.class == class).unwrap();
        }
        ui.horizontal(|ui| {
            combo(ui, "Weapon", WEAPONS[i].name).show_ui(ui, |ui| {
                let mut slot = "";
                ui.spacing_mut().item_spacing.y = 2.;
                for (j, w) in WEAPONS.iter().enumerate().filter(|(_, w)| w.class == class) {
                    if w.slot != slot {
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
        let mut id = self.id;
        ui.horizontal(|ui| {
            combo(ui, "Crosshair", &self.src().title).show_ui(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.;
                for (j, src) in self.loadout.scan.library.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                Image::new((self.thumbs[j].id(), vec2(36., 36.)))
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
        });
        if self.full && !WEAPONS[i].shared_names().is_empty() {
            ui.label(label(format!("Also changes {}", WEAPONS[i].shared_names())));
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            let total = self.thumbs.len();
            if ui.button("<").on_hover_text("Previous crosshair").clicked() {
                id = (id + total - 1) % total;
            }
            if ui.button(">").on_hover_text("Next crosshair").clicked() {
                id = (id + 1) % total;
            }
            if ui.button("Import").clicked() {
                self.open();
                id = self.id;
                self.complete_thumbs(ui.ctx());
            }
            if ui
                .button("Export")
                .on_hover_text("Save this PNG, VTF, VMT and script block")
                .clicked()
            {
                self.refresh(ui.ctx());
                self.export();
            }
            if ui
                .button("Reset")
                .on_hover_text("Revert this weapon to its installed crosshair")
                .clicked()
            {
                self.loadout.pending.remove(self.loadout.active());
                self.choose_weapon(i);
                id = self.id;
            }
        });
        if id != self.id {
            self.choose_source(id);
        }
        if self.src().opaque {
            ui.colored_label(
                Color32::LIGHT_YELLOW,
                "Opaque image. The background will be visible.",
            );
        }
        self.scene.selector(ui);
    }
    pub(super) fn actions(&mut self, ui: &mut Ui) {
        self.refresh(ui.ctx());
        let n = self.settings().region();
        let (w, h) = self.result.visible;
        ui.label(label(format!(
            "Region {n} × {n} px    /    Visible {w} × {h} px"
        )));
        if w == 0 {
            ui.colored_label(
                Color32::LIGHT_RED,
                "Try a larger scale or Smooth to see this crosshair.",
            );
        } else if (self.scale * self.base + 16) / 32 > 768 {
            ui.colored_label(
                Color32::LIGHT_YELLOW,
                "Output capped at 768 px. Reduce the canvas size for finer control.",
            );
        }
        ui.horizontal(|ui| {
            let scopes = [
                "This weapon",
                "This class",
                "Same slot, all classes",
                "All weapons",
            ];
            ComboBox::from_id_salt("batch")
                .width(178.)
                .selected_text(scopes[self.scope])
                .show_ui(ui, |ui| {
                    for (j, s) in scopes.iter().enumerate() {
                        ui.selectable_value(&mut self.scope, j, *s);
                    }
                });
            if ui
                .add_sized([ui.available_width(), 30.], Button::new("Assign"))
                .on_hover_text("Queue this preview at the selected size, including an unchanged crosshair from another pack.")
                .clicked()
            {
                self.loadout.all(self.edit(), self.scope);
                self.scope = 0;
            }
        });
        let qty = self.loadout.pending.len();
        let txt = if qty == 0 {
            "Review loadout".to_string()
        } else {
            format!("Review & install   ·   {qty}")
        };
        if ui
            .add_sized(
                [ui.available_width(), 37.],
                Button::new(RichText::new(txt).strong().color(BG))
                    .fill(ACCENT)
                    .corner_radius(6),
            )
            .clicked()
        {
            self.review = true;
        }
        ui.label(label("Edits stay pending until you install."));
    }
    fn draw_panel(&mut self, ui: &mut Ui) {
        let before = self.edit();
        let key = self.loadout.active();
        ScrollArea::vertical()
            .id_salt("allcontrols")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                self.controls(ui);
            });
        if key == self.loadout.active()
            && before != self.edit()
            && self.loadout.get(key) != Some(self.edit())
            && (self.loadout.get(key).is_some() || !self.dirty)
        {
            self.commit();
            ui.ctx().request_repaint();
        }
    }
    fn notice(&mut self, ui: &mut Ui) {
        if let Some((s, bad)) = &self.message {
            ui.colored_label(if *bad { Color32::LIGHT_RED } else { ACCENT }, s);
            if ui.small_button("Dismiss").clicked() {
                self.message = None;
            }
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
            .exact_width(326.)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(19, 15)),
            )
            .show(ctx, |ui| self.draw_panel(ui));
        CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(17))
            .show(ctx, |ui| {
                let w = WEAPONS[self.loadout.current];
                ui.horizontal(|ui| {
                    ui.label(RichText::new(w.name).size(20.).strong());
                    if ui.available_width() > 415. {
                        ui.label(label(format!("{}    /    {}", CLASSES[w.class], w.slot)));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Fullscreen   F").clicked() {
                            self.set_full(ctx, true);
                        }
                        for (i, z) in [(2, "8×"), (1, "4×"), (0, "1×")] {
                            ui.selectable_value(&mut self.zoom, i, z);
                        }
                    });
                });
                let width = ui.available_width();
                let h = (width * 9. / 16.)
                    .min(ui.available_height() - 170.)
                    .max(156.);
                let (r, response) = ui.allocate_exact_size(vec2(width, h), Sense::click());
                self.preview(ctx, ui.painter(), r, false);
                if response.double_clicked() {
                    self.set_full(ctx, true);
                }
                ui.horizontal(|ui| {
                    ui.label(label("Hold Space for original color"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let txt = if w.shared_names().is_empty() {
                            w.script.to_owned()
                        } else {
                            format!("Also changes {}", w.shared_names())
                        };
                        ui.add(Label::new(label(&txt)).truncate())
                            .on_hover_text(txt);
                    });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    section(
                        ui,
                        &format!("{} WEAPONS", CLASSES[w.class].to_ascii_uppercase()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let pack = self
                            .loadout
                            .scan
                            .packs
                            .get(w.script)
                            .map(String::as_str)
                            .unwrap_or("No script installed");
                        ui.label(label(pack));
                    });
                });
                let columns = (width / 194.).floor().clamp(2., 5.) as usize;
                let card = (width - 8. * (columns - 1) as f32) / columns as f32;
                let mut selected = None;
                ScrollArea::vertical()
                    .id_salt("weapon_list")
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 6.;
                        ui.horizontal_wrapped(|ui| {
                            for (index, other) in WEAPONS
                                .iter()
                                .enumerate()
                                .filter(|(_, o)| o.class == w.class)
                            {
                                let (rect, resp) =
                                    ui.allocate_exact_size(vec2(card, 50.), Sense::click());
                                let active = index == self.loadout.current;
                                let edited = self.loadout.pending.contains_key(other.script);
                                let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
                                p.rect_filled(
                                    rect,
                                    6,
                                    if active {
                                        Color32::from_rgb(35, 63, 54)
                                    } else if resp.hovered() {
                                        WELL
                                    } else {
                                        PANEL
                                    },
                                );
                                if active {
                                    p.rect_stroke(
                                        rect,
                                        6,
                                        Stroke::new(1_f32, ACCENT),
                                        StrokeKind::Inside,
                                    );
                                }
                                let mut title = "Unassigned";
                                if let Some(e) = self.loadout.get(other.script) {
                                    let tex = &self.thumbs[e.id];
                                    let col = match e.settings.tint {
                                        Tint::Ink([r, g, b]) | Tint::Solid([r, g, b]) => {
                                            Color32::from_rgb(r, g, b)
                                        }
                                        _ => Color32::WHITE,
                                    };
                                    p.image(
                                        tex.id(),
                                        Rect::from_center_size(
                                            rect.left_center() + vec2(22., 0.),
                                            Vec2::splat(40.),
                                        ),
                                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                        col,
                                    );
                                    title = &self.loadout.scan.library[e.id].title;
                                }
                                let p = p.with_clip_rect(
                                    rect.shrink2(vec2(9., 0.)).intersect(p.clip_rect()),
                                );
                                p.text(
                                    rect.min + vec2(44., 7.),
                                    Align2::LEFT_TOP,
                                    other.name,
                                    FontId::proportional(14.),
                                    TEXT,
                                );
                                p.text(
                                    rect.min + vec2(44., 26.),
                                    Align2::LEFT_TOP,
                                    title,
                                    FontId::proportional(12.),
                                    MUTED,
                                );
                                if edited {
                                    ui.painter().circle_filled(
                                        rect.right_top() + vec2(-9., 9.),
                                        3.,
                                        ACCENT,
                                    );
                                }
                                if resp
                                    .on_hover_text(format!(
                                        "{} · {}\n{}\n{}",
                                        other.slot, other.name, title, other.script
                                    ))
                                    .clicked()
                                {
                                    selected = Some(index);
                                }
                            }
                        });
                    });
                if let Some(index) = selected {
                    self.choose_weapon(index);
                    ctx.request_repaint();
                }
            });
    }
    fn full_view(&mut self, ctx: &Context) {
        let overlay = ctx.screen_rect().right() - 330.;
        let scroll = ctx.input(|i| i.raw_scroll_delta.y);
        if scroll != 0.
            && !self.review
            && !self.details
            && !ctx.memory(|m| m.any_popup_open())
            && (!self.panel || ctx.pointer_hover_pos().is_some_and(|p| p.x < overlay))
        {
            self.scale = (self.scale as i32 + scroll.signum() as i32).clamp(8, 96) as u32;
            self.commit();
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
                            ui.set_width(290.);
                            ui.set_max_height((ctx.screen_rect().height() - 56.).max(200.));
                            if self.message.is_some() {
                                self.notice(ui);
                            }
                            self.draw_panel(ui);
                        });
                });
        } else if !self.review && !self.details {
            ctx.set_cursor_icon(CursorIcon::None);
        }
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
                if !self.loadout.pending.is_empty(){ui.label("Install or discard pending edits before rescanning.");}
                ui.add_enabled_ui(self.loadout.pending.is_empty(),|ui|{
                    ui.horizontal(|ui|{
                        if ui.button("Choose TF2 folder").clicked(){
                            if let Some(dir)=rfd::FileDialog::new().pick_folder(){
                                if let Some(tf)=Self::resolve_tf(&dir){self.replace(ctx,Some(tf));self.message=None;}
                                else{self.message=Some(("Choose Team Fortress 2 or its tf folder.".into(),true));}
                            }
                        }
                        if ui.button("Rescan").clicked(){self.replace(ctx,self.loadout.tf.clone());}
                        let undo=self.loadout.tf.as_ref().is_some_and(|p|p.join("custom/!Reticle/.reticle-owner").is_file());
                        if ui.add_enabled(undo,Button::new("Undo last install")).clicked() && confirm("Restore the previous Reticle pack? Close TF2 first. Your other packs will stay in place.") {
                            match install::restore(self.loadout.tf.as_deref().unwrap()){
                                Ok(msg)=>{self.replace(ctx,self.loadout.tf.clone());self.message=Some((msg,false));self.details=false;}
                                Err(e)=>self.message=Some((e,true))
                            }
                        }
                    });
                });
                ui.separator();
                ui.label("Use these TF2 console settings for the baked size and color. The editor leaves your config unchanged.");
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
        if self.review {
            let mut open = true;
            Window::new("Review loadout").open(&mut open).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER,Vec2::ZERO).show(ctx,|ui|{
                ui.set_width(514.);
                let count=self.loadout.pending.len();
                ui.label(format!("{count} pending edits   /   {} installed assignments",self.loadout.scan.assignments.len()));
                let mut selected=None;
                let mut reset=None;
                ScrollArea::vertical().max_height((ctx.screen_rect().height()*0.43).min(420.)).show(ui,|ui|{
                    let mut seen=BTreeSet::new();
                    let mut first=true;
                    for (i,w) in WEAPONS.iter().enumerate(){
                        if !seen.insert(w.script) || count!=0 && !self.loadout.pending.contains_key(w.script){continue;}
                        if let Some(e)=self.loadout.get(w.script) {
                            if !first {ui.separator();} first=false;
                            ui.horizontal(|ui|{
                                if ui.add_sized([194.,26.],Button::new(format!("{} · {}",CLASSES[w.class],w.name)).truncate()).clicked(){selected=Some(i);}
                                ui.add_sized([160.,24.],Label::new(&self.loadout.scan.library[e.id].title).truncate()).on_hover_text(w.script);
                                ui.label(format!("{} px",e.settings.region()));
                                if count>0 && ui.small_button("Undo").clicked(){reset=Some(w.script);}
                            });
                        }
                    }
                });
                if let Some(i)=selected{self.choose_weapon(i);self.review=false;}
                if let Some(k)=reset{self.loadout.pending.remove(k);self.choose_weapon(self.loadout.current);}
                if count>0{
                    ui.separator();
                    if self.loadout.cfg.scale!=32 {
                        ui.checkbox(&mut self.preserve,format!("Bake remaining assignments at their current scale ({})",self.loadout.cfg.scale));
                    }
                    let changes=self.loadout.changes(self.preserve);
                    let missing=changes.keys().filter(|k|!self.loadout.scan.scripts.contains_key(**k)).count();
                    ui.label(format!("{} scripts will go into tf/custom/!Reticle. Other packs stay intact. Close TF2 before installing.", changes.len()));
                    if missing>0 {ui.colored_label(Color32::LIGHT_RED,format!("{missing} full weapon script(s) missing. Load a pack or undo these edits."));}
                    ui.label(label("Use global scale 32, white RGB and an empty crosshair file in TF2. These settings affect all weapons."));
                    ui.horizontal(|ui|{
                        if ui.add_enabled(missing==0&&self.loadout.tf.is_some()&&!changes.is_empty(),Button::new(RichText::new("Install / Update").color(BG)).fill(ACCENT)).clicked(){
                            match self.loadout.apply(self.preserve) {
                                Ok(msg)=>{
                                    let i=self.loadout.current;
                                    self.replace(ctx,self.loadout.tf.clone());self.choose_weapon(i);
                                    self.message=Some((format!("{msg} Copy console settings from TF2 setup."),false));
                                },
                                Err(e)=>{self.message=Some((e,true));self.review=false;}
                            }
                        }
                        if ui.button("Copy console settings").clicked(){ctx.copy_text(config::console().into());}
                        if ui.button("Discard edits").clicked() && confirm("Discard all pending edits?"){
                            self.loadout.pending.clear();self.choose_weapon(self.loadout.current);self.review=false;
                        }
                    });
                }
            });
            self.review &= open;
        }
    }
    pub(super) fn show(&mut self, ctx: &Context) {
        if ctx.input(|i| i.viewport().close_requested())
            && !self.quit_pending
            && !self.loadout.pending.is_empty()
        {
            self.quit_pending = confirm("Close Reticle and discard the pending edits?");
            if !self.quit_pending {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
        }
        if !ctx.wants_keyboard_input() && !ctx.memory(|m| m.any_popup_open()) {
            if ctx.input(|i| i.key_pressed(Key::F) || i.key_pressed(Key::F11)) {
                self.set_full(ctx, !self.full);
            }
            if ctx.input(|i| i.key_pressed(Key::H)) && self.full {
                self.panel = !self.panel;
            }
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                if self.review || self.details {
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
        if self.full {
            self.full_view(ctx);
        } else {
            self.normal(ctx);
        }
        self.dialogs(ctx);
    }
}
fn confirm(prompt: &str) -> bool {
    rfd::MessageDialog::new()
        .set_title("Reticle")
        .set_description(prompt)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        == rfd::MessageDialogResult::Yes
}
