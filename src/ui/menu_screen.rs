use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::Frame;

use crate::app::menu::MenuAction;
use crate::app::App;
use crate::ui::theme;

pub(crate) fn sidebar_width(inner_width: u16, app: &App) -> u16 {
    let longest = app
        .menu_items
        .iter()
        .map(|m| m.title.len() as u16)
        .max()
        .unwrap_or(24);
    // 2 border cols + 2 highlight symbol cols ("> ") = longest + 4 (32 cols for 28-char title)
    let ideal = longest.saturating_add(4);
    if inner_width >= 90 {
        let pct_cap = ((inner_width as u32 * 36) / 100) as u16;
        ideal.min(34).min(pct_cap.max(28))
    } else {
        ideal.min(inner_width.saturating_sub(28).max(22))
    }
}

fn render_sidebar(frame: &mut Frame, area: Rect, app: &App, focused: bool) {
    let items: Vec<ListItem> = app
        .menu_items
        .iter()
        .map(|m| ListItem::new(m.title))
        .collect();

    let border = if focused {
        theme::border_style()
    } else {
        theme::border_dim()
    };
    let highlight = if focused {
        theme::selected()
    } else {
        theme::label()
    };

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(border)
                .style(theme::panel_bg())
                .title(Span::styled(" System Customization ", theme::label())),
        )
        .highlight_symbol("> ")
        .highlight_style(highlight);

    let mut state = ListState::default();
    state.select(Some(app.menu_index));
    frame.render_stateful_widget(list, area, &mut state);
}

pub fn render_menu(frame: &mut Frame, area: Rect, app: &App) {
    let inner = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(5)])
        .margin(1)
        .split(area)[0];

    let side_w = sidebar_width(inner.width, app);
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(side_w), Constraint::Min(24)])
        .spacing(1)
        .split(inner);

    render_sidebar(frame, cols[0], app, true);

    let right_lines = if let Some(sel) = app.selected_menu() {
        let divider_len = cols[1].width.saturating_sub(6).min(56) as usize;
        vec![
            Line::from(""),
            Line::from(Span::styled(format!("  {}", sel.title), theme::label())),
            Line::from(Span::styled(format!("  {}", sel.subtitle), theme::muted())),
            Line::from(Span::styled(
                format!("  {}", "-".repeat(divider_len)),
                theme::muted(),
            )),
            Line::from(""),
            Line::from(Span::styled(format!("  {}", sel.description), theme::value())),
            Line::from(""),
            Line::from(Span::styled(
                "  Press <Enter> to open, <Esc> to return to Status Screen.",
                theme::muted(),
            )),
        ]
    } else {
        vec![]
    };

    let detail = Paragraph::new(right_lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme::border_dim())
                .style(theme::panel_bg())
                .title(Span::styled(" Description ", theme::label())),
        )
        .wrap(Wrap { trim: false });
    frame.render_widget(detail, cols[1]);
}

pub fn render_subpage(frame: &mut Frame, area: Rect, app: &App, action: MenuAction) {
    let inner = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(5)])
        .margin(1)
        .split(area)[0];

    let content_area = if inner.width >= 96 {
        let side_w = sidebar_width(inner.width, app);
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(side_w), Constraint::Min(40)])
            .spacing(1)
            .split(inner);
        render_sidebar(frame, cols[0], app, false);
        cols[1]
    } else {
        inner
    };

    match action {
        MenuAction::ConfigurePassword => render_password(frame, content_area, app),
        MenuAction::ConfigureManagementNetwork => render_network(frame, content_area, app),
        MenuAction::TestManagementNetwork => render_net_test(frame, content_area, app),
        MenuAction::ConfigureEnrollment => render_enrollment(frame, content_area, app),
        MenuAction::TroubleshootingServices | MenuAction::ManagementServices => {
            render_services(frame, content_area, app)
        }
        MenuAction::ClusterHostsOverview => render_hosts(frame, content_area, app),
        MenuAction::AlertsAndHealth => render_alerts_health(frame, content_area, app),
        MenuAction::SessionsAndLicense => render_sessions_license(frame, content_area, app),
        MenuAction::RecentTasks => render_tasks(frame, content_area, app),
        MenuAction::ViewSystemLogs => render_logs(frame, content_area, app),
        MenuAction::ViewSupportInfo => render_support(frame, content_area, app),
        MenuAction::RestartManagementNetwork
        | MenuAction::RebootSystem
        | MenuAction::ShutdownSystem => {}
    }
}

