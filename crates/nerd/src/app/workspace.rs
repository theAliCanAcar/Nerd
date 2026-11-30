use super::find::{SearchKind, home_path};
use super::typing::TerminalInput;
use super::widgets::*;
use super::*;

impl TerminalApp {
    pub(super) fn terminal(&mut self, ui: &mut Ui, palette: &Palette, events: &[Event]) {
        let active_id = self.tabs.get(self.active).map(|tab| tab.id);
        for tab in &mut self.tabs {
            if Some(tab.id) != active_id {
                tab.focus(false);
            }
        }
        self.drop_hint = None;
        let rect = ui.max_rect();
        if self.tabbed {
            if let Some(id) = self.tabs.get(self.active).map(|tab| tab.id) {
                self.paint_pane(ui, palette, events, rect, id);
            }
        } else {
            let layout = self.layout.clone();
            self.paint_node(ui, palette, events, rect, &layout);
        }
        let ctx = ui.ctx().clone();
        let released = ctx.input(|input| input.pointer.any_released());
        if released
            && let (Some(shell), Some((target, side))) =
                (self.dragging_pane.take(), self.drop_hint.take())
        {
            let split_id = self.next_split;
            self.next_split += 1;
            self.layout.move_beside(shell, target, side, split_id);
        }
        if let Some(request) = self.screen_request.take() {
            match request {
                ScreenRequest::Split { from, side_by_side } => {
                    self.split_from(&ctx, Some(from), side_by_side);
                }
                ScreenRequest::Close(id) => {
                    if let Some(index) = self.tabs.iter().position(|tab| tab.id == id) {
                        self.close_tab(&ctx, index);
                    }
                }
            }
        }
    }

    fn paint_node(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        events: &[Event],
        rect: egui::Rect,
        node: &Screens,
    ) {
        match node {
            Screens::Shell(id) => self.paint_pane(ui, palette, events, rect, *id),
            Screens::Split {
                id,
                side_by_side,
                ratio,
                first,
                second,
            } => {
                let (first_rect, bar, second_rect) = divide(rect, *side_by_side, *ratio);
                self.paint_node(ui, palette, events, first_rect, first);
                self.paint_node(ui, palette, events, second_rect, second);
                let line = if *side_by_side {
                    egui::Rect::from_center_size(bar.center(), egui::vec2(1.0, bar.height()))
                } else {
                    egui::Rect::from_center_size(bar.center(), egui::vec2(bar.width(), 1.0))
                };
                ui.painter().rect_filled(line, 0.0, palette.border);
                let response = ui.interact(bar, ui.id().with(("screen split", *id)), Sense::drag());
                if response.hovered() || response.dragged() {
                    ui.ctx().set_cursor_icon(if *side_by_side {
                        egui::CursorIcon::ResizeColumn
                    } else {
                        egui::CursorIcon::ResizeRow
                    });
                }
                if let Some(pointer) = response.interact_pointer_pos() {
                    let ratio = ratio_from_pointer(rect, *side_by_side, pointer);
                    self.layout.set_ratio(*id, ratio);
                }
            }
        }
    }

