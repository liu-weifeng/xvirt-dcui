use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use ratatui::Frame;

use crate::api::client::{extract_url_host, is_usable_mgmt_ip};
use crate::app::App;
use crate::mode::NodeMode;
use crate::ui::theme;

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let hero_lines = build_hero_lines(app);
    let hero_height = (hero_lines.len() as u16 + 2).clamp(7, 10);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(hero_height), // Top ESXi-style hero summary box
            Constraint::Min(8),              // Role-specific live status details
            Constraint::Length(3),           // Management URL & API connection status
        ])
        .margin(1)
        .split(area);

    render_hero(frame, chunks[0], hero_lines);
    match app.mode {
        NodeMode::Compute => render_compute_details(frame, chunks[1], app),
        NodeMode::Management => render_management_details(frame, chunks[1], app),
    }
    render_access_banner(frame, chunks[2], app);
}

fn build_hero_lines(app: &App) -> Vec<Line<'static>> {
    let s = &app.snapshot.sys_info;
    let host = app.snapshot.local_host.as_ref();
    let hostname = if s.hostname.is_empty() {
        host.map(|h| h.name.as_str()).unwrap_or("localhost")
    } else {
        s.hostname.as_str()
    };

    let mut lines = vec![
        Line::from(vec![
            Span::styled("  FerroStack / xvirt ", theme::label()),
            Span::styled(format!("v{} ({})", s.version, s.build), theme::value()),
        ]),
        Line::from(""),
        kv("  Node Role      : ", app.mode.display_name().to_string()),
        kv("  Hostname       : ", hostname.to_string()),
    ];

    if let Some(h) = host {
        if !h.cpu_model.is_empty() {
            lines.push(kv(
                "  Processor      : ",
                format!("{} ({} cores)", h.cpu_model, h.cpu_cores),
            ));
        }
        if h.memory_total_mib > 0 {
            let gib = h.memory_total_mib as f64 / 1024.0;
            lines.push(kv("  Memory         : ", format!("{gib:.1} GiB")));
        }
    }

    if let Some(err) = &app.snapshot.last_error {
        lines.push(Line::from(vec![
            Span::styled("  API Status     : ", theme::label()),
            Span::styled(err.clone(), theme::err()),
        ]));
    }

    lines
}

fn render_hero(frame: &mut Frame, area: Rect, lines: Vec<Line<'static>>) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_style())
        .style(theme::panel_bg())
        .title(Span::styled(" System Information ", theme::label()));

    frame.render_widget(
        Paragraph::new(lines).block(block).wrap(Wrap { trim: false }),
        area,
    );
}

fn render_compute_details(frame: &mut Frame, area: Rect, app: &App) {
    let left_w = 48u16.min(((area.width as u32 * 44) / 100) as u16).max(30);
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(left_w), Constraint::Min(28)])
        .spacing(1)
        .split(area);

    // Left: Enrollment & Workload
    let mut left_lines = Vec::new();
    match &app.snapshot.sys_info.enrollment {
        Some(en) if en.enrolled => {
            left_lines.push(Line::from(vec![
                Span::styled("  Enrollment     : ", theme::label()),
                Span::styled("ENROLLED", theme::ok()),
            ]));
            left_lines.push(kv(
                "  Center Name    : ",
                en.mgmt_name.clone().unwrap_or_else(|| "-".into()),
            ));
            left_lines.push(kv(
                "  Center IP      : ",
                en.mgmt_ip.clone().unwrap_or_else(|| "-".into()),
            ));
        }
        _ => {
            left_lines.push(Line::from(vec![
                Span::styled("  Enrollment     : ", theme::label()),
                Span::styled("STANDALONE (Not Enrolled)", theme::muted()),
            ]));
        }
    }
    left_lines.push(Line::from(""));
    left_lines.push(kv(
        "  Local VMs      : ",
        format!(
            "{} running / {} total",
            app.snapshot.overview.vms_running, app.snapshot.overview.vms_total
        ),
    ));
    if let Some(p) = app.snapshot.ports.first() {
        left_lines.push(kv(
            "  Management NIC : ",
            format!("{} ({})", p.name, if p.link_up { "UP" } else { "DOWN" }),
        ));
        left_lines.push(kv(
            "  IPv4 Address   : ",
            format!(
                "{}/{} ({})",
                p.ip,
                p.prefix,
                if p.dhcp { "DHCP" } else { "STATIC" },
            ),
        ));
        if !p.gateway.is_empty() {
            left_lines.push(kv("  Gateway        : ", p.gateway.clone()));
        }
    }

    let left_block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_dim())
        .style(theme::panel_bg())
        .title(Span::styled(" Compute Node Status ", theme::label()));
    frame.render_widget(
        Paragraph::new(left_lines)
            .block(left_block)
            .wrap(Wrap { trim: false }),
        cols[0],
    );

    // Right: Core Services
    let mut svc_lines = Vec::new();
    if app.snapshot.services.is_empty() {
        svc_lines.push(Line::from(Span::styled(
            "  Press <F2> to authenticate and inspect local services.",
            theme::muted(),
        )));
    } else {
        for svc in app.snapshot.services.iter().take(6) {
            let st_style = if svc.active { theme::ok() } else { theme::err() };
            svc_lines.push(Line::from(vec![
                Span::styled(format!("  {:<26} ", svc.name), theme::value()),
                Span::styled(svc.status.clone(), st_style),
            ]));
        }
    }
    let right_block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_dim())
        .style(theme::panel_bg())
        .title(Span::styled(" Core Services ", theme::label()));
    frame.render_widget(
        Paragraph::new(svc_lines)
            .block(right_block)
            .wrap(Wrap { trim: false }),
        cols[1],
    );
}

