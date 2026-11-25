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
}