fn render_password(frame: &mut Frame, area: Rect, app: &App) {
    let f = &app.password_form;
    let mask = |s: &str| "*".repeat(s.chars().count());
    let lines = vec![
        Line::from(""),
        field_line("  Old Password     : ", &mask(&f.old_password), f.active_field == 0),
        field_line("  New Password     : ", &mask(&f.new_password), f.active_field == 1),
        field_line("  Confirm Password : ", &mask(&f.confirm_password), f.active_field == 2),
        Line::from(""),
        Line::from(Span::styled(
            "  <Tab/Up/Down> Switch Field   <Enter> Submit   <Esc> Cancel",
            theme::muted(),
        )),
    ];
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_style())
        .style(theme::panel_bg())
        .title(Span::styled(" Configure Password ", theme::label()));
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn render_network(frame: &mut Frame, area: Rect, app: &App) {
    let f = &app.network_form;
    let mode_txt = if f.dhcp { "[DHCP]  (Space to toggle)" } else { "[STATIC]  (Space to toggle)" };
    let lines = vec![
        Line::from(vec![
            Span::styled("  Interface        : ", theme::label()),
            Span::styled(f.nic.clone(), theme::value()),
        ]),
        Line::from(""),
        field_line("  IPv4 Mode        : ", mode_txt, f.active_field == 0),
        field_line("  IPv4 Address     : ", &f.ip, f.active_field == 1),
        field_line("  Prefix Length    : ", &f.prefix, f.active_field == 2),
        field_line("  Default Gateway  : ", &f.gateway, f.active_field == 3),
        field_line("  DNS Server       : ", &f.dns, f.active_field == 4),
        field_line("  VLAN ID (opt)    : ", &f.vlan_id, f.active_field == 5),
        Line::from(""),
        Line::from(Span::styled(
            "  <Tab/Up/Down> Next Field   <Enter> Apply via REST API   <Esc> Back",
            theme::muted(),
        )),
    ];
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_style())
        .style(theme::panel_bg())
        .title(Span::styled(" Configure Management Network ", theme::label()));
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn render_net_test(frame: &mut Frame, area: Rect, app: &App) {
    let mut lines = vec![
        Line::from(""),
        field_line("  Target Host/IP   : ", &app.net_test_form.target, true),
        Line::from(""),
        Line::from(Span::styled(
            "  Press <Enter> to run ping test, <Esc> to return.",
            theme::muted(),
        )),
        Line::from(""),
    ];
    if let Some(res) = &app.net_test_form.last_result {
        lines.push(Line::from(vec![
            Span::styled("  Result           : ", theme::label()),
            Span::styled(res.clone(), theme::value()),
        ]));
    }
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_style())
        .style(theme::panel_bg())
        .title(Span::styled(" Test Management Network ", theme::label()));
    frame.render_widget(Paragraph::new(lines).block(block).wrap(Wrap { trim: false }), area);
}

fn render_enrollment(frame: &mut Frame, area: Rect, app: &App) {
    let mut lines = vec![Line::from("")];
    match &app.snapshot.sys_info.enrollment {
        Some(en) if en.enrolled => {
            lines.push(Line::from(vec![
                Span::styled("  Status      : ", theme::label()),
                Span::styled("ENROLLED", theme::ok()),
            ]));
            lines.push(kv("  Center Name : ", en.mgmt_name.clone().unwrap_or_else(|| "-".into())));
            lines.push(kv("  Center IP   : ", en.mgmt_ip.clone().unwrap_or_else(|| "-".into())));
            lines.push(kv("  Center UUID : ", en.mgmt_uuid.clone().unwrap_or_else(|| "-".into())));
            lines.push(kv("  Enrolled At : ", en.enrolled_at.clone().unwrap_or_else(|| "-".into())));
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "  Press <U> to force local unenroll (does not require center reachability).",
                theme::label(),
            )));
        }
        _ => {
            lines.push(Line::from(vec![
                Span::styled("  Status      : ", theme::label()),
                Span::styled("NOT ENROLLED (Standalone Compute Node)", theme::muted()),
            ]));
        }
    }
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_style())
        .style(theme::panel_bg())
        .title(Span::styled(" Management Center Enrollment ", theme::label()));
    frame.render_widget(
        Paragraph::new(lines).block(block).wrap(Wrap { trim: false }),
        area,
    );
}