fn render_management_details(frame: &mut Frame, area: Rect, app: &App) {
    let left_w = 44u16.min(((area.width as u32 * 40) / 100) as u16).max(30);
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(left_w), Constraint::Min(30)])
        .spacing(1)
        .split(area);

    let ov = &app.snapshot.overview;
    let left_lines = vec![
        kv("  Datacenters    : ", ov.datacenters.to_string()),
        kv("  Clusters       : ", ov.clusters.to_string()),
        kv(
            "  Managed Hosts  : ",
            format!("{} connected / {} total", ov.hosts_connected, ov.hosts_total),
        ),
        kv(
            "  Virtual Machs  : ",
            format!("{} running / {} total", ov.vms_running, ov.vms_total),
        ),
        kv("  Datastores     : ", ov.datastores_total.to_string()),
        Line::from(vec![
            Span::styled("  Active Alerts  : ", theme::label()),
            Span::styled(
                format!("{} Critical", ov.alerts_critical),
                if ov.alerts_critical > 0 { theme::err() } else { theme::ok() },
            ),
            Span::styled(" / ", theme::muted()),
            Span::styled(
                format!("{} Warning", ov.alerts_warning),
                if ov.alerts_warning > 0 { theme::label() } else { theme::ok() },
            ),
        ]),
    ];
    let left_block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_dim())
        .style(theme::panel_bg())
        .title(Span::styled(" Platform Inventory ", theme::label()));
    frame.render_widget(
        Paragraph::new(left_lines)
            .block(left_block)
            .wrap(Wrap { trim: false }),
        cols[0],
    );

    let mut right_lines = Vec::new();
    if app.snapshot.health_checks.is_empty() {
        right_lines.push(Line::from(Span::styled(
            "  Press <F2> to authenticate and inspect platform health.",
            theme::muted(),
        )));
    } else {
        for hc in app.snapshot.health_checks.iter().take(6) {
            let ok = hc.status.eq_ignore_ascii_case("ok") || hc.status.eq_ignore_ascii_case("healthy");
            right_lines.push(Line::from(vec![
                Span::styled(format!("  {:<22} ", hc.name), theme::value()),
                Span::styled(format!("[{}] ", hc.status), if ok { theme::ok() } else { theme::err() }),
                Span::styled(hc.detail.clone(), theme::muted()),
            ]));
        }
    }
    let right_block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_dim())
        .style(theme::panel_bg())
        .title(Span::styled(" Health Checks ", theme::label()));
    frame.render_widget(
        Paragraph::new(right_lines)
            .block(right_block)
            .wrap(Wrap { trim: false }),
        cols[1],
    );
}

fn render_access_banner(frame: &mut Frame, area: Rect, app: &App) {
    let url_host = extract_url_host(&app.config.api_url).filter(|h| is_usable_mgmt_ip(h));
    let ip = app
        .snapshot
        .ports
        .iter()
        .map(|p| p.ip.as_str())
        .find(|s| is_usable_mgmt_ip(s))
        .or_else(|| {
            app.snapshot
                .local_host
                .as_ref()
                .map(|h| h.ip.as_str())
                .filter(|s| is_usable_mgmt_ip(s))
        })
        .or(url_host.as_deref());

    let line = match ip {
        Some(addr) => Line::from(vec![
            Span::styled("  Manage this node via browser: ", theme::muted()),
            Span::styled(format!("https://{addr}/"), theme::label()),
        ]),
        None => Line::from(vec![
            Span::styled("  Manage this node via browser: ", theme::muted()),
            Span::styled("(No management IP detected)", theme::muted()),
        ]),
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_style())
        .style(theme::panel_bg());
    frame.render_widget(Paragraph::new(line).block(block), area);
}

fn kv<'a>(k: &'a str, v: String) -> Line<'a> {
    Line::from(vec![Span::styled(k, theme::label()), Span::styled(v, theme::value())])
}
