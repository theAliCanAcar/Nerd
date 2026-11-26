use super::widgets::*;
use super::*;

impl TerminalApp {
    pub(super) fn idle_tip(&mut self, ctx: &Context, palette: &Palette, eligible: bool) {
        const UNIX_TIPS: [(&str, &str); 10] = [
            ("pwd", "See the folder you are working in."),
            ("ls -la", "List files, including hidden ones."),
            (
                "git status --short",
                "See which project files have changed.",
            ),
            ("git branch --show-current", "Check the current Git branch."),
            ("git log -5 --oneline", "Review the five latest commits."),
            ("df -h", "Check available disk space."),
            ("whoami", "See which account is running this shell."),
            ("date", "Check the system date and time."),
            (
                "find . -maxdepth 2 -type f | head -20",
                "Preview files near the current folder.",
            ),
            ("du -sh .", "Check the current folder's total size."),
        ];
        const WINDOWS_TIPS: [(&str, &str); 10] = [
            ("Get-Location", "See the folder you are working in."),
            ("Get-ChildItem -Force", "List files, including hidden ones."),
            (
                "git status --short",
                "See which project files have changed.",
            ),
            ("git branch --show-current", "Check the current Git branch."),
            ("git log -5 --oneline", "Review the five latest commits."),
            (
                "Get-PSDrive -PSProvider FileSystem",
                "Check available disk space.",
            ),
            (
                "$PSVersionTable.PSVersion",
                "Check your PowerShell version.",
            ),
            ("Get-Date", "Check the system date and time."),
            (
                "Get-ChildItem -File | Measure-Object",
                "Count files in the current folder.",
            ),
            (
                "Get-ChildItem -Directory | Select-Object Name",
                "List the folders here.",
            ),
        ];

        self.idle_tip_rect = None;
        if !eligible {
            self.idle_tip_started = None;
            return;
        }

        let now = ctx.input(|input| input.time);
        if self.idle_tip_added_until.is_some_and(|until| now >= until) {
            self.idle_tip_added_until = None;
            self.idle_tip_started = None;
            self.last_activity = now;
        }
        let idle_for = now - self.last_activity;
        let showing_added = self.idle_tip_added_until.is_some_and(|until| now < until);
        if idle_for < IDLE_TIP_DELAY && !showing_added {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                (IDLE_TIP_DELAY - idle_for).max(0.1),
            ));
            self.idle_tip_started = None;
            return;
        }

        let started = *self
            .idle_tip_started
            .get_or_insert(self.last_activity + IDLE_TIP_DELAY);
        let tips = if cfg!(windows) {
            &WINDOWS_TIPS
        } else {
            &UNIX_TIPS
        };
        let (command, description) = tips[self.idle_tip_index % tips.len()];
        let typing_duration = command.chars().count() as f64 * 0.035;
        let entrance_duration = 0.22;
        let hold_duration = 3.5;
        let fade_duration = 0.25;
        let elapsed = now - started;
        if elapsed >= typing_duration + hold_duration + fade_duration {
            self.idle_tip_index = (self.idle_tip_index + 1) % tips.len();
            self.idle_tip_started = Some(now);
            ctx.request_repaint_after(std::time::Duration::from_millis(35));
            return;
        }

        let visible_chars = ((elapsed / 0.035).floor() as usize).min(command.chars().count());
        let prefix: String = command.chars().take(visible_chars).collect();
        let exit_alpha = if elapsed > typing_duration + hold_duration {
            (1.0 - (elapsed - typing_duration - hold_duration) / fade_duration) as f32
        } else {
            1.0
        };
        let alpha = exit_alpha
            .min((elapsed / entrance_duration) as f32)
            .clamp(0.0, 1.0);
        let command_line = if visible_chars < command.chars().count() {
            format!("{prefix}▍")
        } else {
            prefix
        };
        let index = self.idle_tip_index % tips.len() + 1;
        let width = (ctx.content_rect().width() - 48.0).clamp(250.0, 350.0);

        // The action lives in its own pill anchored above the prompt, so it is
        // reachable without hunting through the tip card's text rows.
        let mut add_to_line = false;
        egui::Area::new(egui::Id::new("idle command tip action"))
            .anchor(egui::Align2::LEFT_BOTTOM, [18.0, -64.0])
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let label = if showing_added { "Added" } else { "Add to line" };
                let (rect, response) = ui.allocate_exact_size(egui::vec2(132.0, 34.0), Sense::click());
                if response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                add_to_line = response.clicked();
                let fill = if showing_added {
                    palette.accent_surface.gamma_multiply(alpha)
                } else {
                    palette.accent.gamma_multiply(alpha)
                };
                ui.painter().rect_filled(rect, 17.0, fill);
                ui.painter().rect_stroke(
                    rect,
                    17.0,
                    Stroke::new(1.0, palette.border.gamma_multiply(alpha)),
                    egui::StrokeKind::Inside,
                );
                let text_color = if showing_added {
                    palette.foreground.gamma_multiply(alpha)
                } else {
                    Color32::from_black_alpha(255).gamma_multiply(alpha)
                };
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(13.0),
                    text_color,
                );
            });

        let response = egui::Area::new(egui::Id::new("idle command tip"))
            .anchor(
                egui::Align2::RIGHT_BOTTOM,
                [-18.0, -54.0 - (1.0 - alpha) * 8.0],
            )
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(palette.chrome.gamma_multiply(alpha))
                    .stroke(Stroke::new(1.0, palette.border.gamma_multiply(alpha)))
                    .inner_margin(Margin::symmetric(14, 11))
                    .corner_radius(12)
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.horizontal(|ui| {
                            let (mark, _) =
                                ui.allocate_exact_size(egui::vec2(28.0, 28.0), Sense::hover());
                            ui.painter().rect_filled(
                                mark,
                                8.0,
                                palette.accent_surface.gamma_multiply(alpha),
                            );
                            chrome::draw_glasses(
                                ui.painter(),
                                mark.center(),
                                0.48,
                                palette.accent.gamma_multiply(alpha),
                            );
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("SAFE COMMAND TIP")
                                            .size(9.0)
                                            .strong()
                                            .color(palette.muted.gamma_multiply(alpha)),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(format!("{index:02} / 10"))
                                                .size(9.0)
                                                .color(palette.muted.gamma_multiply(alpha)),
                                        );
                                    });
                                });
                                ui.label(
                                    RichText::new(command_line)
                                        .font(egui::FontId::monospace(13.0))
                                        .color(palette.foreground.gamma_multiply(alpha)),
                                );
                            });
                        });
                        ui.add_space(5.0);
                        ui.label(
                            RichText::new(description)
                                .size(11.0)
                                .color(palette.muted.gamma_multiply(alpha)),
                        );
                        ui.label(
                            RichText::new("Adds to the prompt only · press Enter when ready")
                                .size(9.0)
                                .color(palette.muted.gamma_multiply(alpha)),
                        );
                    });
            });
        self.idle_tip_rect = Some(response.response.rect);
        if response.response.hovered() && elapsed >= typing_duration {
            // Keep the current tip available while the user moves to its action.
            self.idle_tip_started = Some(now - typing_duration);
        }
        if add_to_line {
            if let Some(tab) = self.tabs.get_mut(self.active) {
                if let Some(session) = &tab.session {
                    match session.paste(command) {
                        Ok(()) => {
                            self.last_activity = now;
                            self.idle_tip_started = Some(now - typing_duration);
                            self.idle_tip_added_until = Some(now + 1.0);
                        }
                        Err(error) => {
                            tab.error =
                                Some(format!("Could not add the command to the line: {error:#}"));
                        }
                    }
                }
            }
        }

        let next_frame = if elapsed < typing_duration {
            35
        } else if elapsed < typing_duration + hold_duration {
            ((typing_duration + hold_duration - elapsed) * 1000.0).max(35.0) as u64
        } else {
            35
        };
        ctx.request_repaint_after(std::time::Duration::from_millis(next_frame));
    }

    pub(super) fn sidebar(&mut self, ctx: &Context, palette: &Palette) {
        let reveal_session = std::mem::take(&mut self.reveal_session);
        let mut activate = None;
        let mut close = None;
        let mut rename = None;
        egui::SidePanel::left("sessions sidebar")
            .exact_width(SIDEBAR_WIDTH)
            .resizable(false)
            .frame(Frame::new().fill(palette.sidebar).inner_margin(16))
            .show(ctx, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (mark, response) =
                        ui.allocate_exact_size(egui::vec2(42.0, 42.0), Sense::hover());
                    let hover = ui.ctx().animate_bool_with_time(
                        response.id.with("sidebar brand hover"),
                        response.hovered(),
                        0.2,
                    );
                    let logo_rect = mark.translate(egui::vec2(0.0, -hover * 1.0));
                    ui.painter().rect_filled(
                        logo_rect,
                        12.0,
                        palette
                            .accent_surface
                            .lerp_to_gamma(palette.selection, hover * 0.3),
                    );
                    ui.painter().rect_stroke(
                        logo_rect,
                        12.0,
                        Stroke::new(1.0, palette.accent.gamma_multiply(0.35 + hover * 0.45)),
                        egui::StrokeKind::Inside,
                    );
                    chrome::draw_glasses(
                        ui.painter(),
                        logo_rect.center(),
                        1.0 + hover * 0.08,
                        palette.accent,
                    );
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Nerd").font(theme::emphasis(18.0)));
                        ui.label(
                            RichText::new("TERMINAL STUDIO")
                                .size(9.0)
                                .color(palette.muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let credit = ui.add(
                            egui::Label::new(
                                RichText::new("by crawn.ai").size(11.0).color(palette.muted),
                            )
                            .sense(Sense::click()),
                        );
                        if credit.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if credit.clicked() {
                            crate::ai::open_link("https://crawn.ai");
                        }
                    });
                });
                ui.add_space(24.0);
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(ui.available_width(), 42.0), Sense::click());
                ui.painter().rect(
                    rect,
                    11.0,
                    palette.action,
                    Stroke::new(1.0, palette.action),
                    egui::StrokeKind::Inside,
                );
                chrome::draw_icon(
                    ui,
                    rect.left_center() + egui::vec2(16.0, 0.0),
                    Icon::Plus,
                    palette.action_text,
                );
                ui.painter().text(
                    rect.left_center() + egui::vec2(28.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    "New session",
                    theme::emphasis(14.0),
                    palette.action_text,
                );
                if response
                    .on_hover_text(shortcut("⌘T", "Ctrl+Shift+T"))
                    .clicked()
                {
                    self.new_tab(ctx);
                }
                ui.add_space(25.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Sessions")
                            .size(10.0)
                            .strong()
                            .color(palette.muted),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let label = if self.tabbed {
                            "Side by side"
                        } else {
                            "One shell"
                        };
                        let (rect, response) =
                            ui.allocate_exact_size(egui::vec2(112.0, 28.0), Sense::click());
                        let hovered = response.hovered();
                        if hovered {
                            ui.painter().rect_filled(rect, 8.0, palette.accent_surface);
                        }
                        let color = if hovered {
                            palette.accent
                        } else {
                            palette.foreground
                        };
                        chrome::draw_icon(
                            ui,
                            rect.left_center() + egui::vec2(14.0, 0.0),
                            if self.tabbed {
                                Icon::SplitRight
                            } else {
                                Icon::Terminal
                            },
                            color,
                        );
                        ui.painter().text(
                            rect.left_center() + egui::vec2(26.0, 0.0),
                            egui::Align2::LEFT_CENTER,
                            label,
                            egui::FontId::proportional(12.0),
                            color,
                        );
                        if response
                            .on_hover_text(if self.tabbed {
                                "Show several shells at once"
                            } else {
                                "Show one shell at a time"
                            })
                            .clicked()
                        {
                            self.tabbed = !self.tabbed;
                        }
                    });
                });
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .id_salt("session rows")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (index, tab) in self.tabs.iter().enumerate() {
                            let active = index == self.active;
                            let title = tab.display_name();
                            ui.push_id(tab.id, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    let item = chrome::control(
                                        ui,
                                        palette,
                                        ui.available_width() - 36.0,
                                        Icon::Terminal,
                                        &title,
                                        Some(active),
                                    )
                                    .on_hover_text(format!(
                                        "{title}\nDouble-click or right-click to rename"
                                    ));
                                    if active && reveal_session {
                                        item.scroll_to_me_animation(
                                            None,
                                            egui::style::ScrollAnimation::none(),
                                        );
                                    }
                                    if item.clicked() {
                                        activate = Some(index);
                                    }
                                    if item.double_clicked() {
                                        rename = Some(index);
                                    }
                                    item.context_menu(|ui| {
                                        if ui.button("Rename session…").clicked() {
                                            rename = Some(index);
                                            ui.close();
                                        }
                                    });
                                    if chrome::control(
                                        ui,
                                        palette,
                                        34.0,
                                        Icon::Close,
                                        &format!("Close {title}"),
                                        None,
                                    )
                                    .clicked()
                                    {
                                        close = Some(index);
                                    }
                                });
                            });
                        }
                    });
            });
        if let Some(index) = rename {
            self.activate(index);
            self.rename = Some(self.tabs[index].display_name());
            self.focus_rename = true;
            self.rename_opened_this_frame = true;
        } else if let Some(index) = close {
            self.close_tab(ctx, index);
        } else if let Some(index) = activate {
            self.activate(index);
            self.toolbar_focused = false;
            self.search = None;
        }
    }

    pub(super) fn toolbar_actions(&mut self, ui: &mut Ui, palette: &Palette) {
        if chrome::mark(
            ui,
            palette,
            Icon::Settings,
            shortcut("Settings  ⌘,", "Settings  Ctrl+,"),
        )
        .clicked()
        {
            self.action(ui.ctx(), Action::Settings);
        }
        if ui.ctx().content_rect().width() >= SIDEBAR_MIN_WINDOW {
            let title = if self.sidebar_visible {
                "Hide Sidebar"
            } else {
                "Show Sidebar"
            };
            if chrome::mark(ui, palette, Icon::Sidebar, title).clicked() {
                self.action(ui.ctx(), Action::ToggleSidebar);
            }
        }
    }

    pub(super) fn toolbar(&mut self, ctx: &Context, palette: &Palette) {
        let mut add = false;
        egui::TopBottomPanel::top("workspace toolbar")
            .frame(chrome_frame(palette, Margin::symmetric(16, 8)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.set_height(44.0);
                    let active = &self.tabs[self.active];
                    let (icon, _) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), Sense::hover());
                    chrome::draw_icon(ui, icon.center(), Icon::Terminal, palette.accent);
                    ui.add_space(4.0);
                    ui.label(RichText::new(active.display_name()).font(theme::emphasis(14.0)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.toolbar_actions(ui, palette);
                        if !self.sidebar_visible
                            || ui.ctx().content_rect().width() < SIDEBAR_MIN_WINDOW
                        {
                            ui.separator();
                            add = chrome::mark(
                                ui,
                                palette,
                                Icon::Plus,
                                shortcut("New session  ⌘T", "New session  Ctrl+Shift+T"),
                            )
                            .clicked();
                        }
                    });
                });
            });
        if add {
            self.new_tab(ctx);
        }
    }

    pub(super) fn settings(&mut self, ui: &mut Ui) {
        let width = (ui.ctx().content_rect().width() - 48.0).clamp(320.0, 510.0);
        ui.set_width(width);
        chrome::brand(ui);
        ui.add_space(10.0);
        ui.label(RichText::new("Settings").font(theme::emphasis(16.0)));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            for (page, title) in [
                (SettingsPage::Appearance, "Appearance"),
                (SettingsPage::Ai, "AI"),
                (SettingsPage::Shortcuts, "Shortcuts"),
            ] {
                ui.selectable_value(&mut self.settings_page, page, title);
            }
        });
        ui.separator();
        let panel_height = (ui.ctx().content_rect().height() - 160.0).max(80.0);
        egui::ScrollArea::vertical().max_height(panel_height).show(ui, |ui| {
            ui.add_space(4.0);
            match self.settings_page {
                SettingsPage::Appearance => {
                    setting_title(ui, "Theme", "Choose how the window and terminal look.");
                    ui.horizontal(|ui| {
                        for (mode, label) in [(ThemePreference::System, "System"), (ThemePreference::Light, "Light"), (ThemePreference::Dark, "Dark")] {
                            if ui.selectable_value(&mut self.preference, mode, label).changed() {
                                ui.ctx().set_theme(mode);
                            }
                        }
                    });
                    ui.add_space(12.0);
                    setting_title(ui, "Terminal text size", "Applies to every session.");
                    ui.horizontal(|ui| {
                        ui.add(egui::Slider::new(&mut self.font_size, MIN_FONT_SIZE..=MAX_FONT_SIZE).integer().suffix(" pt"));
                        if ui.button("Reset").clicked() {
                            self.font_size = FONT_SIZE;
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label("Cursor");
                        egui::ComboBox::from_id_salt("cursor preference").selected_text(self.cursor_style.label()).show_ui(ui, |ui| {
                            for style in theme::CursorStyle::OPTIONS {
                                ui.selectable_value(&mut self.cursor_style, style, style.label());
                            }
                        });
                    });
                    ui.checkbox(&mut self.sidebar_visible, "Show session sidebar in wide windows");
                    ui.add_space(8.0);
                    if ui.add_enabled(self.tabs[self.active].session.is_some(), Button::new("Read Visible Output")).clicked() {
                        self.settings_open = false;
                        self.action(ui.ctx(), Action::ReadOutput);
                    }
                }
                SettingsPage::Ai => {
                    setting_title(ui, "Model", "A local runner or an API key from a provider.");
                    if ui.checkbox(&mut self.ai_preferences.enabled, "Enable Ask Nerd!").changed() && !self.ai_preferences.enabled {
                        self.assistant.discard();
                    }
                    ui.add_space(9.0);
                    self.ai_preferences.provider_settings(ui, width);
                    ui.add_space(8.0);
                    ui.label("Attach terminal text manually and review it before sending. Nerd keeps questions and responses in memory for this run.");
                }
                SettingsPage::Shortcuts => shortcut_list(ui),
            }
        });
    }

    pub(super) fn search_bar(&mut self, ctx: &Context, palette: &Palette) {
        let Some(search) = &mut self.search else {
            return;
        };
        let mut close = false;
        let mut seek = false;
        let mut direction = 0;
        egui::TopBottomPanel::top("find bar")
            .frame(chrome_frame(palette, Margin::symmetric(15, 6)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let field_width = (ui.available_width() - 232.0).clamp(100.0, 330.0);
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut search.query)
                            .id_salt(SEARCH_ID)
                            .hint_text("Find in scrollback")
                            .desired_width(field_width),
                    );
                    if std::mem::take(&mut search.focus) {
                        field.request_focus();
                    }
                    if field.changed() {
                        search.matches = self.tabs[self.active]
                            .session
                            .as_ref()
                            .map_or_else(Vec::new, |session| session.find(&search.query));
                        search.index = 0;
                        seek = true;
                    }
                    let count = search.matches.len();
                    let summary = if search.query.is_empty() {
                        String::new()
                    } else if count == 0 {
                        "No matches".to_owned()
                    } else {
                        format!("{} of {count}", search.index + 1)
                    };
                    ui.label(RichText::new(summary).color(palette.muted));
                    if ui
                        .add_enabled(count > 1, Button::new("Older"))
                        .on_hover_text("Older Match")
                        .clicked()
                    {
                        direction = 1;
                    }
                    if ui
                        .add_enabled(count > 1, Button::new("Newer"))
                        .on_hover_text("Newer Match")
                        .clicked()
                    {
                        direction = -1;
                    }
                    if field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        direction = if ui.input(|i| i.modifiers.shift) {
                            -1
                        } else {
                            1
                        };
                        field.request_focus();
                    }
                    close = chrome::mark(ui, palette, Icon::Close, "Close Find").clicked()
                        || ui.input(|i| i.key_pressed(Key::Escape));
                });
            });
        if !search.matches.is_empty() && direction != 0 {
            search.index =
                (search.index as i32 + direction).rem_euclid(search.matches.len() as i32) as usize;
            seek = true;
        }
        if seek {
            let tab = &mut self.tabs[self.active];
            tab.selection = None;
            if let (Some(session), Some(found)) = (&tab.session, search.matches.get(search.index)) {
                session.seek(found.scrollback_offset);
            }
        }
        if close {
            self.search = None;
        }
    }

    pub(super) fn shortcut_bar(&mut self, ctx: &Context, palette: &Palette) {
        egui::TopBottomPanel::bottom("shortcut bar")
            .exact_height(46.0)
            .frame(chrome_frame(palette, Margin::symmetric(14, 6)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.add_space(16.0);
                    for (icon, label, keys, action) in [
                        (
                            Icon::Nerd,
                            "Ask Nerd!",
                            shortcut("Shift+Space", "Shift+Space"),
                            Action::AskAi,
                        ),
                        (
                            Icon::Search,
                            "Find file",
                            shortcut("⇧⌘Space", "Ctrl+Shift+Space"),
                            Action::FindPath,
                        ),
                        (
                            Icon::Command,
                            "Commands",
                            shortcut("⇧⌘P", "Ctrl+Shift+P"),
                            Action::CommandPalette,
                        ),
                        (
                            Icon::Settings,
                            "Settings",
                            shortcut("⌘,", "Ctrl+,"),
                            Action::Settings,
                        ),
                    ] {
                        if shortcut_chip(ui, palette, icon, label, keys) {
                            self.action(ctx, action);
                        }
                    }
                });
            });
    }
}

