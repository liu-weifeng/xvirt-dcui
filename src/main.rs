mod api;
mod app;
mod config;
mod mode;
mod ui;

use std::io;
use std::time::Duration;

use anyhow::Result;
use clap::Parser;
use crossterm::event::{self, Event};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use crate::api::client::FerrovirtClient;
use crate::api::mock::MockBackend;
use crate::api::ApiBackend;
use crate::app::{actions, App};
use crate::config::{AppConfig, CliArgs};
use crate::mode::NodeMode;

fn main() -> Result<()> {
    let args = CliArgs::parse();
    let cfg = AppConfig::load(&args)?;

    let (mut backend, mode): (Box<dyn ApiBackend>, NodeMode) = if cfg.mock {
        let mode = cfg.mode_override.unwrap_or(NodeMode::Compute);
        (Box::new(MockBackend::new(mode)), mode)
    } else {
        let client = FerrovirtClient::new(
            &cfg.api_url,
            cfg.request_timeout_secs,
            cfg.insecure_tls,
        )?;
        let detected = match cfg.mode_override {
            Some(m) => m,
            None => client
                .fetch_sys_info()
                .map(|info| NodeMode::from_role_str(&info.role))
                .unwrap_or(NodeMode::Compute),
        };
        (Box::new(client), detected)
    };

    let mut app = App::new(cfg, mode, backend.as_ref());
    run_tui(&mut app, backend.as_mut())
}

fn run_tui(app: &mut App, backend: &mut dyn ApiBackend) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let term_backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(term_backend)?;

    let res = event_loop(&mut terminal, app, backend);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    res
}

fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
    backend: &mut dyn ApiBackend,
) -> Result<()> {
    let refresh_every = Duration::from_secs(app.config.refresh_secs);

    while !app.should_quit {
        terminal.draw(|frame| ui::draw(frame, app))?;

        if event::poll(Duration::from_millis(250))? {
            if let Event::Key(key) = event::read()? {
                actions::handle_key(app, backend, key);
            }
        }

        if app.modal.is_none() && app.last_refresh.elapsed() >= refresh_every {
            app.refresh(backend);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_compute_and_management_snapshots() {
        let mut comp = MockBackend::new(NodeMode::Compute);
        assert!(!comp.is_authenticated());
        comp.login("root", "secret").unwrap();
        assert!(comp.is_authenticated());
        let s_comp = comp.fetch_snapshot(NodeMode::Compute);
        assert_eq!(s_comp.sys_info.role, "compute");
        assert!(!s_comp.services.is_empty());

        let mgmt = MockBackend::new(NodeMode::Management);
        let s_mgmt = mgmt.fetch_snapshot(NodeMode::Management);
        assert_eq!(s_mgmt.sys_info.role, "management");
        assert!(!s_mgmt.health_checks.is_empty());
        assert_eq!(s_mgmt.overview.hosts_connected, 2);
    }

    #[test]
    fn role_detection_maps_expected_modes() {
        assert_eq!(NodeMode::from_role_str("management"), NodeMode::Management);
        assert_eq!(NodeMode::from_role_str("compute"), NodeMode::Compute);
        assert_eq!(NodeMode::from_role_str("standalone"), NodeMode::Compute);
    }

    #[test]
    fn ui_renders_english_ascii_only_and_narrow_sidebar() {
        use crate::app::menu::MenuAction;
        use crate::app::Screen;
        use ratatui::backend::TestBackend;

        let test_cfg = AppConfig {
            api_url: "http://127.0.0.1:8080".into(),
            mode_override: None,
            mock: true,
            kiosk: false,
            refresh_secs: 5,
            request_timeout_secs: 10,
            insecure_tls: true,
            default_username: None,
        };

        assert_eq!(test_cfg.resolved_default_username(NodeMode::Management), "admin");
        assert_eq!(test_cfg.resolved_default_username(NodeMode::Compute), "root");
        assert!(
            crate::app::menu::menu_for_mode(NodeMode::Management)
                .iter()
                .any(|m| m.action == MenuAction::ConfigurePassword),
            "management DCUI menu must expose ConfigurePassword"
        );

        for mode in [NodeMode::Compute, NodeMode::Management] {
            let backend = MockBackend::new(mode);
            let mut app = App::new(test_cfg.clone(), mode, &backend);

            let side_w_140 = ui::menu_screen::sidebar_width(138, &app);
            assert!(side_w_140 <= 34, "sidebar too wide on 140-col screen: {side_w_140}");
            let side_w_80 = ui::menu_screen::sidebar_width(78, &app);
            assert!(side_w_80 <= 34, "sidebar too wide on 80-col screen: {side_w_80}");

            let screens = [
                Screen::MainStatus,
                Screen::CustomizationMenu,
                Screen::SubPage(MenuAction::ViewSupportInfo),
            ];
            for (w, h) in [(120u16, 32u16), (80u16, 24u16)] {
                for screen in &screens {
                    app.screen = screen.clone();
                    let tb = TestBackend::new(w, h);
                    let mut term = Terminal::new(tb).unwrap();
                    term.draw(|f| ui::draw(f, &app)).unwrap();

                    let buf = term.backend().buffer();
                    for cell in buf.content() {
                        for ch in cell.symbol().chars() {
                            let is_ascii = ch.is_ascii();
                            let is_box_drawing = ('\u{2500}'..='\u{257F}').contains(&ch);
                            assert!(
                                is_ascii || is_box_drawing,
                                "unexpected non-ASCII glyph {:?} (U+{:04X}) in {:?}/{:?}",
                                ch,
                                ch as u32,
                                mode,
                                screen
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn parses_real_ip_json_and_ferrovirt_internal_ports_dhcp() {
        use crate::api::client::{parse_local_ip_json, FerrovirtClient};

        let addr_json = r#"[
          {"ifname":"lo","flags":["LOOPBACK","UP","LOWER_UP"],"operstate":"UNKNOWN","address":"00:00:00:00:00:00",
           "addr_info":[{"family":"inet","local":"127.0.0.1","prefixlen":8}]},
          {"ifname":"br-ex","flags":["BROADCAST","MULTICAST","UP","LOWER_UP"],"operstate":"UNKNOWN","address":"d0:50:99:fe:31:70",
           "addr_info":[{"family":"inet","local":"10.8.1.199","prefixlen":24,"scope":"global","dynamic":true}]}
        ]"#;
        let route_json = r#"[{"dst":"default","gateway":"10.8.1.1","dev":"br-ex","protocol":"dhcp","prefsrc":"10.8.1.199"}]"#;
        let resolv = "nameserver 223.5.5.5\nnameserver 8.8.8.8\n";

        let ports = parse_local_ip_json(addr_json, route_json, resolv);
        assert_eq!(ports.len(), 1);
        assert_eq!(ports[0].name, "br-ex");
        assert_eq!(ports[0].ip, "10.8.1.199");
        assert_eq!(ports[0].prefix, 24);
        assert_eq!(ports[0].gateway, "10.8.1.1");
        assert_eq!(ports[0].dns, "223.5.5.5");
        assert!(ports[0].dhcp);
        assert!(ports[0].link_up);

        let api_json = serde_json::json!([
            {
                "name": "br-ex",
                "mac": "d0:50:99:fe:31:70",
                "operstate": "UNKNOWN",
                "ip_addresses": [
                    {
                        "method": "dhcp",
                        "ip_address": "10.8.1.199",
                        "ipv4_prefix": 24,
                        "gateway": "10.8.1.1",
                        "dns": "223.5.5.5"
                    }
                ]
            }
        ]);
        let api_ports = FerrovirtClient::parse_ports(&api_json);
        assert_eq!(api_ports.len(), 1);
        assert_eq!(api_ports[0].ip, "10.8.1.199");
        assert_eq!(api_ports[0].prefix, 24);
        assert_eq!(api_ports[0].gateway, "10.8.1.1");
        assert_eq!(api_ports[0].dns, "223.5.5.5");
        assert!(api_ports[0].dhcp);
    }

    #[test]
    fn f2_menu_exposes_power_items_and_f12_enforces_auth_and_confirm() {
        use crate::app::menu::MenuAction;
        use crate::app::{AuthTarget, ConfirmAction, Modal, Screen};
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

        let key = |code: KeyCode| KeyEvent::new(code, KeyModifiers::NONE);
        let test_cfg = AppConfig {
            api_url: "http://127.0.0.1:8080".into(),
            mode_override: None,
            mock: true,
            kiosk: false,
            refresh_secs: 5,
            request_timeout_secs: 10,
            insecure_tls: true,
            default_username: None,
        };

        for mode in [NodeMode::Compute, NodeMode::Management] {
            let items = crate::app::menu::menu_for_mode(mode);
            assert!(
                items.iter().any(|m| m.action == MenuAction::RebootSystem),
                "{mode:?} F2 menu missing Restart System"
            );
            assert!(
                items.iter().any(|m| m.action == MenuAction::ShutdownSystem),
                "{mode:?} F2 menu missing Shut Down System"
            );

            // 1. MainStatus <F12> while logged out must prompt Auth(PowerModal), then Power, then Confirm
            let mut backend = MockBackend::new(mode);
            let mut app = App::new(test_cfg.clone(), mode, &backend);
            actions::handle_key(&mut app, &mut backend, key(KeyCode::F(12)));
            match &app.modal {
                Some(Modal::Auth(f)) => assert_eq!(f.target, AuthTarget::PowerModal),
                other => panic!("expected Auth(PowerModal) on unauthenticated F12, got {other:?}"),
            }
            // Enter password and submit -> should open Modal::Power
            actions::handle_key(&mut app, &mut backend, key(KeyCode::Char('o')));
            actions::handle_key(&mut app, &mut backend, key(KeyCode::Char('k')));
            actions::handle_key(&mut app, &mut backend, key(KeyCode::Enter));
            assert!(matches!(app.modal, Some(Modal::Power)));
            assert!(backend.is_authenticated());

            // Press 's' in Power modal -> Confirm(ShutdownSystem)
            actions::handle_key(&mut app, &mut backend, key(KeyCode::Char('s')));
            assert!(matches!(
                app.modal,
                Some(Modal::Confirm {
                    action: ConfirmAction::ShutdownSystem,
                    ..
                })
            ));
            // Cancel on MainStatus must log out so session is not left open
            actions::handle_key(&mut app, &mut backend, key(KeyCode::Esc));
            assert!(app.modal.is_none());
            assert!(!backend.is_authenticated());

            // 2. <F2> login -> CustomizationMenu -> select Shut Down System -> Confirm -> Execute
            actions::handle_key(&mut app, &mut backend, key(KeyCode::F(2)));
            actions::handle_key(&mut app, &mut backend, key(KeyCode::Char('o')));
            actions::handle_key(&mut app, &mut backend, key(KeyCode::Enter));
            assert_eq!(app.screen, Screen::CustomizationMenu);
            assert!(backend.is_authenticated());

            let shut_idx = app
                .menu_items
                .iter()
                .position(|m| m.action == MenuAction::ShutdownSystem)
                .unwrap();
            app.menu_index = shut_idx;
            actions::handle_key(&mut app, &mut backend, key(KeyCode::Enter));
            assert!(matches!(
                app.modal,
                Some(Modal::Confirm {
                    action: ConfirmAction::ShutdownSystem,
                    ..
                })
            ));
            actions::handle_key(&mut app, &mut backend, key(KeyCode::Enter));
            match &app.modal {
                Some(Modal::Notice {
                    title,
                    body,
                    is_error,
                }) => {
                    assert_eq!(title, "Shut Down");
                    assert!(!is_error);
                    assert!(body.contains("shutdown"));
                }
                other => panic!("expected success Notice after shutdown confirm, got {other:?}"),
            }
            // Dismiss notice while in CustomizationMenu stays authenticated
            actions::handle_key(&mut app, &mut backend, key(KeyCode::Enter));
            assert!(backend.is_authenticated());

            // 3. <F12> inside CustomizationMenu opens Modal::Power -> 'r' -> Confirm(RebootSystem) -> Execute
            actions::handle_key(&mut app, &mut backend, key(KeyCode::F(12)));
            assert!(matches!(app.modal, Some(Modal::Power)));
            actions::handle_key(&mut app, &mut backend, key(KeyCode::Char('r')));
            assert!(matches!(
                app.modal,
                Some(Modal::Confirm {
                    action: ConfirmAction::RebootSystem,
                    ..
                })
            ));
            actions::handle_key(&mut app, &mut backend, key(KeyCode::Char('y')));
            match &app.modal {
                Some(Modal::Notice {
                    title,
                    body,
                    is_error,
                }) => {
                    assert_eq!(title, "Restart");
                    assert!(!is_error);
                    assert!(body.contains("reboot"));
                }
                other => panic!("expected success Notice after reboot confirm, got {other:?}"),
            }
        }
    }
}