    fn paint_pane(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        events: &[Event],
        rect: egui::Rect,
        shell_id: usize,
    ) {
        let Some(index) = self.tabs.iter().position(|tab| tab.id == shell_id) else {
            return;
        };
        let active = index == self.active;
        // The pane title strip owns the top 26pt. The terminal surface starts
        // BELOW it: painting the grid over the full pane rect drew live output
        // on top of the bar (later paint = higher z), so the body is inset by
        // the bar height instead.
        let bar_h = rect.height().min(26.0);
        let header = egui::Rect::from_min_max(
            rect.left_top(),
            egui::pos2(rect.right(), rect.top() + bar_h),
        );
        let body = egui::Rect::from_min_max(header.left_bottom(), rect.max);
        // Solid, opaque fill: the terminal surface paints underneath this bar
        // (it fills the whole pane edge to edge), so a translucent background
        // would let live code scroll through the controls. Always use an
        // opaque chrome colour and cap it with a hairline divider.
        ui.painter().rect_filled(header, 0.0, palette.chrome);
        // Hairline divider under the bar (this egui build has no *_line_at).
        let y = header.bottom() + 0.5;
        ui.painter().line_segment(
            [egui::pos2(header.left(), y), egui::pos2(header.right(), y)],
            egui::Stroke::new(1.0, palette.border),
        );
        if active {
            ui.painter().rect_filled(
                egui::Rect::from_min_size(header.left_top(), egui::vec2(2.0, header.height())),
                0.0,
                palette.accent,
            );
        }
        let name = self.tabs[index].display_name();
        let tabbed = self.tabbed;
        let mut bar = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(header)
                .layout(Layout::right_to_left(Align::Center)),
        );
        bar.set_clip_rect(header);
        let close = chrome::mark(&mut bar, palette, Icon::Close, "Close this screen");
        let down = if !tabbed {
            Some(chrome::mark(
                &mut bar,
                palette,
                Icon::SplitDown,
                shortcut("Split down  ⌘⇧D", "Split down  Ctrl+Alt+D"),
            ))
        } else {
            None
        };
        let right = if !tabbed {
            Some(chrome::mark(
                &mut bar,
                palette,
                Icon::SplitRight,
                shortcut("Split right  ⌘D", "Split right  Ctrl+Shift+D"),
            ))
        } else {
            None
        };
        let used = close.rect.width()
            + right.as_ref().map(|r| r.rect.width()).unwrap_or(0.0)
            + down.as_ref().map(|r| r.rect.width()).unwrap_or(0.0)
            + 28.0;
        let room = ((header.width() - used) / 7.0).floor().max(4.0) as usize;
        let title = bar.painter().layout_no_wrap(
            elide(&name, room),
            egui::FontId::proportional(12.0),
            if active {
                palette.foreground
            } else {
                palette.muted
            },
        );
        let handle = bar.allocate_response(
            egui::vec2(bar.available_width().max(24.0), header.height()),
            Sense::click_and_drag(),
        );
        bar.painter().galley(
            egui::pos2(
                header.left() + 12.0,
                header.center().y - title.size().y * 0.5,
            ),
            title,
            if active {
                palette.foreground
            } else {
                palette.muted
            },
        );
        if handle.drag_started() && !tabbed {
            self.dragging_pane = Some(shell_id);
            self.activate(index);
        } else if handle.clicked() {
            self.activate(index);
        }
        if self.dragging_pane.is_some() {
            ui.ctx().request_repaint();
        }
        if self.dragging_pane == Some(shell_id) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if handle.hovered() && !tabbed {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            handle
                .clone()
                .on_hover_text("Drag onto another screen to move it");
        }
        if close.clicked() {
            self.screen_request = Some(ScreenRequest::Close(shell_id));
        } else if down.as_ref().is_some_and(|button| button.clicked()) {
            self.screen_request = Some(ScreenRequest::Split {
                from: shell_id,
                side_by_side: false,
            });
        } else if right.as_ref().is_some_and(|button| button.clicked()) {
            self.screen_request = Some(ScreenRequest::Split {
                from: shell_id,
                side_by_side: true,
            });
        }
        if let Some(pointer) = ui.ctx().input(|input| input.pointer.latest_pos())
            && self.dragging_pane.is_some()
            && self.dragging_pane != Some(shell_id)
            && rect.contains(pointer)
        {
            self.drop_hint = Some((shell_id, drop_side(rect, pointer)));
        }
        if let Some((target, side)) = self.drop_hint
            && target == shell_id
        {
            ui.painter().rect_filled(
                drop_zone(rect, side),
                6.0,
                palette.accent.gamma_multiply(0.28),
            );
        }
        let ctx = ui.ctx().clone();
        let grid = Geometry::new(ui, body, self.font_size);
        let response = ui.interact(
            body,
            ui.id().with(("shell surface", shell_id)),
            Sense::click_and_drag(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Other, true, "Terminal output")
        });
        response.context_menu(|ui| {
            let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == shell_id) else {
                return;
            };
            let selected = tab.selection.is_some();
            if ui.add_enabled(selected, Button::new("Copy")).clicked()
                && let (Some(session), Some(selection)) = (&tab.session, tab.selection)
            {
                let text = session.copy(selection.anchor, selection.end);
                if !text.is_empty() {
                    ui.ctx().copy_text(text);
                }
            }
            if ui.button("Paste").clicked() {
                ui.ctx().send_viewport_cmd(ViewportCommand::RequestPaste);
            }
            if ui.button("Select all").clicked()
                && let Some(session) = &tab.session
            {
                tab.selection = Some(grid::screen_selection(&session.snapshot()));
            }
        });
        if response.clicked() && self.search.is_some() {
            self.search = None;
            ctx.request_repaint();
        }
        let blocked = egui::Popup::is_any_open(&ctx)
            || self.search.is_some()
            || self.paste.is_some()
            || self.shortcuts_open
            || self.file_search.open
            || self.settings_open
            || self.read_output.is_some()
            || self.assistant.open
            || self.prompt.open
            || self.examples.open
            || self.pending_run.is_some()
            || self.labs.open
            || self.ai_preferences.wizard
            || self.commands.open
            || self.rename.is_some();
        if response.clicked() || (self.toolbar_focused && response.gained_focus()) {
            self.toolbar_focused = false;
        }
        if !blocked && !self.toolbar_focused {
            response.request_focus();
            ctx.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    response.id,
                    egui::EventFilter {
                        tab: true,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: true,
                    },
                )
            });
        }
        let focused = active && !blocked && !self.toolbar_focused && ctx.input(|i| i.focused);
        if response.clicked() {
            self.activate(index);
        }
        // Every screen owns its own "Jump to Latest" chip. The pill's geometry
        // is resolved before terminal input so a click on it never reaches the
        // shell as a mouse report; the chip itself is painted at the end of
        // this function, on top of the grid.
        let chip = {
            let reveal = ctx.animate_bool_with_time(
                egui::Id::new(("jump to latest", shell_id)),
                self.tabs[index].scrolled,
                0.16,
            );
            (reveal > 0.0).then(|| (Self::jump_chip_rect(body, reveal), reveal))
        };
        let tab = &mut self.tabs[index];
        tab.focus(focused);
        let mut restart = false;

        let scrolled = if let Some(session) = &tab.session {
            let dims = (grid.cols, grid.rows);
            let scale = ctx.pixels_per_point();
            let pixels = (
                (grid.width * scale).round() as u16,
                (grid.height * scale).round() as u16,
            );
            if (tab.size != dims || tab.cell_pixels != pixels) && !session.exited() {
                match session.resize_with_cell_size(dims.0, dims.1, pixels.0, pixels.1) {
                    Ok(()) => {
                        tab.size = dims;
                        tab.cell_pixels = pixels;
                        tab.selection = None;
                    }
                    Err(error) => {
                        tab.error = Some(format!("Could not resize the shell: {error:#}"))
                    }
                }
            }
            let mut snapshot = session.snapshot();
            let title: String = snapshot
                .title
                .as_deref()
                .unwrap_or_default()
                .chars()
                .filter(|c| !c.is_control())
                .take(140)
                .collect();
            if title != tab.title {
                tab.title = title;
                ctx.request_repaint();
            }
            let agent_rect = (focused && snapshot.scrollback_offset == 0 && !snapshot.exited)
                .then_some(snapshot.cursor)
                .flatten()
                .map(|cursor| grid::agent_rect(&grid, cursor));
            let pointer = ui.input(|i| i.pointer.hover_pos());
            let hover = pointer.is_some_and(|pos| body.contains(pos));
            if focused || hover {
                let shell_events: Vec<Event> = pane_events(events, body, focused, self.selecting)
                    .iter()
                    .filter(|event| {
                        let point = match event {
                            Event::PointerButton { pos, .. } | Event::PointerMoved(pos) => {
                                Some(*pos)
                            }
                            _ => None,
                        };
                        !point.is_some_and(|pos| {
                            agent_rect.is_some_and(|rect| rect.contains(pos))
                                || chip.is_some_and(|(rect, _)| rect.contains(pos))
                        })
                    })
                    .cloned()
                    .collect();
                let mut input_state = TerminalInput {
                    session: session.as_ref(),
                    selection: &mut tab.selection,
                    composition: &mut self.composition,
                    mouse_button: &mut self.mouse_button,
                    mouse_cell: &mut self.mouse_cell,
                    wheel: &mut self.wheel,
                    selecting: &mut self.selecting,
                    writable: !snapshot.exited,
                    pending_paste: &mut self.paste,
                    focus_cancel: &mut self.focus_cancel,
                    error: &mut tab.error,
                    used: &mut tab.used,
                    draft: &mut self.draft,
                };
                if input_state.process(&ctx, &shell_events, &grid, pointer, &snapshot) {
                    snapshot = session.snapshot();
                }
            }
            let found = self
                .search
                .as_ref()
                .and_then(|search| search.matches.get(search.index))
                .filter(|found| found.scrollback_offset == snapshot.scrollback_offset)
                .map(|found| (found.row, found.col, found.len));
            let cursor_shape = self.cursor_style.resolve(snapshot.cursor_shape);
            grid::paint(
                &ui.painter_at(body),
                &grid,
                &snapshot,
                palette,
                tab.selection,
                found,
                focused,
                cursor_shape,
            );
            if focused && !snapshot.exited {
                let (row, col) = snapshot.cursor.unwrap_or((0, 0));
                let pos =
                    grid.rect.min + egui::vec2(col as f32 * grid.width, row as f32 * grid.height);
                let cursor_rect = egui::Rect::from_min_size(pos, egui::vec2(1.0, grid.height));
                let converting = self.phrase.is_some() || self.phrase_job.is_some();
                let prose = converting || ai::looks_like_prose(&self.draft);
                if snapshot.scrollback_offset == 0
                    && let Some(mark) = snapshot
                        .cursor
                        .map(|cursor| grid::agent_rect(&grid, cursor))
                {
                    if prose {
                        let response = ui.interact(
                            mark,
                            ui.id().with(("turn into command", shell_id)),
                            Sense::click(),
                        );
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Button,
                                true,
                                "Turn this into a command",
                            )
                        });
                        grid::paint_stars(
                            &ui.painter_at(mark),
                            mark,
                            if converting {
                                palette.muted
                            } else {
                                palette.accent
                            },
                            palette.accent_surface,
                        );
                        let response = response.on_hover_text(if converting {
                            "Turning this into a command…"
                        } else {
                            "Turn this text into a command. The line stays as you typed it until you click."
                        });
                        if response.clicked() && !converting {
                            if self.ai_preferences.model().is_some() {
                                let line = std::mem::take(&mut self.draft);
                                let erasures = vec![0x7f; line.chars().count()];
                                let _ = session.write(&erasures);
                                self.phrase = Some(line);
                            } else {
                                self.ai_preferences.open_wizard();
                            }
                        }
                        if converting {
                            ctx.request_repaint_after(std::time::Duration::from_millis(120));
                        }
                    } else {
                        let response =
                            ui.interact(mark, ui.id().with(("ai agent", shell_id)), Sense::click());
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Ask Nerd!")
                        });
                        grid::paint_agent(
                            &ui.painter_at(mark),
                            mark,
                            palette.accent,
                            palette.accent_surface,
                        );
                        if response
                            .on_hover_text("Ask Nerd! Turn a task into command steps")
                            .clicked()
                        {
                            self.examples.summon();
                        }
                    }
                }
                ctx.output_mut(|output| {
                    output.ime = Some(egui::output::IMEOutput {
                        rect: cursor_rect,
                        cursor_rect,
                    })
                });
                if !self.composition.is_empty() {
                    let galley = ui.painter().layout_no_wrap(
                        self.composition.clone(),
                        grid.font.clone(),
                        palette.foreground,
                    );
                    let preedit = egui::Rect::from_min_size(pos, galley.size());
                    ui.painter().rect_filled(preedit, 2, palette.accent_surface);
                    ui.painter().galley(pos, galley, palette.foreground);
                }
            }
            if self.watch_failure
                && let Some(line) = labs::failure_line(&grid::plain_text(&snapshot))
            {
                self.failure = Some(format!(
                    "{line}\nA safer retry is to run the command with --help, or print the paths before changing anything."
                ));
                self.watch_failure = false;
            }
            if snapshot.exited {
                restart = exit_card(ui, body, palette, snapshot.exit_code);
            }
            snapshot.scrollback_offset > 0
        } else {
            restart = retry_card(ui, body, palette, tab.error.as_deref());
            false
        };
        if tab.scrolled != scrolled {
            tab.scrolled = scrolled;
            ctx.request_repaint();
        }

        // Each screen paints its own chip, clipped to that pane, so split and
        // tabbed layouts never share a single scroll affordance.
        if let Some((rect, reveal)) = chip {
            if Self::paint_jump_chip(ui, palette, rect, reveal, shell_id) {
                if let Some(session) = &tab.session {
                    session.scroll_to_bottom();
                }
                tab.selection = None;
            } else {
                ctx.request_repaint();
            }
        }

        if restart {
            let (id, size) = (tab.id, tab.size);
            let custom_title = tab.custom_title.take();
            self.tabs[index] = self.make_tab(&ctx, id, size);
            self.tabs[index].custom_title = custom_title;
            self.active = index;
            self.reset_interaction();
        }
    }

    pub(super) fn status_overlay(
        &mut self,
        ctx: &Context,
        palette: &Palette,
        sidebar: bool,
        terminal_rect: egui::Rect,
    ) -> Option<egui::Rect> {
        let tab = &mut self.tabs[self.active];
        if let Some(error) = tab.error.as_deref().filter(|_| tab.session.is_some()) {
            let left = if sidebar { SIDEBAR_WIDTH + 26.0 } else { 14.0 };
            egui::Area::new(egui::Id::new("shell error"))
                .anchor(egui::Align2::LEFT_BOTTOM, [left, -12.0])
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    Frame::new()
                        .fill(palette.chrome)
                        .stroke(Stroke::new(1.0, palette.border))
                        .corner_radius(10)
                        .inner_margin(12)
                        .show(ui, |ui| {
                            ui.label(RichText::new(elide(error, 58)).color(palette.error))
                                .on_hover_text(error);
                        });
                });
        }
        // Each pane draws its own chip inside paint_pane, so this overlay no
        // longer owns geometry. It keeps only the keyboard path: End returns
        // the focused screen to the newest output.
        let _ = terminal_rect;
        if !tab.scrolled {
            return None;
        }
        if ctx.input(|input| input.key_pressed(Key::End)) {
            if let Some(session) = &tab.session {
                session.scroll_to_bottom();
            }
            tab.selection = None;
        }
        None
    }

    /// Geometry of a pane's "Jump to Latest" pill, in screen space.
    ///
    /// Anchored to the bottom-centre of the pane body so every split and tab
    /// gets its own chip in its own frame of reference. `reveal` (0..=1) slides
    /// the pill up from below the pane edge and fades it in, which is the only
    /// motion in the app that tracks scroll state.
    fn jump_chip_rect(body: egui::Rect, reveal: f32) -> egui::Rect {
        let ease = egui::emath::ease_in_ease_out(reveal);
        let size = egui::vec2(132.0, 26.0);
        let slide = (1.0 - ease) * 10.0;
        let gutter = body.height().min(14.0);
        let center = egui::pos2(
            body.center().x,
            body.bottom() - gutter - slide - size.y * 0.5,
        );
        let mut rect = egui::Rect::from_center_size(center, size);
        // Keep the pill fully inside the pane even for short splits.
        let min = body.left() + 4.0;
        let max = body.right() - 4.0;
        if rect.right() > max {
            rect = rect.translate(egui::vec2(max - rect.right(), 0.0));
        }
        if rect.left() < min {
            rect = rect.translate(egui::vec2(min - rect.left(), 0.0));
        }
        rect
    }

    /// Paints one pane's pill and returns whether it was clicked.
    fn paint_jump_chip(
        ui: &Ui,
        palette: &Palette,
        rect: egui::Rect,
        reveal: f32,
        shell_id: usize,
    ) -> bool {
        let clip = ui.clip_rect().intersect(rect.expand(2.0));
        let painter = ui.painter().with_clip_rect(clip);
        let response = ui.interact(
            rect,
            egui::Id::new(("jump to latest", shell_id)),
            egui::Sense::click(),
        );
        let hovered = response.hovered();
        let alpha = (reveal * 255.0).round().clamp(0.0, 255.0) as u8;
        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let fill = palette.chrome.gamma_multiply(alpha as f32 / 255.0);
        let border = if hovered {
            palette.accent
        } else {
            palette.border
        };
        painter.rect_filled(
            rect,
            13.0,
            fill.gamma_multiply(egui::emath::lerp(1.0..=1.16, alpha as f32 / 255.0)),
        );
        painter.rect_stroke(
            rect,
            13.0,
            egui::Stroke::new(1.0, border.gamma_multiply(alpha as f32 / 255.0)),
            egui::StrokeKind::Inside,
        );
        // Chevron + label, centred as one group.
        let fg = palette.foreground.gamma_multiply(alpha as f32 / 255.0);
        let font = egui::FontId::proportional(11.5);
        let label = "Jump to Latest";
        let galley = painter.layout_no_wrap(label.to_owned(), font, fg);
        let chev_w = 9.0;
        let gap = 7.0;
        let content_w = chev_w + gap + galley.size().x;
        let left = rect.center().x - content_w * 0.5;
        let cy = rect.center().y;
        let chev_cx = left + chev_w * 0.5;
        let tip = egui::pos2(chev_cx, cy + 3.0);
        painter.line_segment(
            [egui::pos2(chev_cx - 4.0, cy - 2.5), tip],
            egui::Stroke::new(1.5, fg),
        );
        painter.line_segment(
            [tip, egui::pos2(chev_cx + 4.0, cy - 2.5)],
            egui::Stroke::new(1.5, fg),
        );
        painter.galley(
            egui::pos2(left + chev_w + gap, cy - galley.size().y * 0.5),
            galley,
            fg,
        );
        response.clicked()
    }

    pub(super) fn modal(&mut self, ctx: &Context) {
        if let Some(name) = &mut self.rename {
            let just_opened = std::mem::take(&mut self.rename_opened_this_frame);
            let response = Modal::new(egui::Id::new("rename session"))
                .frame(chrome::dialog_frame(theme::current(ctx)))
                .show(ctx, |ui| {
                    ui.set_min_width(300.0);
                    ui.heading("Rename session");
                    ui.label("Leave the name blank to use the shell title.");
                    let field = ui.add(
                        egui::TextEdit::singleline(name)
                            .hint_text("Session name")
                            .char_limit(64),
                    );
                    if std::mem::take(&mut self.focus_rename) {
                        field.request_focus();
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let save = ui.button("Save").clicked()
                            || (field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)));
                        (save, ui.button("Cancel").clicked())
                    })
                    .inner
                });
            if response.inner.0 {
                let title: String = name.trim().chars().filter(|c| !c.is_control()).collect();
                self.tabs[self.active].custom_title = (!title.is_empty()).then_some(title);
                self.rename = None;
            } else if response.inner.1 || (!just_opened && response.should_close()) {
                self.rename = None;
            }
        }
        if let Some(action) = self.commands.show(ctx) {
            self.action(ctx, action);
        }
        let tab = &self.tabs[self.active];
        let assistant = self.assistant.show(ctx, &self.ai_preferences, || {
            let session = tab.session.as_ref()?;
            Some(if let Some(selection) = tab.selection {
                session.copy(selection.anchor, selection.end)
            } else {
                grid::plain_text(&session.snapshot())
            })
        });
        if assistant.open_settings {
            self.settings_page = SettingsPage::Ai;
            self.settings_open = true;
        }
        if let Some(command) = assistant.insert_command {
            self.insert_command(command);
        }
        let context = {
            let tab = &self.tabs[self.active];
            tab.session.as_ref().map(|session| {
                if let Some(selection) = tab.selection {
                    session.copy(selection.anchor, selection.end)
                } else {
                    grid::plain_text(&session.snapshot())
                }
            })
        };
        let prompt = self
            .prompt
            .show(ctx, &self.ai_preferences, context.as_deref());
        if let Some(command) = prompt.insert {
            self.insert_command(command);
        }
        if prompt.open_assistant {
            self.assistant.summon();
        }
        if prompt.open_settings {
            self.settings_page = SettingsPage::Ai;
            self.settings_open = true;
        }
        let example_context = context.clone();
        let examples = self
            .examples
            .show(ctx, &self.ai_preferences, example_context.as_deref());
        if let Some(command) = examples.run {
            self.queue_run(command);
        }
        if let Some(command) = self.pending_run.clone() {
            let palette = theme::current(ctx);
            let reason = self
                .pending_reason
                .clone()
                .filter(|reason| !reason.is_empty())
                .unwrap_or_else(|| "Run this command?".to_owned());
            let mut decision = None;
            let response = Modal::new(egui::Id::new("confirm run"))
                .frame(chrome::dialog_frame(palette).fill(palette.warning_surface))
                .show(ctx, |ui| {
                    ui.set_min_width(320.0);
                    ui.heading("Review command");
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(&reason)
                            .font(egui::FontId::monospace(13.0))
                            .color(palette.foreground),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("$ {command}"))
                            .font(egui::FontId::monospace(13.0))
                            .color(palette.foreground),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Yes, run it").clicked() {
                            decision = Some(true);
                        }
                        if ui.button("No").clicked()
                            || ui.input(|input| input.key_pressed(Key::Escape))
                        {
                            decision = Some(false);
                        }
                    });
                });
            match decision {
                Some(true) => {
                    self.pending_run = None;
                    self.pending_reason = None;
                    self.finish_run(command);
                }
                Some(false) => {
                    self.pending_run = None;
                    self.pending_reason = None;
                }
                None => {}
            }
            if response.should_close() && decision.is_none() {
                self.pending_run = None;
                self.pending_reason = None;
            }
        }
        if examples.settings {
            self.settings_page = SettingsPage::Ai;
            self.settings_open = true;
        }
        if self.settings_open {
            let response = Modal::new(egui::Id::new("settings modal"))
                .frame(chrome::dialog_frame(theme::current(ctx)))
                .show(ctx, |ui| {
                    self.settings(ui);
                    ui.add_space(6.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.button("Done").clicked()
                    })
                    .inner
                });
            if response.inner || response.should_close() {
                self.settings_open = false;
            }
        }
        if self.file_search.open {
            let mut chosen = None;
            let mut close = false;
            self.file_search.poll();
            let _response = Modal::new(egui::Id::new("find path"))
                .frame(chrome::dialog_frame(theme::current(ctx)))
                .show(ctx, |ui| {
                    ui.set_width((ctx.content_rect().width() - 88.0).clamp(300.0, 520.0));
                    let dialog_height = (ctx.content_rect().height() - 72.0).clamp(220.0, 480.0);
                    ui.set_min_height(dialog_height);
                    ui.heading("Find a file or folder");
                    ui.horizontal(|ui| {
                        let field = ui.add(
                            egui::TextEdit::singleline(&mut self.file_search.query)
                                .hint_text("Name · /ai for smart search")
                                .desired_width(330.0),
                        );
                        if std::mem::take(&mut self.file_search.focus) {
                            field.request_focus();
                        }
                        let mut kind = self.file_search.kind.clone();
                        egui::ComboBox::from_id_salt("find kind")
                            .width(110.0)
                            .selected_text(kind.label())
                            .show_ui(ui, |ui| {
                                for choice in
                                    [SearchKind::All, SearchKind::Files, SearchKind::Folders]
                                {
                                    ui.selectable_value(&mut kind, choice.clone(), choice.label());
                                }
                            });
                        self.file_search.kind = kind;
                        self.file_search.sync(ctx, self.ai_preferences.route());
                    });
                    ui.add_space(6.0);
                    if let Some(message) = &self.file_search.smart_message {
                        ui.label(message);
                    }
                    if self.file_search.pending {
                        ui.spinner();
                        ui.label("Searching…");
                    } else if self.file_search.query.trim().chars().count() >= 2 {
                        ui.label(format!("{} found", self.file_search.hits.len()));
                    }
                    let results_height = (dialog_height - 120.0).clamp(90.0, 280.0);
                    egui::ScrollArea::vertical()
                        .max_height(results_height)
                        .min_scrolled_height(results_height)
                        .show(ui, |ui| {
                            ui.set_min_height(results_height);
                            if self.file_search.query.trim().chars().count() < 2 {
                                ui.label(
                                "Type at least two letters. ↑ and ↓ move, Enter inserts the path.",
                            );
                            } else if self.file_search.hits.is_empty() && !self.file_search.pending
                            {
                                ui.label("Nothing matches that name.");
                            }
                            let count = self.file_search.hits.len();
                            if count > 0 {
                                self.file_search.selected =
                                    self.file_search.selected.min(count - 1);
                            }
                            for (index, path) in self.file_search.hits.iter().enumerate() {
                                let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
                                let parent = home_path(
                                    path.trim_end_matches(name).trim_end_matches(['/', '\\']),
                                );
                                let kind = if std::path::Path::new(path).is_dir() {
                                    "Folder"
                                } else {
                                    "File"
                                };
                                let label = if parent.is_empty() {
                                    format!("{name}  ·  {kind}")
                                } else {
                                    format!("{name}  ·  {kind}\n{parent}")
                                };
                                let response =
                                    ui.selectable_label(index == self.file_search.selected, label);
                                response.context_menu(|ui| {
                                    if ui.button("Copy path").clicked() {
                                        ui.ctx().copy_text(path.clone());
                                    }
                                });
                                if response.hovered() {
                                    self.file_search.selected = index;
                                }
                                if response.on_hover_text(path).clicked() {
                                    chosen = Some(path.clone());
                                }
                            }
                            let move_down = ui.input(|input| input.key_pressed(Key::ArrowDown));
                            let move_up = ui.input(|input| input.key_pressed(Key::ArrowUp));
                            let accept = ui.input(|input| input.key_pressed(Key::Enter));
                            if move_down && count > 0 {
                                self.file_search.selected =
                                    (self.file_search.selected + 1).min(count - 1);
                            } else if move_up && self.file_search.selected > 0 {
                                self.file_search.selected -= 1;
                            } else if accept && count > 0 {
                                chosen =
                                    Some(self.file_search.hits[self.file_search.selected].clone());
                            }
                        });
                    ui.add_space(6.0);
                    close = ui.button("Close").clicked()
                        || ui.input(|input| input.key_pressed(Key::Escape));
                });
            if let Some(path) = chosen {
                self.insert_command(shell_quote(&path));
                self.file_search.open = false;
                self.file_search.cancel_smart();
            } else if close {
                self.file_search.open = false;
                self.file_search.cancel_smart();
            }
        }
        if self.file_search.open
            && let Some(query) = self.file_search.pending_smart.clone()
        {
            let route = self.ai_preferences.route();
            let palette = theme::current(ctx);
            let mut send = false;
            let mut cancel = false;
            let _response = Modal::new(egui::Id::new("confirm smart search"))
                .frame(chrome::dialog_frame(palette))
                .show(ctx, |ui| {
                    ui.set_min_width(360.0);
                    ui.heading("Search with AI?");
                    ui.add_space(8.0);
                    ui.label("This text will be sent to the configured AI provider:");
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(&query)
                            .font(egui::FontId::monospace(13.0))
                            .color(palette.foreground),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        send = ui.button("Send query").clicked();
                        cancel = ui.button("Cancel").clicked()
                            || ui.input(|input| input.key_pressed(Key::Escape));
                    });
                });
            if send {
                self.file_search.send_smart(ctx, route, query);
            } else if cancel {
                self.file_search.cancel_smart();
            }
        }
        if self.shortcuts_open {
            let response = Modal::new(egui::Id::new("shortcuts modal"))
                .frame(chrome::dialog_frame(theme::current(ctx)))
                .show(ctx, |ui| {
                    ui.set_min_width(300.0);
                    ui.heading("Keyboard shortcuts");
                    ui.add_space(8.0);
                    shortcut_list(ui);
                    ui.add_space(10.0);
                    ui.button("Done").clicked()
                });
            if response.inner || response.should_close() {
                self.shortcuts_open = false;
            }
        }
        if let Some(text) = &self.read_output {
            let focus_output = std::mem::take(&mut self.focus_output);
            let response = Modal::new(egui::Id::new("visible output modal"))
                .frame(chrome::dialog_frame(theme::current(ctx)))
                .show(ctx, |ui| {
                    let width = (ctx.content_rect().width() - 48.0).clamp(260.0, 610.0);
                    ui.set_width(width);
                    ui.heading("Visible Terminal Output");
                    ui.add_space(4.0);
                    let height = (ctx.content_rect().height() - 126.0).clamp(60.0, 330.0);
                    egui::ScrollArea::vertical()
                        .max_height(height)
                        .show(ui, |ui| {
                            let mut output = text.as_str();
                            let field = ui.add(
                                egui::TextEdit::multiline(&mut output)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width(width)
                                    .hint_text("No visible output"),
                            );
                            field.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::WidgetType::TextEdit,
                                    true,
                                    "Read-only terminal output",
                                )
                            });
                            if focus_output {
                                field.request_focus();
                            }
                        });
                    ui.add_space(6.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let done = ui.button("Done").clicked();
                        if ui
                            .add_enabled(!text.is_empty(), Button::new("Copy Output"))
                            .clicked()
                        {
                            ctx.copy_text(text.clone());
                        }
                        done
                    })
                    .inner
                });
            if response.inner || response.should_close() {
                self.read_output = None;
            }
        }
        if let Some(text) = &self.paste {
            let pasted = text.clone();
            self.labs.explain_paste(ctx, &self.ai_preferences, &pasted);
            self.labs.poll_paste();
            let note = self.labs.paste_note.clone();
            let tab = elide(&self.tabs[self.active].display_name(), 26);
            let focus_cancel = std::mem::take(&mut self.focus_cancel);
            let response = Modal::new(egui::Id::new("paste modal"))
                .frame(chrome::dialog_frame(theme::current(ctx)))
                .show(ctx, |ui| {
                ui.set_width(360.0);
                ui.heading(format!("Paste lines into {tab}?"));
                ui.label("Line breaks can run commands in this shell. Nothing is sent until you press Paste Lines.");
                if let Some(note) = &note {
                    ui.add_space(4.0);
                    ui.label(note);
                } else {
                    ui.label("Reading each line…");
                }
                ui.add_space(5.0);
                let preview: String = text.chars().take(1200).collect();
                egui::ScrollArea::vertical()
                    .max_height(150.0)
                    .show(ui, |ui| {
                        ui.monospace(&preview);
                        if preview.len() < text.len() {
                            ui.label("Preview shortened");
                        }
                    });
                ui.add_space(7.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let paste = ui.button("Paste Lines");
                    let cancel = ui.button("Cancel");
                    if focus_cancel {
                        cancel.request_focus();
                    }
                    (cancel.clicked(), paste.clicked())
                })
                .inner
            });
            if response.inner.1 {
                self.labs.paste_note = None;
                self.labs.paste_job = None;
                if let (Some(session), Some(text)) =
                    (&self.tabs[self.active].session, self.paste.take())
                {
                    match session.paste(&text) {
                        Ok(()) => {
                            session.scroll_to_bottom();
                            self.tabs[self.active].selection = None;
                        }
                        Err(error) => {
                            self.tabs[self.active].error =
                                Some(format!("Could not paste: {error:#}"))
                        }
                    }
                }
            } else if response.inner.0 || response.should_close() {
                self.paste = None;
                self.labs.paste_note = None;
                self.labs.paste_job = None;
            }
        }
        if self.ai_preferences.wizard {
            let response = Modal::new(egui::Id::new("model wizard"))
                .frame(chrome::dialog_frame(theme::current(ctx)))
                .show(ctx, |ui| self.ai_preferences.wizard(ui));
            if response.inner {
                // Saved from the last step. Persistence happens with the rest of the settings.
            }
            if response.should_close() {
                self.ai_preferences.wizard = false;
            }
        }
        if self.labs.open {
            let sessions: Vec<(String, String)> = self
                .tabs
                .iter()
                .map(|tab| {
                    let text = tab
                        .session
                        .as_ref()
                        .map(|session| grid::plain_text(&session.snapshot()))
                        .unwrap_or_default();
                    (tab.display_name(), text)
                })
                .collect();
            let history = self.examples.history.clone();
            let undo = self.last_undo.clone();
            let failure = self.failure.clone();
            let response = Modal::new(egui::Id::new("labs"))
                .frame(chrome::dialog_frame(theme::current(ctx)))
                .show(ctx, |ui| {
                    ui.set_width((ctx.content_rect().width() - 48.0).clamp(320.0, 560.0));
                    self.labs.show(
                        ui,
                        &self.ai_preferences,
                        &sessions,
                        &history,
                        undo.as_deref(),
                        failure.as_deref(),
                    );
                    ui.add_space(8.0);
                    ui.button("Done").clicked()
                });
            if response.inner || response.should_close() {
                self.labs.open = false;
            }
        }
    }
}

