use super::*;
use crate::defaults::Kind;

const TILE: f32 = 96.;
const GAP: f32 = 8.;

fn normalized(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

// Keep the library's order within each group. Enter should pick "crosshair7"
// ahead of "smallcrosshair7" even if the latter was installed first.
fn matches(library: &[Source], ids: &[usize], query: &str) -> Vec<usize> {
    if query.is_empty() {
        return ids.to_vec();
    }
    let mut groups = [Vec::new(), Vec::new(), Vec::new()];
    for &id in ids {
        let src = &library[id];
        let title = normalized(&src.title);
        let tag = match src.kind {
            Kind::Static => "",
            Kind::Hidden => "hiddennone",
            Kind::Reactive(_) => "reactive",
        };
        if title == query {
            groups[0].push(id);
        } else if title.starts_with(query) {
            groups[1].push(id);
        } else if title.contains(query) || tag.contains(query) {
            groups[2].push(id);
        }
    }
    groups.concat()
}

impl Studio {
    fn gallery_tile(&self, ui: &mut Ui, id: usize, width: f32) -> bool {
        let src = &self.loadout.scan.library[id];
        let selected = id == self.id;
        let (r, response) = ui.allocate_exact_size(vec2(width, TILE), Sense::click());
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        let hover = response.hovered() || response.has_focus();
        let fill = match (selected, hover) {
            (true, _) => Color32::from_rgb(39, 67, 59),
            (_, true) => LINE,
            _ => WELL,
        };
        p.rect_filled(r, 7, fill);
        if selected || hover {
            p.rect_stroke(
                r,
                7,
                Stroke::new(1.5_f32, if selected { ACCENT } else { MUTED }),
                StrokeKind::Inside,
            );
        }
        if selected {
            let a = r.right_top() + vec2(-13., 13.);
            p.circle_filled(a, 7., ACCENT);
            p.line_segment(
                [a + vec2(-3.5, 0.), a + vec2(-1., 2.5)],
                Stroke::new(1.6_f32, BG),
            );
            p.line_segment(
                [a + vec2(-1., 2.5), a + vec2(3.5, -2.5)],
                Stroke::new(1.6_f32, BG),
            );
        }
        let center = r.center_top() + vec2(0., 35.);
        let detail = match src.kind {
            Kind::Hidden => {
                let stroke = Stroke::new(1.6_f32, MUTED);
                p.circle_stroke(center - vec2(0., 5.), 10., stroke);
                p.line_segment([center + vec2(-7., 2.), center + vec2(7., -12.)], stroke);
                p.text(
                    center + vec2(0., 15.),
                    Align2::CENTER_CENTER,
                    "Hidden",
                    FontId::proportional(12.),
                    MUTED,
                );
                "Hides the crosshair".to_string()
            }
            _ => {
                let reactive = matches!(src.kind, Kind::Reactive(_));
                let (size, pos) = if reactive {
                    (52., center + vec2(0., 8.))
                } else {
                    (64., center)
                };
                p.image(
                    self.thumbs[id].id(),
                    Rect::from_center_size(pos, Vec2::splat(size)),
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
                if reactive {
                    p.text(
                        r.center_top() + vec2(0., 12.),
                        Align2::CENTER_CENTER,
                        "Reactive",
                        FontId::proportional(12.),
                        ACCENT,
                    );
                }
                format!(
                    "{}{} × {} px",
                    if reactive { "Reactive   ·   " } else { "" },
                    src.width,
                    src.height
                )
            }
        };
        let color = if selected { ACCENT } else { TEXT };
        let mut job = text::LayoutJob::simple_singleline(
            src.title.trim_start_matches("TF2 · ").to_owned(),
            FontId::proportional(13.),
            color,
        );
        job.wrap.max_width = width - 14.;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let name = p.layout_job(job);
        let pos = r.center_bottom() - vec2(name.size().x / 2., 17. + name.size().y / 2.);
        p.galley(pos, name, color);
        response
            .on_hover_text(format!("{}\n{detail}", src.title))
            .clicked()
    }

    pub(super) fn gallery_dialog(&mut self, ctx: &Context) {
        let key = Id::new("crosshair_gallery");
        let focus = key.with("search");
        if !self.gallery {
            return;
        }
        self.complete_thumbs(ctx);
        self.collection = self.collection.min(4);
        let groups = [0, 1, 2, 3, 4].map(|i| self.loadout.ids(i));
        let titles = ["All", "Defaults", "Installed", "Imported", "TF2 stock"];
        let captions =
            [0_usize, 1, 2, 3, 4].map(|i| format!("{}    {}", titles[i], groups[i].len()));
        let screen = ctx.screen_rect();
        let width = (screen.width() - 84.).clamp(420., 986.);
        let cols = ((width - 8.) / 132.).floor() as usize;
        let visible = ((screen.height() - 230.) / (TILE + GAP))
            .floor()
            .clamp(1., 6.);
        let height = (TILE + GAP) * visible - GAP;
        let opening = ctx.data_mut(|data| {
            let was_open = data.get_temp::<bool>(key).unwrap_or(false);
            data.insert_temp(key, true);
            !was_open
        });
        let mut picked = None;
        let cancel = ctx.input(|i| i.key_pressed(Key::Escape));
        let frame = Frame::new()
            .fill(PANEL)
            .inner_margin(18)
            .corner_radius(12)
            .stroke(Stroke::new(1_f32, LINE));
        let modal = Modal::new(key).frame(frame).show(ctx, |ui| {
            ui.set_width(width);
            ui.set_height(height + 168.);
            ui.spacing_mut().item_spacing = Vec2::splat(GAP);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Crosshair library").size(21.).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Close   Esc").clicked() {
                        self.gallery = false;
                    }
                });
            });
            let before = self.collection;
            tabs(
                ui,
                &captions.each_ref().map(String::as_str),
                &mut self.collection,
            );
            let mut reset = before != self.collection;
            let submit = ui
                .horizontal(|ui| {
                    let input = ui.add_sized(
                        [width - 78., 32.],
                        TextEdit::singleline(&mut self.search)
                            .id(focus)
                            .hint_text("Search by name, e.g. crosshair 7")
                            .margin(Margin::symmetric(10, 7)),
                    );
                    if reset || opening {
                        input.request_focus();
                    }
                    reset |= input.changed();
                    if ui
                        .add_enabled(
                            !self.search.is_empty(),
                            Button::new("Clear").min_size(vec2(70., 32.)),
                        )
                        .clicked()
                    {
                        self.search.clear();
                        input.request_focus();
                        reset = true;
                    }
                    (input.lost_focus() || input.has_focus())
                        && !opening
                        && ctx.input(|i| i.key_pressed(Key::Enter))
                })
                .inner;
            let query = normalized(&self.search);
            let results = matches(&self.loadout.scan.library, &groups[self.collection], &query);
            if submit && !query.is_empty() {
                picked = results.first().copied();
                if picked.is_none() {
                    ctx.memory_mut(|m| m.request_focus(focus));
                }
            }
            ui.horizontal(|ui| {
                let suffix = if results.len() == 1 {
                    "result"
                } else {
                    "results"
                };
                ui.label(label(format!("{} {suffix}", results.len())));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add(
                        Label::new(label(format!("Selected    {}", self.src().title))).truncate(),
                    );
                });
            });
            let mut scroll = ScrollArea::vertical()
                .id_salt("gallery_tiles")
                .max_height(height)
                .auto_shrink([false, false]);
            if reset || opening {
                let first = if opening && query.is_empty() {
                    results.iter().position(|&i| i == self.id).unwrap_or(0) / cols
                } else {
                    0
                };
                scroll = scroll.vertical_scroll_offset(
                    first.saturating_sub(visible as usize / 2) as f32 * (TILE + GAP),
                );
            }
            if results.is_empty() {
                let (r, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
                let message = if !query.is_empty() {
                    "No matches. Try another name or collection."
                } else if self.collection == 4 {
                    "Choose your game in TF2 setup to load its weapon crosshairs."
                } else if self.collection == 3 {
                    "Import a PNG or VTF to add a crosshair here."
                } else {
                    "No crosshairs in this collection."
                };
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    message,
                    FontId::proportional(15.),
                    MUTED,
                );
            } else {
                scroll.show_rows(ui, TILE, results.len().div_ceil(cols), |ui, rows| {
                    let cell = ((ui.available_width() - GAP * (cols - 1) as f32 - 2.)
                        / cols as f32)
                        .floor();
                    for row in rows {
                        ui.horizontal(|ui| {
                            let start = row * cols;
                            for &id in &results[start..(start + cols).min(results.len())] {
                                if self.gallery_tile(ui, id, cell) {
                                    picked = Some(id);
                                }
                            }
                        });
                    }
                });
            }
        });
        if cancel || modal.should_close() {
            self.gallery = false;
        } else if let Some(id) = picked {
            self.choose_source(id);
            self.gallery = false;
            ctx.request_repaint();
        }
        if !self.gallery {
            ctx.memory_mut(|m| m.surrender_focus(focus));
            ctx.data_mut(|data| data.remove::<bool>(key));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, press, render};

    fn browse(ctx: &Context, studio: &mut Studio, query: &str) -> FullOutput {
        let button = format!("Browse   {}", studio.loadout.scan.library.len());
        click(ctx, studio, &button);
        assert!(studio.gallery);
        // Let the modal complete its sizing pass and acquire keyboard focus.
        render(ctx, studio, vec![]);
        render(ctx, studio, vec![Event::Text(query.to_string())]);
        assert_eq!(studio.search, query);
        render(ctx, studio, vec![])
    }

    #[test]
    fn browse_and_search_default_only_stages_on_apply() {
        let ctx = Context::default();
        style(&ctx);
        let mut editor = Studio::at(&ctx, None);
        let start = editor.id;
        let results = browse(&ctx, &mut editor, "Crosshair 7");
        assert!(results.shapes.iter().any(|s| matches!(&s.shape,
            Shape::Text(t) if t.galley.text() == "crosshair7" && s.clip_rect.contains(t.pos))));
        assert_eq!(editor.id, start);
        assert!(editor.loadout.pending_keys().is_empty());
        render(&ctx, &mut editor, vec![press(Key::Enter)]);
        assert!(!editor.gallery);
        assert_eq!(editor.src().title, "crosshair7");
        assert!(editor.loadout.ids(1).contains(&editor.id));
        assert!(editor.loadout.pending_keys().is_empty());
        assert!(editor.history.is_empty());
        click(&ctx, &mut editor, "Apply to Scattergun");
        assert_eq!(editor.loadout.pending.len(), 1);
        assert_eq!(
            editor.loadout.pending[editor.loadout.active()].id,
            editor.id
        );
        click(&ctx, &mut editor, "Undo");
        assert!(editor.loadout.pending_keys().is_empty());
    }

    #[test]
    fn hidden_and_reactive_tiles_preview_without_changing_assignments() {
        let ctx = Context::default();
        style(&ctx);
        let mut editor = Studio::at(&ctx, None);
        browse(&ctx, &mut editor, "hidden");
        click(&ctx, &mut editor, "None");
        render(&ctx, &mut editor, vec![]);
        assert!(!editor.gallery);
        assert_eq!(editor.src().kind, Kind::Hidden);
        assert_eq!(editor.result.visible, (0, 0));
        assert!(editor.loadout.pending_keys().is_empty());
        click(&ctx, &mut editor, "Apply to Scattergun");
        assert_eq!(
            editor.loadout.pending[editor.loadout.active()].id,
            editor.id
        );
        click(&ctx, &mut editor, "Undo");

        let results = browse(&ctx, &mut editor, "reactive");
        assert_eq!(
            results
                .shapes
                .iter()
                .filter(|s| matches!(&s.shape,
            Shape::Text(t) if t.galley.text() == "Reactive"))
                .count(),
            3
        );
        click(&ctx, &mut editor, "crossanim_basic");
        render(&ctx, &mut editor, vec![]);
        assert!(!editor.gallery);
        let source = editor.id;
        let kind = Kind::Reactive("crossanim_basic");
        assert_eq!(editor.src().kind, kind);
        editor.motion.frame = kind.frames() - 1;
        editor.dirty = true;
        render(&ctx, &mut editor, vec![]);
        let last = editor.original.crop.clone();
        assert!(last.as_chunks::<4>().0.iter().any(|p| p[3] != 0));
        click(&ctx, &mut editor, "Edit this frame as a still");
        render(&ctx, &mut editor, vec![]);
        assert_ne!(editor.id, source);
        assert_eq!(editor.src().kind, Kind::Static);
        assert_eq!(editor.src().pixels, last);
        assert_eq!(editor.loadout.scan.library[source].kind, kind);
        assert!(editor.loadout.ids(3).contains(&editor.id));
        assert!(editor.loadout.pending_keys().is_empty());
    }

    #[test]
    fn search_prefers_exact_names_and_ignores_spacing() {
        let items = [
            "smallcrosshair7",
            "crosshair7_outline",
            "Crosshair-7",
            "crosshair_g",
        ]
        .map(|name| {
            let mut src = Source::example();
            src.title = name.into();
            src
        });
        assert_eq!(
            matches(&items, &[0, 1, 2, 3], &normalized("Crosshair 7")),
            vec![2, 1, 0]
        );
        assert_eq!(matches(&items, &[3, 1, 0], ""), vec![3, 1, 0]);
    }
}
