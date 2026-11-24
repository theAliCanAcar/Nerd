//! Workspace layout: header, chat panel, terminal panel, status bar.

use crate::agent::AgentStatus;
use crate::app::{App, AppEvent};
use crate::chat::{ChatPanelState, ChatRenderState, JumpToLatestState};
use crate::config::Config;
use crate::event_bus::UiEvent;
use crate::terminal::TerminalPanelState;

use eframe::egui;
use egui_dock::DockState;
use std::sync::Arc;

/// How the workspace splits its panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// Chat on top, terminal below (default).
    Split,
    /// Only the chat panel.
    ChatOnly,
    /// Only the terminal panel.
    TerminalOnly,
}

impl Default for Layout {
    fn default() -> Self {
        Self::Split
    }
}

/// The main workspace: header + panels + status bar.
pub struct Workspace {
    pub chat_state: ChatPanelState,
    pub chat_render: ChatRenderState,
    pub terminal_state: TerminalPanelState,
    pub layout: Layout,
    /// Whether the user has manually scrolled away from the bottom of the chat log.
    pub jump_to_latest: JumpToLatestState,
    /// Dock state for tabbed panels (optional).
    pub dock: Option<DockState<crate::panels::PanelId>>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            chat_state: ChatPanelState::default(),
            chat_render: ChatRenderState::default(),
            terminal_state: TerminalPanelState::default(),
            layout: Layout::Split,
            jump_to_latest: JumpToLatestState::default(),
            dock: None,
        }
    }
}

impl Workspace {
    pub fn new() -> Self {
        Self::default()
    }

    /// Render the full workspace into a central panel.
    pub fn render(&mut self, ctx: &egui::Context, app: &mut App) {
        egui::CentralPanel::default().show(ctx, |ui| {
            self.render_header(ui, app);
            ui.separator();

            let available = ui.available_rect_before_wrap();
            // Reserve space for the status bar (~24px).
            let content_height = (available.height() - 24.0).max(100.0);

            match self.layout {
                Layout::ChatOnly => {
                    egui::ScrollArea::vertical()
                        .max_height(content_height)
                        .show(ui, |ui| {
                            self.chat_state.render_chat_panel(ui, app);
                        });
                }
                Layout::TerminalOnly => {
                    let terminal_rect = available
                        .shrink2(egui::Margin {
                            left: 0.0,
                            right: 0.0,
                            top: 0.0,
                            bottom: 24.0,
                        });
                    self.terminal_state
                        .render_terminal_panel(ui, terminal_rect);
                }
                Layout::Split => {
                    // Use a vertical splitter: chat on top, terminal below.
                    let split_response = egui::TopBottomPanel::bottom(0.45 * content_height)
                        .resizable(true)
                        .exact(false)
                        .show(ctx, |ui| {
                            ui.set_min_size(ui.available_size());
                            self.terminal_state.render_terminal_panel(ui, ui.max_rect());
                        });

                    // Chat panel in the remaining top space.
                    if let Some(response) = split_response {
                        let chat_rect = response.inner_rect;
                        egui::TopBottomPanel::top(chat_rect.height())
                            .exact(true)
                            .show(ctx, |ui| {
                                self.chat_state.render_chat_panel(ui, app);
                            });
                    } else {
                        // Fallback: simple vertical split.
                        let top_h = content_height * 0.55;
                        egui::TopBottomPanel::top(top_h)
                            .exact(true)
                            .show(ctx, |ui| {
                                self.chat_state.render_chat_panel(ui, app);
                            });

                        egui::TopBottomPanel::bottom(content_height - top_h)
                            .exact(true)
                            .show(ctx, |ui| {
                                self.terminal_state.render_terminal_panel(ui, ui.max_rect());
                            });
                    }
                }
            }

            self.render_status_bar(ctx, app);
        });
    }

