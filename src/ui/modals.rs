use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};
use ratatui::Frame;

use crate::app::{AuthForm, Modal};
use crate::ui::theme;

pub fn render(frame: &mut Frame, area: Rect, modal: &Modal) {
    match modal {
        Modal::Auth(form) => render_auth(frame, area, form),
        Modal::Power => render_power(frame, area),
        Modal::Confirm { title, body, .. } => render_confirm(frame, area, title, body),
        Modal::Notice {
            title,
            body,
            is_error,
        } => render_notice(frame, area, title, body, *is_error),
    }
}

fn render_auth(frame: &mut Frame, area: Rect, form: &AuthForm) {
    let popup = centered_rect(64, 12, area);
    frame.render_widget(Clear, popup);

    let mask = "*".repeat(form.password.chars().count());
    let u_style = if form.active_field == 0 { theme::selected() } else { theme::value() };
    let p_style = if form.active_field == 1 { theme::selected() } else { theme::value() };

    let mut lines = vec![
        Line::from(Span::styled(
            "  Enter administrator credentials (POST /api/auth/login):",
            theme::muted(),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("  Login Name : ", theme::label()),
            Span::styled(format!(" {} ", form.username), u_style),
        ]),
        Line::from(vec![
            Span::styled("  Password   : ", theme::label()),
            Span::styled(format!(" {mask} "), p_style),
        ]),
        Line::from(""),
    ];
    if let Some(err) = &form.error {
        lines.push(Line::from(Span::styled(format!("  {err}"), theme::err())));
    }
    lines.push(Line::from(Span::styled(
        "  <Tab> Switch   <Enter> OK   <Esc> Cancel",
        theme::muted(),
    )));

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_style())
        .style(theme::panel_bg())
        .title(Span::styled(" Authentication Required ", theme::label()));
    frame.render_widget(Paragraph::new(lines).block(block).wrap(Wrap { trim: true }), popup);
}

fn render_power(frame: &mut Frame, area: Rect) {
    let popup = centered_rect(56, 10, area);
    frame.render_widget(Clear, popup);

    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            "  Choose a system power operation:",
            theme::value(),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("  <F2>  / S ", theme::label()),
            Span::styled("Shut Down System", theme::value()),
        ]),
        Line::from(vec![
            Span::styled("  <F11> / R ", theme::label()),
            Span::styled("Restart System", theme::value()),
        ]),
        Line::from(vec![
            Span::styled("  <Esc>     ", theme::muted()),
            Span::styled("Cancel", theme::muted()),
        ]),
    ];

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_style())
        .style(theme::panel_bg())
        .title(Span::styled(" Shut Down / Restart ", theme::label()));
    frame.render_widget(Paragraph::new(lines).block(block), popup);
}

fn render_confirm(frame: &mut Frame, area: Rect, title: &str, body: &str) {
    let popup = centered_rect(64, 10, area);
    frame.render_widget(Clear, popup);

    let mut lines = vec![Line::from("")];
    lines.extend(
        body.lines()
            .map(|l| Line::from(Span::styled(format!("  {l}"), theme::value()))),
    );
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "  <Enter> / Y Confirm     <Esc> / N Cancel",
        theme::label(),
    )));

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_style())
        .style(theme::panel_bg())
        .title(Span::styled(format!(" {title} "), theme::label()));
    frame.render_widget(Paragraph::new(lines).block(block).wrap(Wrap { trim: false }), popup);
}

fn render_notice(frame: &mut Frame, area: Rect, title: &str, body: &str, is_error: bool) {
    let popup = centered_rect(62, 10, area);
    frame.render_widget(Clear, popup);

    let style = if is_error { theme::err() } else { theme::ok() };
    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(format!("  {body}"), style)),
        Line::from(""),
        Line::from(Span::styled("  Press <Enter> or <Esc> to close.", theme::muted())),
    ];
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(if is_error { theme::err() } else { theme::border_style() })
        .style(theme::panel_bg())
        .title(Span::styled(format!(" {title} "), theme::label()));
    frame.render_widget(Paragraph::new(lines).block(block).wrap(Wrap { trim: false }), popup);
}

fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let w = width.min(area.width.saturating_sub(2));
    let h = height.min(area.height.saturating_sub(2));
    let vert = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(area.height.saturating_sub(h) / 2),
            Constraint::Length(h),
            Constraint::Min(0),
        ])
        .split(area);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(area.width.saturating_sub(w) / 2),
            Constraint::Length(w),
            Constraint::Min(0),
        ])
        .split(vert[1])[1]
}