fn divide(
    rect: egui::Rect,
    side_by_side: bool,
    ratio: f32,
) -> (egui::Rect, egui::Rect, egui::Rect) {
    let gap = 5.0;
    let ratio = if side_by_side {
        fit_ratio(rect.width(), ratio, 160.0)
    } else {
        fit_ratio(rect.height(), ratio, 120.0)
    };
    if side_by_side {
        let x = rect.left() + rect.width() * ratio;
        (
            rect.with_max_x(x - gap / 2.0),
            egui::Rect::from_min_max(
                egui::pos2(x - gap / 2.0, rect.top()),
                egui::pos2(x + gap / 2.0, rect.bottom()),
            ),
            rect.with_min_x(x + gap / 2.0),
        )
    } else {
        let y = rect.top() + rect.height() * ratio;
        (
            rect.with_max_y(y - gap / 2.0),
            egui::Rect::from_min_max(
                egui::pos2(rect.left(), y - gap / 2.0),
                egui::pos2(rect.right(), y + gap / 2.0),
            ),
            rect.with_min_y(y + gap / 2.0),
        )
    }
}

fn ratio_from_pointer(rect: egui::Rect, side_by_side: bool, pointer: egui::Pos2) -> f32 {
    let (span, offset) = if side_by_side {
        (rect.width(), pointer.x - rect.left())
    } else {
        (rect.height(), pointer.y - rect.top())
    };
    fit_ratio(
        span,
        offset / span.max(1.0),
        if side_by_side { 160.0 } else { 120.0 },
    )
}

