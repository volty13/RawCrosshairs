use super::*;
use crate::defaults::Kind;
use crate::icons::{icon, Icon};

const TILE: f32 = 100.;
const GAP: f32 = 10.;
const ART: f32 = 74.;
const COLLECTIONS: [(usize, &str); 7] = [
    (0, "All"),
    (5, "Favorites"),
    (6, "Recent"),
    (1, "Defaults"),
    (4, "TF2 stock"),
    (2, "Installed"),
    (3, "Imported"),
];

fn tile_id(id: usize) -> Id {
    Id::new(("gallery_crosshair", id))
}

fn close_icon(ui: &Ui, response: Response, description: &str) -> bool {
    let active = response.hovered() || response.has_focus();
    if active {
        ui.painter().rect_filled(response.rect, 7, tinted(ui));
    }
    icon(
        ui.painter(),
        response.rect.center(),
        18.,
        Icon::Close,
        if active { accent(ui) } else { muted(ui) },
    );
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(description)
        .clicked()
}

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
    fn gallery_tile(&mut self, ui: &mut Ui, id: usize, width: f32) -> bool {
        let src = &self.loadout.scan.library[id];
        let selected = id == self.id;
        let starred = self.prefs.favorites.contains(&src.title);
        let (_, r) = ui.allocate_space(vec2(width, TILE));
        let key = tile_id(id);
        let response = ui
            .interact(r, key, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let swatch = Rect::from_min_size(r.min, vec2(width, ART));
        let star_pos = swatch.right_top() + vec2(-16., 16.);
        let star = ui
            .interact(
                Rect::from_center_size(star_pos, Vec2::splat(30.)),
                key.with("star"),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(if starred {
                "Remove from favorites"
            } else {
                "Add to favorites"
            });
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        let hover = response.hovered() || response.has_focus();
        // Keep white artwork readable in either theme. Labels use the dialog surface.
        p.rect_filled(swatch, 9, WELL);
        if hover || selected {
            p.rect_stroke(
                swatch,
                9,
                Stroke::new(if selected { 2.5 } else { 1.5_f32 }, accent(ui)),
                StrokeKind::Inside,
            );
        }
        if selected {
            let a = swatch.left_top() + vec2(16., 16.);
            p.circle_filled(a, 9., Color32::from_rgb(210, 230, 255));
            icon(&p, a, 14., Icon::Check, WELL);
        }
        let star_hover = star.hovered() || star.has_focus();
        if starred || star_hover {
            p.circle_filled(
                star_pos,
                11.,
                if starred {
                    Color32::from_rgb(255, 215, 132)
                } else {
                    Color32::from_white_alpha(34)
                },
            );
        }
        icon(
            &p,
            star_pos,
            16.,
            Icon::Star,
            if starred {
                WELL
            } else if star_hover {
                Color32::WHITE
            } else {
                Color32::from_white_alpha(138)
            },
        );
        let center = swatch.center();
        let caption = Color32::from_rgb(198, 211, 227);
        let detail = match src.kind {
            Kind::Hidden => {
                icon(&p, center - vec2(0., 5.), 23., Icon::EyeSlash, caption);
                p.text(
                    center + vec2(0., 15.),
                    Align2::CENTER_CENTER,
                    "Hidden",
                    FontId::proportional(12.),
                    caption,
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
                        caption,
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
        let color = if selected || hover {
            accent(ui)
        } else {
            ink(ui)
        };
        let mut job = text::LayoutJob::simple_singleline(
            src.title.trim_start_matches("TF2 · ").to_owned(),
            FontId::proportional(13.),
            color,
        );
        job.wrap.max_width = width - 4.;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let name = p.layout_job(job);
        let pos = r.center_bottom() - vec2(name.size().x / 2., 12. + name.size().y / 2.);
        p.galley(pos, name, color);
        if star.clicked() {
            self.toggle_star(id);
            return false;
        }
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
        let screen = ctx.screen_rect();
        let width = (screen.width() - 92.).clamp(420., 986.);
        let cols = ((width - 8.) / 132.).floor() as usize;
        let visible = ((screen.height() - 242.) / (TILE + GAP))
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
        let frame = Frame::window(&ctx.style())
            .inner_margin(20)
            .corner_radius(15);
        let modal = Modal::new(key).frame(frame).show(ctx, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing = Vec2::splat(GAP);
            ui.horizontal(|ui| {
                ui.label(title("Crosshair library", 22.).color(ink(ui)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (_, close) = ui.allocate_exact_size(Vec2::splat(30.), Sense::click());
                    if close_icon(ui, close, "Close library  ·  Esc") {
                        self.gallery = false;
                    }
                    ui.label(RichText::new("Esc").size(12.).color(muted(ui)));
                });
            });
            let input = ui.add_sized(
                [width, 38.],
                TextEdit::singleline(&mut self.search)
                    .id(focus)
                    .hint_text("Search crosshairs by name")
                    .margin(Margin::symmetric(38, 9))
                    .vertical_align(Align::Center),
            );
            // egui 0.31 reports the inner text area, excluding the two icon gutters.
            icon(
                ui.painter(),
                input.rect.left_center() - vec2(19., 0.),
                18.,
                Icon::Search,
                muted(ui),
            );
            let mut reset = input.changed();
            if !self.search.is_empty() {
                let rect = Rect::from_center_size(
                    input.rect.right_center() + vec2(19., 0.),
                    Vec2::splat(26.),
                );
                let clear = ui.interact(rect, key.with("clear"), Sense::click());
                if close_icon(ui, clear, "Clear search") {
                    self.search.clear();
                    input.request_focus();
                    reset = true;
                }
            }
            let mut tab = COLLECTIONS
                .iter()
                .position(|&(group, _)| group == self.collection)
                .unwrap_or(0);
            tabs(ui, &COLLECTIONS.map(|(_, title)| title), &mut tab);
            let group = COLLECTIONS[tab].0;
            if opening || group != self.collection {
                input.request_focus();
            }
            reset |= group != self.collection;
            self.collection = group;
            let submit = (input.lost_focus() || input.has_focus())
                && !opening
                && ctx.input(|i| i.key_pressed(Key::Enter));
            let query = normalized(&self.search);
            let ids = self.collection_ids(group);
            let results = matches(&self.loadout.scan.library, &ids, &query);
            if submit && !query.is_empty() {
                picked = results.first().copied();
                if picked.is_none() {
                    ctx.memory_mut(|m| m.request_focus(focus));
                }
            }
            ui.add_space(2.);
            let mut scroll = ScrollArea::vertical()
                .id_salt("gallery_tiles")
                // Reserve all rows on the first frame so the centered modal doesn't
                // move under the pointer while its scroll area is being measured.
                .min_scrolled_height(height)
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
                } else {
                    match group {
                        2 => "Installed crosshairs appear here after scanning TF2.",
                        3 => "Import a PNG or VTF to add a crosshair here.",
                        4 => "Choose your game in TF2 setup to load its weapon crosshairs.",
                        5 => "Click the star on a crosshair to save it here.",
                        6 => "Crosshairs you preview will appear here.",
                        _ => "No crosshairs in this collection.",
                    }
                };
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    message,
                    FontId::proportional(15.),
                    muted(ui),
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
            ui.separator();
            ui.horizontal(|ui| {
                let suffix = if results.len() == 1 {
                    "result"
                } else {
                    "results"
                };
                ui.label(
                    RichText::new(format!("{} {suffix}", results.len()))
                        .size(13.)
                        .color(muted(ui)),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let status = match results.first() {
                        Some(&id) if !query.is_empty() && input.has_focus() => {
                            format!("Enter to preview   {}", self.loadout.scan.library[id].title)
                        }
                        _ => format!("Previewing   {}", self.src().title),
                    };
                    ui.add(Label::new(RichText::new(status).size(13.).color(muted(ui))).truncate());
                });
            });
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
        click(ctx, studio, "Browse");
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
    fn star_toggles_without_selecting_and_recent_keeps_preview_order() {
        let ctx = Context::default();
        style(&ctx);
        let mut editor = Studio::at(&ctx, None);
        let start = editor.id;
        let id = editor
            .loadout
            .scan
            .library
            .iter()
            .position(|src| src.title == "crosshair7")
            .unwrap();
        browse(&ctx, &mut editor, "crosshair 7");
        let click_icon = |editor: &mut Studio, key: Id| {
            render(&ctx, editor, vec![]);
            let pos = ctx.read_response(key).unwrap().rect.center();
            let event = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            render(&ctx, editor, vec![Event::PointerMoved(pos), event(true)]);
            render(&ctx, editor, vec![event(false)]);
            assert!(editor.gallery);
            assert_eq!(editor.id, start);
            assert!(editor.loadout.pending_keys().is_empty());
        };
        click_icon(&mut editor, tile_id(id).with("star"));
        click(&ctx, &mut editor, "Favorites");
        assert_eq!(editor.collection, 5);
        assert_eq!(editor.collection_ids(5), vec![id]);
        assert_eq!(editor.search, "crosshair 7");
        click_icon(&mut editor, tile_id(id).with("star"));
        assert!(editor.collection_ids(5).is_empty());

        click_icon(&mut editor, Id::new("crosshair_gallery").with("clear"));
        assert!(editor.search.is_empty());
        editor.prefs.recent = vec!["crosshair7".into(), editor.src().title.clone()];
        click(&ctx, &mut editor, "Recent");
        assert_eq!(editor.collection, 6);
        assert_eq!(editor.collection_ids(6), vec![id, start]);
        click(&ctx, &mut editor, "crosshair7");
        assert!(!editor.gallery);
        assert_eq!(editor.id, id);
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
