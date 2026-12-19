pub mod menu_screen;
pub mod modals;
pub mod status_screen;
pub mod theme;

use chrono::Local;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;

use crate::app::{App, Screen};

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    frame.render_widget(Block::default().style(theme::body_bg()), area);

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // ESXi-style amber header bar
            Constraint::Min(10),   // Main content
            Constraint::Length(1), // Bottom shortcut bar
        ])
        .split(area);

    render_header(frame, root[0], app);

    match app.screen {
        Screen::MainStatus => status_screen::render(frame, root[1], app),
        Screen::CustomizationMenu => menu_screen::render_menu(frame, root[1], app),
        Screen::SubPage(action) => menu_screen::render_subpage(frame, root[1], app, action),
    }

    render_footer(frame, root[2], app);

    if let Some(modal) = &app.modal {
        modals::render(frame, area, modal);
    }
}

fn render_header(frame: &mut Frame, area: Rect, app: &App) {
    let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let mock_tag = if app.config.mock { " [MOCK]" } else { "" };
    let left = format!(
        " FerroStack xvirt-dcui  |  [{}]{} ",
        app.mode.badge(),
        mock_tag
    );
    let pad = (area.width as usize)
        .saturating_sub(left.len() + now.len() + 1)
        .max(1);
    let bar = format!("{left}{}{now} ", " ".repeat(pad));
    frame.render_widget(Paragraph::new(bar).style(theme::header_bar()), area);
}

fn render_footer(frame: &mut Frame, area: Rect, app: &App) {
    let line = match app.screen {
        Screen::MainStatus => {
            let mut spans = vec![
                Span::styled(" <F2> ", theme::key_hint()),
                Span::styled("Customize System / View Logs   ", theme::footer_bar()),
                Span::styled("<F5> ", theme::key_hint()),
                Span::styled("Refresh   ", theme::footer_bar()),
                Span::styled("<F12> ", theme::key_hint()),
                Span::styled("Shut Down / Restart", theme::footer_bar()),
            ];
            if !app.config.kiosk {
                spans.push(Span::styled("   <q> ", theme::key_hint()));
                spans.push(Span::styled("Quit", theme::footer_bar()));
            }
            Line::from(spans)
        }
        Screen::CustomizationMenu => Line::from(vec![
            Span::styled(" <Up/Down> ", theme::key_hint()),
            Span::styled("Select  ", theme::footer_bar()),
            Span::styled("<Enter> ", theme::key_hint()),
            Span::styled("Open  ", theme::footer_bar()),
            Span::styled("<F5> ", theme::key_hint()),
            Span::styled("Refresh  ", theme::footer_bar()),
            Span::styled("<F12> ", theme::key_hint()),
            Span::styled("Power  ", theme::footer_bar()),
            Span::styled("<Esc> ", theme::key_hint()),
            Span::styled("Log Out", theme::footer_bar()),
        ]),
        Screen::SubPage(_) => Line::from(vec![
            Span::styled(" <Tab/Up/Down> ", theme::key_hint()),
            Span::styled("Navigate   ", theme::footer_bar()),
            Span::styled("<Enter> ", theme::key_hint()),
            Span::styled("Apply / Action   ", theme::footer_bar()),
            Span::styled("<Esc> ", theme::key_hint()),
            Span::styled("Back to Menu", theme::footer_bar()),
        ]),
    };

    frame.render_widget(Paragraph::new(line).style(theme::footer_bar()), area);
}
