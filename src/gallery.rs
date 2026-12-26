use super::*;
use crate::defaults::Kind;
use crate::icons::{icon, Icon};

const GAP: f32 = 6.;
const COLUMNS: usize = 3;
const PREVIEW: f32 = 53.;
const TILE_HEIGHT: f32 = PREVIEW + 33.;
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

fn caption(p: &Painter, title: &str, color: Color32, width: f32) -> std::sync::Arc<Galley> {
    let layout = |size, rows| {
        let mut job =
            text::LayoutJob::simple_singleline(title.to_owned(), FontId::proportional(size), color);
        job.wrap.max_width = width - 2.;
        job.wrap.break_anywhere = true;
        job.wrap.max_rows = rows;
        job.halign = Align::Center;
        p.layout_job(job)
    };
    let normal = layout(12., 2);
    if normal.elided {
        layout(10.5, 3)
    } else {
        normal
    }
}

impl Studio {
    fn gallery_tile(
        &mut self,
        ui: &mut Ui,
        id: usize,
        width: f32,
        highlighted: bool,
    ) -> (bool, bool) {
        let src = &self.loadout.scan.library[id];
        let selected = id == self.id;
        let starred = self.prefs.favorites.contains(&src.title);
        let (_, bounds) = ui.allocate_space(vec2(width, TILE_HEIGHT));
        let mut r = Rect::from_min_size(bounds.min, vec2(width, PREVIEW));
        let key = tile_id(id);
        let response = ui
            .interact(bounds, key, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, &src.title)
        });
        let star_pos = r.right_top() + vec2(-10., 10.);
        let star = ui
            .interact(
                Rect::from_center_size(star_pos, Vec2::splat(20.)),
                key.with("star"),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(if starred {
                "Remove from favorites"
            } else {
                "Add to favorites"
            });
        let p = ui
            .painter()
            .with_clip_rect(bounds.intersect(ui.clip_rect()));
        let hover = response.hovered() || star.hovered() || response.has_focus();
        let color = if highlighted || selected || hover {
            accent(ui)
        } else {
            ink(ui)
        };
        let name = caption(&p, src.title.trim_start_matches("TF2 · "), color, width);
        r.max.y = r.bottom().min(bounds.bottom() - name.size().y);
        let tile = if selected || highlighted || hover {
            p.rect_filled(
                r,
                8,
                if selected || highlighted {
                    accent(ui)
                } else {
                    muted(ui)
                },
            );
            p.rect_filled(r.shrink(2.), 6, surface(ui));
            r.shrink(3.)
        } else {
            r
        };
        p.rect_filled(tile, 6, WELL);
        if src.kind == Kind::Hidden {
            icon(&p, r.center(), 22., Icon::EyeSlash, Color32::LIGHT_GRAY);
        } else {
            // Reserve identical padding on every tile, including the selected one.
            p.image(
                self.thumbs[id].id(),
                Rect::from_center_size(r.center(), Vec2::splat(r.height() - 8.)),
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        let y = r.bottom() + if name.rows.len() > 1 { 0. } else { 3. };
        p.galley(pos2(r.center().x, y), name, color);
        if hover || starred || star.has_focus() {
            p.circle_filled(star_pos, 8., WELL);
            icon(
                &p,
                star_pos,
                14.,
                Icon::Star,
                if starred {
                    Color32::GOLD
                } else if star.hovered() {
                    Color32::WHITE
                } else {
                    Color32::LIGHT_GRAY
                },
            );
        }
        if star.clicked() {
            self.toggle_star(id);
            return (false, true);
        }
        let detail = match src.kind {
            Kind::Hidden => "Hides the crosshair".to_owned(),
            Kind::Reactive(_) => format!("Reactive  ·  {} × {} px", src.width, src.height),
            Kind::Static => format!("{} × {} px", src.width, src.height),
        };
        (
            response
                .on_hover_text(format!("{}\n{detail}", src.title))
                .clicked(),
            false,
        )
    }

    pub(super) fn gallery_dialog(&mut self, ctx: &Context) {
        if !self.gallery {
            return;
        }
        self.complete_thumbs(ctx);
        let key = Id::new("crosshair_gallery");
        let focus = key.with("search");
        let cursor_key = key.with("cursor");
        let mut cursor = ctx.data(|d| d.get_temp::<usize>(cursor_key));
        let opening = cursor.is_none();
        let screen = ctx.screen_rect().shrink(8.);
        let anchor = self.browse_anchor;
        let outer_width = anchor.width().clamp(282., 360.).min(screen.width());
        let width = outer_width - 20.;
        let cols = COLUMNS;
        let tile_width = ((width - 7. - GAP * (cols - 1) as f32) / cols as f32).floor();
        let stride = TILE_HEIGHT + GAP;
        let below = screen.bottom() - anchor.bottom() - 5.;
        let above = anchor.top() - screen.top() - 5.;
        let up = below < 56. + stride * 3. && above > below;
        let budget = if up { above } else { below };
        let rows = ((budget - 56.) / stride).floor().clamp(1., 7.) as usize;
        let top = if up {
            anchor.top() - 5. - (56. + rows as f32 * stride)
        } else {
            anchor.bottom() + 5.
        };
        let origin = pos2(
            (anchor.right() - outer_width).clamp(screen.left(), screen.right() - outer_width),
            top.max(screen.top()),
        );
        let area = Area::new(key)
            .kind(UiKind::Modal)
            .order(Order::Foreground)
            .sense(Sense::hover())
            .fixed_pos(origin);
        let frame = Frame::popup(&ctx.style()).inner_margin(9).corner_radius(10);
        let mut picked = None;
        let popup = ctx.memory(|m| m.any_popup_open());
        let cancel = !popup && ctx.input(|i| i.key_pressed(Key::Escape));
        let (step, submit) = if !opening && !popup && ctx.memory(|m| m.has_focus(focus)) {
            ctx.input_mut(|i| {
                let mut take = |k| i.consume_key(Modifiers::NONE, k);
                let step = if take(Key::ArrowDown) {
                    cols as isize
                } else if take(Key::ArrowUp) {
                    -(cols as isize)
                } else if self.search.is_empty() && take(Key::ArrowRight) {
                    1
                } else if self.search.is_empty() && take(Key::ArrowLeft) {
                    -1
                } else {
                    0
                };
                (step, take(Key::Enter))
            })
        } else {
            (0, false)
        };
        // A transparent backdrop catches dismissal clicks without obscuring the game preview.
        let modal = Modal::new(key)
            .area(area)
            .backdrop_color(Color32::TRANSPARENT)
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing = Vec2::splat(GAP);
                let mut reset = false;
                let mut refocus = opening;
                ui.horizontal(|ui| {
                    ui.spacing_mut().interact_size.y = 31.;
                    let input = ui.add_sized(
                        [width - 109., 31.],
                        TextEdit::singleline(&mut self.search)
                            .id(focus)
                            .hint_text("Search")
                            .margin(Margin::symmetric(26, 6))
                            .vertical_align(Align::Center),
                    );
                    icon(
                        ui.painter(),
                        input.rect.left_center() - vec2(13., 0.),
                        16.,
                        Icon::Search,
                        muted(ui),
                    );
                    reset |= input.changed();
                    if !self.search.is_empty() {
                        let rect = Rect::from_center_size(
                            input.rect.right_center() + vec2(13., 0.),
                            Vec2::splat(22.),
                        );
                        let clear = ui.interact(rect, key.with("clear"), Sense::click());
                        if close_icon(ui, clear, "Clear search") {
                            self.search.clear();
                            reset = true;
                            refocus = true;
                        }
                    }
                    let previous = self.collection;
                    let label = COLLECTIONS
                        .iter()
                        .find(|c| c.0 == previous)
                        .map_or("All", |c| c.1);
                    ComboBox::from_id_salt("library_source")
                        .width(104.)
                        .selected_text(label)
                        .show_ui(ui, |ui| {
                            for (group, name) in COLLECTIONS {
                                if ui
                                    .selectable_value(&mut self.collection, group, name)
                                    .clicked()
                                {
                                    refocus = true;
                                }
                            }
                        });
                    reset |= previous != self.collection;
                });
                let query = normalized(&self.search);
                let ids = self.collection_ids(self.collection);
                let results = matches(&self.loadout.scan.library, &ids, &query);
                let last = results.len().saturating_sub(1);
                let mut index = if reset {
                    0
                } else {
                    cursor.unwrap_or_else(|| {
                        results.iter().position(|&id| id == self.id).unwrap_or(0)
                    })
                };
                index = index.min(last).saturating_add_signed(step).min(last);
                cursor = Some(index);
                if submit {
                    picked = results.get(index).copied();
                }
                let visible = results.len().div_ceil(cols).clamp(1, rows);
                let height = visible as f32 * stride - GAP;
                let mut scroll = ScrollArea::vertical()
                    .id_salt("gallery_tiles")
                    .min_scrolled_height(height)
                    .max_height(height)
                    .auto_shrink([false, false]);
                if reset || opening || step != 0 {
                    scroll = scroll.vertical_scroll_offset(
                        (index / cols).saturating_sub(visible / 2) as f32 * stride,
                    );
                }
                if results.is_empty() {
                    let (r, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
                    let message = if !query.is_empty() {
                        "No matching crosshairs"
                    } else {
                        match self.collection {
                            2 => "No installed crosshairs",
                            3 => "Import a PNG or VTF first",
                            4 => "Locate TF2 to load stock designs",
                            5 => "Star a preview to save it here",
                            6 => "No recent previews",
                            _ => "No crosshairs",
                        }
                    };
                    ui.painter().text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        message,
                        FontId::proportional(14.),
                        muted(ui),
                    );
                } else {
                    scroll.show_rows(
                        ui,
                        TILE_HEIGHT,
                        results.len().div_ceil(cols),
                        |ui, range| {
                            for row in range {
                                ui.horizontal(|ui| {
                                    let first = row * cols;
                                    for (offset, &id) in results
                                        [first..(first + cols).min(results.len())]
                                        .iter()
                                        .enumerate()
                                    {
                                        let (clicked, starred) = self.gallery_tile(
                                            ui,
                                            id,
                                            tile_width,
                                            first + offset == index,
                                        );
                                        if clicked {
                                            picked = Some(id);
                                        }
                                        refocus |= starred;
                                    }
                                });
                            }
                        },
                    );
                }
                if refocus {
                    ctx.memory_mut(|m| m.request_focus(focus));
                }
            });
        if cancel || modal.should_close() {
            self.gallery = false;
        } else if let Some(id) = picked {
            self.choose_source(id);
            self.gallery = false;
            ctx.request_repaint();
        }
        if self.gallery {
            ctx.data_mut(|d| d.insert_temp(cursor_key, cursor.unwrap_or(0)));
        } else {
            ctx.memory_mut(|m| m.surrender_focus(focus));
            ctx.data_mut(|d| d.remove::<usize>(cursor_key));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, press, render};

    fn find(studio: &Studio, name: &str) -> usize {
        studio
            .loadout
            .scan
            .library
            .iter()
            .position(|src| src.title == name)
            .unwrap()
    }
    fn click_point(ctx: &Context, studio: &mut Studio, pos: Pos2) {
        let event = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        render(ctx, studio, vec![Event::PointerMoved(pos), event(true)]);
        render(ctx, studio, vec![event(false)]);
    }
    fn pick(ctx: &Context, studio: &mut Studio, name: &str) {
        render(ctx, studio, vec![]);
        let tile = ctx.read_response(tile_id(find(studio, name))).unwrap();
        click_point(ctx, studio, tile.rect.center());
    }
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
        let id = find(&editor, "crosshair7");
        let tile = ctx.read_response(tile_id(id)).unwrap();
        assert!(tile.rect.top() > editor.browse_anchor.bottom());
        assert!(tile.rect.left() >= editor.browse_anchor.left() - 3.);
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
        click(&ctx, &mut editor, "All");
        click(&ctx, &mut editor, "Favorites");
        assert_eq!(editor.collection, 5);
        assert_eq!(editor.collection_ids(5), vec![id]);
        assert_eq!(editor.search, "crosshair 7");
        click_icon(&mut editor, tile_id(id).with("star"));
        assert!(editor.collection_ids(5).is_empty());

        click_icon(&mut editor, Id::new("crosshair_gallery").with("clear"));
        assert!(editor.search.is_empty());
        editor.prefs.recent = vec!["crosshair7".into(), editor.src().title.clone()];
        click(&ctx, &mut editor, "Favorites");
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
        pick(&ctx, &mut editor, "None");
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

        browse(&ctx, &mut editor, "reactive");
        for name in ["crossanim_basic", "crossanim_basicOL", "crossanim_grad"] {
            assert!(ctx.read_response(tile_id(find(&editor, name))).is_some());
        }
        pick(&ctx, &mut editor, "crossanim_basic");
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
    fn dropdown_dismissal_and_keyboard_preview_do_not_assign() {
        let ctx = Context::default();
        style(&ctx);
        let mut editor = Studio::at(&ctx, None);
        let initial = editor.id;
        browse(&ctx, &mut editor, "crosshair7");
        click_point(&ctx, &mut editor, pos2(125., 270.));
        assert!(!editor.gallery);
        assert_eq!(editor.id, initial);
        browse(&ctx, &mut editor, "crosshair7");
        render(&ctx, &mut editor, vec![press(Key::Escape)]);
        assert!(!editor.gallery);
        assert_eq!(editor.id, initial);
        browse(&ctx, &mut editor, "crosshair7");
        let ids = matches(
            &editor.loadout.scan.library,
            &editor.collection_ids(0),
            "crosshair7",
        );
        assert!(ids.len() > COLUMNS);
        render(&ctx, &mut editor, vec![press(Key::ArrowDown)]);
        render(&ctx, &mut editor, vec![press(Key::Enter)]);
        assert_eq!(editor.id, ids[COLUMNS]);
        assert!(!editor.gallery);
        assert!(editor.loadout.pending.is_empty());
    }
    #[test]
    fn all_bundled_names_fit_the_compact_dropdown() {
        let ctx = Context::default();
        style(&ctx);
        let editor = Studio::at(&ctx, None);
        let _ = ctx.run(RawInput::default(), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                for &id in &editor.loadout.defaults {
                    let title = &editor.loadout.scan.library[id].title;
                    let g = caption(ui.painter(), title, ink(ui), 87.);
                    assert!(!g.elided && g.size().y <= TILE_HEIGHT - 40., "{title}");
                }
            });
        });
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