fn fit_ratio(span: f32, ratio: f32, min_px: f32) -> f32 {
    if span <= min_px * 2.0 {
        0.5
    } else {
        let min = min_px / span;
        ratio.clamp(min, 1.0 - min)
    }
}

fn pane_events(events: &[Event], body: egui::Rect, keys: bool, selecting: bool) -> Vec<Event> {
    events
        .iter()
        .filter(|event| match event {
            Event::Key { .. } | Event::Text(_) | Event::Ime(_) => keys,
            Event::PointerButton { pos, pressed, .. } => body.contains(*pos) || (!pressed && keys),
            Event::PointerMoved(pos) => body.contains(*pos) || (keys && selecting),
            Event::MouseWheel { .. } => true,
            _ => false,
        })
        .cloned()
        .collect()
}

fn drop_side(rect: egui::Rect, pointer: egui::Pos2) -> DropSide {
    let x = (pointer.x - rect.left()) / rect.width().max(1.0);
    let y = (pointer.y - rect.top()) / rect.height().max(1.0);
    if (x - 0.5).abs() > (y - 0.5).abs() {
        if x < 0.5 {
            DropSide::Left
        } else {
            DropSide::Right
        }
    } else if y < 0.5 {
        DropSide::Above
    } else {
        DropSide::Below
    }
}

fn drop_zone(rect: egui::Rect, side: DropSide) -> egui::Rect {
    match side {
        DropSide::Left => rect.with_max_x(rect.center().x),
        DropSide::Right => rect.with_min_x(rect.center().x),
        DropSide::Above => rect.with_max_y(rect.center().y),
        DropSide::Below => rect.with_min_y(rect.center().y),
    }
}