fn render_services(frame: &mut Frame, area: Rect, app: &App) {
    let mut lines = vec![Line::from("")];
    for svc in &app.snapshot.services {
        lines.push(Line::from(vec![
            Span::styled(format!("  {:<28} ", svc.name), theme::value()),
            Span::styled(
                format!("{:<18} ", svc.status),
                if svc.active { theme::ok() } else { theme::err() },
            ),
            Span::styled(svc.description.clone(), theme::muted()),
        ]));
    }
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_style())
        .style(theme::panel_bg())
        .title(Span::styled(" Services Status ", theme::label()));
    frame.render_widget(
        Paragraph::new(lines).block(block).wrap(Wrap { trim: false }),
        area,
    );
}

fn render_hosts(frame: &mut Frame, area: Rect, app: &App) {
    let items: Vec<ListItem> = app
        .snapshot
        .hosts
        .iter()
        .map(|h| {
            ListItem::new(format!(
                "  {:<18} {:<16} {:<12} cluster={}",
                h.name, h.ip, h.connection_state, h.cluster_name
            ))
        })
        .collect();
    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme::border_style())
                .style(theme::panel_bg())
                .title(Span::styled(
                    " Managed Hosts (<Enter> Sync Selected, <Esc> Back) ",
                    theme::label(),
                )),
        )
        .highlight_style(theme::selected());
    let mut state = ListState::default();
    if !app.snapshot.hosts.is_empty() {
        state.select(Some(app.list_index));
    }
    frame.render_stateful_widget(list, area, &mut state);
}

fn render_alerts_health(frame: &mut Frame, area: Rect, app: &App) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(7), Constraint::Min(6)])
        .split(area);

    let hc_lines: Vec<Line> = app
        .snapshot
        .health_checks
        .iter()
        .map(|hc| {
            let ok = hc.status.eq_ignore_ascii_case("ok") || hc.status.eq_ignore_ascii_case("healthy");
            Line::from(vec![
                Span::styled(format!("  {:<24} ", hc.name), theme::value()),
                Span::styled(format!("[{}] ", hc.status), if ok { theme::ok() } else { theme::err() }),
                Span::styled(hc.detail.clone(), theme::muted()),
            ])
        })
        .collect();
    frame.render_widget(
        Paragraph::new(hc_lines).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme::border_dim())
                .style(theme::panel_bg())
                .title(Span::styled(" Health Checks ", theme::label())),
        ),
        rows[0],
    );

    let items: Vec<ListItem> = app
        .snapshot
        .alerts
        .iter()
        .map(|a| {
            let ack = if a.acknowledged { "ACK" } else { "NEW" };
            ListItem::new(format!(
                "  [{:<7}] [{}] {:<14} {}",
                a.severity, ack, a.target, a.title
            ))
        })
        .collect();
    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme::border_style())
                .style(theme::panel_bg())
                .title(Span::styled(
                    " Active Alerts (<Enter> Acknowledge, <Esc> Back) ",
                    theme::label(),
                )),
        )
        .highlight_style(theme::selected());
    let mut state = ListState::default();
    if !app.snapshot.alerts.is_empty() {
        state.select(Some(app.list_index));
    }
    frame.render_stateful_widget(list, rows[1], &mut state);
}