fn shortcut_chip(ui: &mut Ui, palette: &Palette, icon: Icon, label: &str, keys: &str) -> bool {
    if matches!(icon, Icon::Nerd) {
        let label_size = ui.painter().layout_no_wrap(
            label.to_owned(),
            theme::emphasis(13.0),
            palette.foreground,
        );
        let key_size = ui.painter().layout_no_wrap(
            keys.to_owned(),
            egui::FontId::proportional(10.0),
            palette.muted,
        );
        let width = (40.0 + label_size.size().x + key_size.size().x + 18.0).max(164.0);
        let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 34.0), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
        let hover = ui.ctx().animate_bool_with_time(
            response.id.with("ask nerd hover"),
            response.hovered() || response.has_focus(),
            0.18,
        );
        let visual_rect = rect.translate(egui::vec2(0.0, -hover * 1.2));
        let fill_mix = 0.45 + hover * 0.45;
        ui.painter().rect_filled(
            visual_rect,
            10.0,
            palette
                .chrome
                .lerp_to_gamma(palette.accent_surface, fill_mix),
        );
        ui.painter().rect_stroke(
            visual_rect,
            10.0,
            Stroke::new(
                1.0,
                palette.border.lerp_to_gamma(palette.accent, hover * 0.7),
            ),
            egui::StrokeKind::Inside,
        );
        chrome::draw_glasses(
            ui.painter(),
            visual_rect.left_center() + egui::vec2(17.0, 0.0),
            0.62 + hover * 0.1,
            palette.accent,
        );
        let title_color = palette
            .foreground
            .lerp_to_gamma(palette.accent, hover * 0.55);
        let title_galley =
            ui.painter()
                .layout_no_wrap(label.to_owned(), theme::emphasis(13.0), title_color);
        let keys_galley = ui.painter().layout_no_wrap(
            keys.to_owned(),
            egui::FontId::proportional(10.0),
            palette.muted,
        );
        ui.painter().galley(
            egui::pos2(
                visual_rect.left() + 34.0,
                visual_rect.center().y - title_galley.size().y * 0.5,
            ),
            title_galley,
            title_color,
        );
        ui.painter().galley(
            egui::pos2(
                visual_rect.right() - keys_galley.size().x - 10.0,
                visual_rect.center().y - keys_galley.size().y * 0.5,
            ),
            keys_galley,
            palette.muted,
        );
        return response
            .on_hover_text(format!("{label}  ·  {keys}"))
            .clicked();
    }

    let caption = format!("{label}  {keys}");
    let galley = ui.painter().layout_no_wrap(
        caption.clone(),
        egui::FontId::proportional(12.0),
        palette.foreground,
    );
    let width = 30.0 + galley.size().x + 8.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 30.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let hot = response.hovered() || response.has_focus();
    if hot {
        ui.painter().rect_filled(rect, 9.0, palette.accent_surface);
    }
    let color = if hot {
        palette.accent
    } else {
        palette.foreground
    };
    chrome::draw_icon(ui, rect.left_center() + egui::vec2(15.0, 0.0), icon, color);
    ui.painter().galley(
        egui::pos2(rect.left() + 28.0, rect.center().y - galley.size().y * 0.5),
        galley,
        color,
    );
    response.on_hover_text(caption).clicked()
}
