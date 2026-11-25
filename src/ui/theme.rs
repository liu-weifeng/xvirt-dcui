use ratatui::style::{Color, Modifier, Style};

/// Classic VMware ESXi DCUI inspired high-contrast color palette.
pub const AMBER: Color = Color::Rgb(245, 196, 0);
pub const BG_DARK: Color = Color::Rgb(18, 20, 24);
pub const BG_PANEL: Color = Color::Rgb(30, 34, 41);
pub const BG_BAR: Color = Color::Rgb(42, 46, 54);
pub const FG_PRIMARY: Color = Color::Rgb(236, 239, 244);
pub const FG_MUTED: Color = Color::Rgb(158, 167, 179);
pub const GREEN_OK: Color = Color::Rgb(80, 200, 120);
pub const RED_ERR: Color = Color::Rgb(235, 87, 87);

pub fn header_bar() -> Style {
    Style::default()
        .bg(AMBER)
        .fg(Color::Black)
        .add_modifier(Modifier::BOLD)
}

pub fn body_bg() -> Style {
    Style::default().bg(BG_DARK).fg(FG_PRIMARY)
}

pub fn panel_bg() -> Style {
    Style::default().bg(BG_PANEL).fg(FG_PRIMARY)
}

pub fn border_style() -> Style {
    Style::default().fg(AMBER)
}

pub fn border_dim() -> Style {
    Style::default().fg(FG_MUTED)
}

pub fn label() -> Style {
    Style::default().fg(AMBER).add_modifier(Modifier::BOLD)
}

pub fn value() -> Style {
    Style::default().fg(FG_PRIMARY)
}

pub fn muted() -> Style {
    Style::default().fg(FG_MUTED)
}

pub fn ok() -> Style {
    Style::default().fg(GREEN_OK).add_modifier(Modifier::BOLD)
}

pub fn err() -> Style {
    Style::default().fg(RED_ERR).add_modifier(Modifier::BOLD)
}

pub fn selected() -> Style {
    Style::default()
        .bg(AMBER)
        .fg(Color::Black)
        .add_modifier(Modifier::BOLD)
}

pub fn footer_bar() -> Style {
    Style::default().bg(BG_BAR).fg(FG_PRIMARY)
}

pub fn key_hint() -> Style {
    Style::default()
        .bg(BG_BAR)
        .fg(AMBER)
        .add_modifier(Modifier::BOLD)
}