fn render_sessions_license(frame: &mut Frame, area: Rect, app: &App) {
    let lic = &app.snapshot.license;
    let mut lines = vec![
        Line::from(Span::styled("  License Information", theme::label())),
        kv("    Edition   : ", lic.edition.clone()),
        kv("    Status    : ", lic.status.clone()),
        kv("    Expires   : ", lic.expires_at.clone()),
        kv("    Capacity  : ", lic.max_hosts.clone()),
        Line::from(""),
        Line::from(Span::styled("  Active Sessions", theme::label())),
    ];
    for s in &app.snapshot.sessions {
        lines.push(Line::from(Span::styled(
            format!("    {} ({}) - {}", s.username, s.auth_type, s.created_at),
            theme::value(),
        )));
    }
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_style())
        .style(theme::panel_bg())
        .title(Span::styled(" Sessions & License ", theme::label()));
    frame.render_widget(
        Paragraph::new(lines).block(block).wrap(Wrap { trim: false }),
        area,
    );
}

fn render_tasks(frame: &mut Frame, area: Rect, app: &App) {
    let lines: Vec<Line> = app
        .snapshot
        .tasks
        .iter()
        .map(|t| {
            let st_style = match t.status.as_str() {
                "success" => theme::ok(),
                "failed" => theme::err(),
                _ => theme::label(),
            };
            Line::from(vec![
                Span::styled(format!("  {:<19} ", t.created_at), theme::muted()),
                Span::styled(format!("[{:<8}] ", t.status), st_style),
                Span::styled(format!("{:<16} ", t.kind), theme::value()),
                Span::styled(t.message.clone(), theme::muted()),
            ])
        })
        .collect();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_style())
        .style(theme::panel_bg())
        .title(Span::styled(" Recent Tasks ", theme::label()));
    frame.render_widget(Paragraph::new(lines).block(block).wrap(Wrap { trim: true }), area);
}

fn render_logs(frame: &mut Frame, area: Rect, app: &App) {
    let lines: Vec<Line> = app
        .snapshot
        .logs
        .iter()
        .map(|l| {
            let lv_style = if l.level == "ERROR" { theme::err() } else { theme::ok() };
            Line::from(vec![
                Span::styled(format!("  {} ", l.timestamp), theme::muted()),
                Span::styled(format!("[{:<5}] ", l.level), lv_style),
                Span::styled(format!("{}: ", l.unit), theme::label()),
                Span::styled(l.message.clone(), theme::value()),
            ])
        })
        .collect();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_style())
        .style(theme::panel_bg())
        .title(Span::styled(" System Logs ", theme::label()));
    frame.render_widget(Paragraph::new(lines).block(block).wrap(Wrap { trim: true }), area);
}

fn render_support(frame: &mut Frame, area: Rect, app: &App) {
    let s = &app.snapshot.sys_info;
    let lines = vec![
        Line::from(""),
        kv("  Product        : ", "FerroStack / xvirt".into()),
        kv("  DCUI Version   : ", env!("CARGO_PKG_VERSION").into()),
        kv("  Node Mode      : ", app.mode.display_name().into()),
        kv("  Hostname       : ", s.hostname.clone()),
        kv("  Backend Role   : ", s.role.clone()),
        kv("  Backend Ver    : ", format!("{} ({})", s.version, s.build)),
        kv("  API Endpoint   : ", app.config.api_url.clone()),
        kv("  Mock Mode      : ", app.config.mock.to_string()),
    ];
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_style())
        .style(theme::panel_bg())
        .title(Span::styled(" Support Information ", theme::label()));
    frame.render_widget(
        Paragraph::new(lines).block(block).wrap(Wrap { trim: false }),
        area,
    );
}

fn field_line<'a>(label_txt: &'a str, val: &str, focused: bool) -> Line<'a> {
    let vstyle = if focused { theme::selected() } else { theme::value() };
    let display = if focused {
        format!(" {val}_ ")
    } else {
        format!(" {val} ")
    };
    Line::from(vec![Span::styled(label_txt, theme::label()), Span::styled(display, vstyle)])
}

fn kv<'a>(k: &'a str, v: String) -> Line<'a> {
    Line::from(vec![Span::styled(k, theme::label()), Span::styled(v, theme::value())])
}
