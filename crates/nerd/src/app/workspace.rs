use crate::app::shell::{App, AppEvent};
use iced::widget::{column, container, row, text, Text};
use iced::{Alignment, Border, Length, Padding};

/// The workspace pane: the editor on the left and the AI chat on the right.
#[derive(Debug, Clone)]
pub struct Workspace {
    pub show_ai_panel: bool,
    pub ai_width: f32,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            show_ai_panel: true,
            ai_width: 420.0,
        }
    }
}

/// Render the workspace content area (editor + optional AI panel).
pub fn view(&self, app: &App) -> iced::Element<'static> {
    let mut children = Vec::new();

    // Editor pane takes all remaining space.
    children.push(
        container(app.editor.view())
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
    );

    if self.show_ai_panel {
        let panel = app.ai.view();
        children.push(
            container(panel)
                .width(Length::Fixed(self.ai_width))
                .height(Length::Fill)
                .padding([0, 8, 0, 0])
                .border(Border::with_length_and_color(1, iced::Color::from_rgb(0.25, 0.27, 0.3)))
                .into(),
        );
    }

    row(children)
        .spacing(8)
        .align_items(Alignment::Start)
        .padding([4, 4, 4, 4])
        .into()
}

/// A small helper to build the AI panel toggle button.
pub fn ai_toggle_button(app: &App) -> iced::Element<'static> {
    let label = if app.workspace.show_ai_panel {
        "Hide AI"
    } else {
        "Show AI"
    };
    Text::new(label)
        .size(12)
        .into()
}

/// A small helper for the workspace title bar text.
pub fn workspace_title(app: &App) -> iced::Element<'static> {
    let title = if let Some(ref doc) = app.editor.active_document() {
        doc.title.clone()
    } else {
        "No file open".to_string()
    };
    Text::new(title).size(13).into()
}