    /// Top header bar with workspace name and layout controls.
    fn render_header(&mut self, ui: &mut egui::Ui, app: &App) {
        ui.horizontal(|ui| {
            // Workspace icon + name.
            ui.add(
                egui::Label::new(RichText::new("◆").color(Color32::from_rgb(100, 255, 140)))
                    .sense(egui::Sense::hover()),
            );
            ui.label(RichText::new(&app.workspace_name).strong());

            // Layout toggle.
            ui.separator();
            let layout_label = match self.layout {
                Layout::Split => "Split",
                Layout::ChatOnly => "Chat",
                Layout::TerminalOnly => "Terminal",
            };
            if ui
                .add_sized(egui::vec2(110.0, 24.0), egui::ComboBox::from_label("Layout"))
                .selected_text(layout_label)
                .show_ui(|ui| {
                    ui.selectable_value(&mut self.layout, Layout::Split, "Split");
                    ui.selectable_value(&mut self.layout, Layout::ChatOnly, "Chat only");
                    ui.selectable_value(
                        &mut self.layout,
                        Layout::TerminalOnly,
                        "Terminal only",
                    );
                })
                .changed()
            {
                app.pending_event = Some(AppEvent::LayoutChanged(self.layout));
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Status indicator.
                let (color, label) = match &app.agent_status {
                    AgentStatus::Idle => (Color32::GRAY, "idle"),
                    AgentStatus::Working => (Color32::YELLOW, "working…"),
                    AgentStatus::Error => (Color32::RED, "error"),
                };
                ui.add(egui::CirclePacker { .. }.new()); // no-op placeholder to avoid unused
                ui.label(RichText::new(label).color(color));

                // Settings button.
                if ui.button("⚙").clicked() {
                    app.pending_event = Some(AppEvent::ToggleSettings);
                }
            });
        });
    }

    /// Bottom status bar.
    fn render_status_bar(&mut self, ctx: &egui::Context, app: &App) {
        egui::TopBottomPanel::bottom(24.0)
            .exact(true)
            .frame(egui::Frame::none().fill(Color32::from_rgb(24, 26, 32)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Agent status dot + label.
                    let (color, label) = match &app.agent_status {
                        AgentStatus::Idle => (Color32::from_rgb(80, 80, 90), "idle"),
                        AgentStatus::Working => (Color32::YELLOW, "working"),
                        AgentStatus::Error => (Color32::RED, "error"),
                    };
                    ui.add(
                        egui::Label::new("●")
                            .color(color)
                            .sense(egui::Sense::hover()),
                    );
                    ui.label(label);

                    ui.separator();
                    ui.label(&format!("{} msgs", app.message_count));
                    ui.separator();
                    ui.label(&app.workspace_name);

                    // Right side: connection + version.
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let conn_color = if app.connected {
                            Color32::from_rgb(100, 255, 140)
                        } else {
                            Color32::RED
                        };
                        ui.label(RichText::new("●").color(conn_color));
                        ui.label(if app.connected { "connected" } else { "disconnected" });
                    });
                });
            });
    }

    /// Route a UI event to the appropriate panel.
    pub fn handle_event(&mut self, event: &UiEvent) {
        match event {
            UiEvent::ChatMessage(msg) => {
                self.chat_state.messages.push(msg.clone());
            }
            UiEvent::AgentStatus(status) => {
                // Forward to chat state for rendering.
                self.chat_state.agent_status = Some(status.clone());
            }
            UiEvent::TerminalOutput(_data) => {
                // Handled by terminal panel via its own event subscription.
            }
            _ => {}
        }
    }

    /// Handle a keyboard shortcut (for layout toggling).
    pub fn handle_key(&mut self, key: egui::Key, app: &mut App) {
        if key == egui::Key::L && app.keyboard_modifiers.ctrl {
            // Cycle layout: Split -> ChatOnly -> TerminalOnly -> Split.
            self.layout = match self.layout {
                Layout::Split => Layout::ChatOnly,
                Layout::ChatOnly => Layout::TerminalOnly,
                Layout::TerminalOnly => Layout::Split,
            };
            app.pending_event = Some(AppEvent::LayoutChanged(self.layout));
        }
    }

    /// Load workspace-specific state from config.
    pub fn load_from_config(&mut self, _config: &Arc<Config>) {
        // Reserved for per-workspace layout persistence.
    }
}

// Re-export egui types used in this module's public API surface.
use egui::{Color32, RichText};

/// Convenience struct to satisfy the CirclePacker reference (egui internal).
#[allow(dead_code)]
struct CirclePacker {
    _private: (),
}

impl CirclePacker {
    fn new() -> Self {
        Self { _private: () }
    }
}
