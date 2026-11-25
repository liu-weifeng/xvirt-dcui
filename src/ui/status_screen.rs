use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use ratatui::Frame;

use crate::app::App;
use crate::mode::NodeMode;
use crate::ui::theme;

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(10), // Top ESXi-style hero summary box
            Constraint::Min(8),     // Role-specific live status details
            Constraint::Length(3),  // Management URL & API connection status
        ])
        .margin(1)
        .split(area);

    render_hero(frame, chunks[0], app);
    match app.mode {
        NodeMode::Compute => render_compute_details(frame, chunks[1], app),
        NodeMode::Management => render_management_details(frame, chunks[1], app),
    }
    render_access_banner(frame, chunks[2], app);
}

fn render_hero(frame: &mut Frame, area: Rect, app: &App) {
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
        kv("  Node Role      : ", format!("{} ({})", app.mode.badge(), app.mode.display_zh())),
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

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_style())
        .style(theme::panel_bg())
        .title(Span::styled(" System Information ", theme::label()));

    frame.render_widget(Paragraph::new(lines).block(block).wrap(Wrap { trim: true }), area);
}

fn render_compute_details(frame: &mut Frame, area: Rect, app: &App) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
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
            format!(
                "{} ({}/{}) {}",
                p.name,
                p.ip,
                p.prefix,
                if p.link_up { "UP" } else { "DOWN" }
            ),
        ));
    }

    let left_block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_dim())
        .style(theme::panel_bg())
        .title(Span::styled(" Compute Node Status ", theme::label()));
    frame.render_widget(Paragraph::new(left_lines).block(left_block), cols[0]);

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
                Span::styled(format!("  {:<28} ", svc.name), theme::value()),
                Span::styled(svc.status.clone(), st_style),
            ]));
        }
    }
    let right_block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_dim())
        .style(theme::panel_bg())
        .title(Span::styled(" Core Services ", theme::label()));
    frame.render_widget(Paragraph::new(svc_lines).block(right_block), cols[1]);
}

fn render_management_details(frame: &mut Frame, area: Rect, app: &App) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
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
    frame.render_widget(Paragraph::new(left_lines).block(left_block), cols[0]);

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
                Span::styled(format!("  {:<24} ", hc.name), theme::value()),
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
    frame.render_widget(Paragraph::new(right_lines).block(right_block), cols[1]);
}

fn render_access_banner(frame: &mut Frame, area: Rect, app: &App) {
    let ip = app
        .snapshot
        .ports
        .first()
        .map(|p| p.ip.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| app.snapshot.local_host.as_ref().map(|h| h.ip.as_str()))
        .unwrap_or("127.0.0.1");
    let line = Line::from(vec![
        Span::styled("  Manage this node via browser: ", theme::muted()),
        Span::styled(format!("https://{ip}/"), theme::label()),
    ]);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_style())
        .style(theme::panel_bg());
    frame.render_widget(Paragraph::new(line).block(block), area);
}

fn kv<'a>(k: &'a str, v: String) -> Line<'a> {
    Line::from(vec![Span::styled(k, theme::label()), Span::styled(v, theme::value())])
}
