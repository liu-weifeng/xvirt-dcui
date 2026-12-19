use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::api::{ApiBackend, PowerAction};
use crate::app::menu::MenuAction;
use crate::app::{App, AuthForm, AuthTarget, ConfirmAction, Modal, NetworkForm, PasswordForm, Screen};

pub fn handle_key(app: &mut App, backend: &mut dyn ApiBackend, key: KeyEvent) {
    // Ctrl+C exits unless kiosk mode is enabled.
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        if !app.config.kiosk {
            app.should_quit = true;
        }
        return;
    }

    // Active modal takes full priority.
    if app.modal.is_some() {
        handle_modal_key(app, backend, key);
        return;
    }

    match app.screen {
        Screen::MainStatus => handle_main_status_key(app, backend, key),
        Screen::CustomizationMenu => handle_menu_key(app, backend, key),
        Screen::SubPage(action) => handle_subpage_key(app, backend, action, key),
    }
}

fn open_auth_modal(app: &mut App, target: AuthTarget) {
    app.modal = Some(Modal::Auth(AuthForm {
        username: app.config.resolved_default_username(app.mode),
        password: String::new(),
        active_field: 1,
        error: None,
        target,
    }));
}

fn open_power_confirm(app: &mut App, action: PowerAction) {
    match action {
        PowerAction::Shutdown => {
            app.modal = Some(Modal::Confirm {
                title: "Shut Down System".into(),
                body: "Are you sure you want to shut down this system?\nRunning services and active connections will be stopped.".into(),
                action: ConfirmAction::ShutdownSystem,
            });
        }
        PowerAction::Reboot => {
            app.modal = Some(Modal::Confirm {
                title: "Restart System".into(),
                body: "Are you sure you want to restart this system?\nRunning services and active connections will be interrupted.".into(),
                action: ConfirmAction::RebootSystem,
            });
        }
    }
}

fn handle_main_status_key(app: &mut App, backend: &mut dyn ApiBackend, key: KeyEvent) {
    match key.code {
        KeyCode::F(2) => {
            if backend.is_authenticated() {
                app.screen = Screen::CustomizationMenu;
            } else {
                open_auth_modal(app, AuthTarget::CustomizationMenu);
            }
        }
        KeyCode::F(5) | KeyCode::Char('r') => {
            app.refresh(backend);
        }
        KeyCode::F(12) => {
            if backend.is_authenticated() {
                app.modal = Some(Modal::Power);
            } else {
                open_auth_modal(app, AuthTarget::PowerModal);
            }
        }
        KeyCode::Char('q') if !app.config.kiosk => {
            app.should_quit = true;
        }
        _ => {}
    }
}

fn handle_menu_key(app: &mut App, backend: &mut dyn ApiBackend, key: KeyEvent) {
    match key.code {
        KeyCode::Esc => {
            backend.logout();
            app.screen = Screen::MainStatus;
        }
        KeyCode::Up | KeyCode::Char('k') => {
            if app.menu_index > 0 {
                app.menu_index -= 1;
            } else if !app.menu_items.is_empty() {
                app.menu_index = app.menu_items.len() - 1;
            }
        }
        KeyCode::Down | KeyCode::Char('j') => {
            if !app.menu_items.is_empty() {
                app.menu_index = (app.menu_index + 1) % app.menu_items.len();
            }
        }
        KeyCode::F(5) | KeyCode::Char('r') => {
            app.refresh(backend);
        }
        KeyCode::F(12) => {
            app.modal = Some(Modal::Power);
        }
        KeyCode::Enter => {
            if let Some(item) = app.selected_menu().cloned() {
                enter_menu_action(app, backend, item.action);
            }
        }
        _ => {}
    }
}

fn enter_menu_action(app: &mut App, backend: &mut dyn ApiBackend, action: MenuAction) {
    app.list_index = 0;
    match action {
        MenuAction::ConfigurePassword => {
            app.password_form = PasswordForm::default();
            app.screen = Screen::SubPage(action);
        }
        MenuAction::ConfigureManagementNetwork => {
            app.refresh(backend);
            app.network_form = NetworkForm::from_snapshot(&app.snapshot);
            app.screen = Screen::SubPage(action);
        }
        MenuAction::RestartManagementNetwork => {
            app.modal = Some(Modal::Confirm {
                title: "Restart Management Network".into(),
                body: "Reload management network and trigger local host sync?\nThis may briefly interrupt active remote connections.".into(),
                action: ConfirmAction::RestartManagementNetwork,
            });
        }
        MenuAction::RebootSystem => {
            open_power_confirm(app, PowerAction::Reboot);
        }
        MenuAction::ShutdownSystem => {
            open_power_confirm(app, PowerAction::Shutdown);
        }
        _ => {
            app.refresh(backend);
            app.screen = Screen::SubPage(action);
        }
    }
}

fn handle_subpage_key(
    app: &mut App,
    backend: &mut dyn ApiBackend,
    action: MenuAction,
    key: KeyEvent,
) {
    if key.code == KeyCode::Esc {
        app.screen = Screen::CustomizationMenu;
        return;
    }

    match action {
        MenuAction::ConfigurePassword => handle_password_form(app, backend, key),
        MenuAction::ConfigureManagementNetwork => handle_network_form(app, backend, key),
        MenuAction::TestManagementNetwork => handle_net_test_form(app, backend, key),
        MenuAction::ConfigureEnrollment => match key.code {
            KeyCode::Char('u') | KeyCode::Char('U') => {
                app.modal = Some(Modal::Confirm {
                    title: "Force Local Unenroll".into(),
                    body: "Force local unenroll from management center?\nThis only clears local enrollment state without contacting the center.".into(),
                    action: ConfirmAction::ForceUnenroll,
                });
            }
            KeyCode::F(5) | KeyCode::Char('r') => app.refresh(backend),
            _ => {}
        },
        MenuAction::ClusterHostsOverview => {
            let len = app.snapshot.hosts.len();
            match key.code {
                KeyCode::Up | KeyCode::Char('k') if len > 0 => {
                    app.list_index = app.list_index.saturating_sub(1);
                }
                KeyCode::Down | KeyCode::Char('j') if len > 0 => {
                    app.list_index = (app.list_index + 1).min(len - 1);
                }
                KeyCode::Enter if len > 0 => {
                    let host_id = app.snapshot.hosts[app.list_index].id.clone();
                    match backend.sync_host(&host_id) {
                        Ok(msg) => app.show_notice("Host Sync", msg, false),
                        Err(e) => app.show_notice("Host Sync Failed", e.to_string(), true),
                    }
                }
                KeyCode::F(5) | KeyCode::Char('r') => app.refresh(backend),
                _ => {}
            }
        }
        MenuAction::AlertsAndHealth => {
            let len = app.snapshot.alerts.len();
            match key.code {
                KeyCode::Up | KeyCode::Char('k') if len > 0 => {
                    app.list_index = app.list_index.saturating_sub(1);
                }
                KeyCode::Down | KeyCode::Char('j') if len > 0 => {
                    app.list_index = (app.list_index + 1).min(len - 1);
                }
                KeyCode::Enter | KeyCode::Char('a') if len > 0 => {
                    let uuid = app.snapshot.alerts[app.list_index].uuid.clone();
                    match backend.ack_alert(&uuid) {
                        Ok(msg) => {
                            app.refresh(backend);
                            app.show_notice("Alert Acknowledged", msg, false);
                        }
                        Err(e) => app.show_notice("Ack Failed", e.to_string(), true),
                    }
                }
                KeyCode::F(5) | KeyCode::Char('r') => app.refresh(backend),
                _ => {}
            }
        }
        _ => {
            if matches!(key.code, KeyCode::F(5) | KeyCode::Char('r')) {
                app.refresh(backend);
            }
        }
    }
}

fn handle_password_form(app: &mut App, backend: &mut dyn ApiBackend, key: KeyEvent) {
    match key.code {
        KeyCode::Tab | KeyCode::Down => {
            app.password_form.active_field = (app.password_form.active_field + 1) % 3;
        }
        KeyCode::BackTab | KeyCode::Up => {
            app.password_form.active_field = (app.password_form.active_field + 2) % 3;
        }
        KeyCode::Backspace => {
            let f = match app.password_form.active_field {
                0 => &mut app.password_form.old_password,
                1 => &mut app.password_form.new_password,
                _ => &mut app.password_form.confirm_password,
            };
            f.pop();
        }
        KeyCode::Char(c) => {
            let f = match app.password_form.active_field {
                0 => &mut app.password_form.old_password,
                1 => &mut app.password_form.new_password,
                _ => &mut app.password_form.confirm_password,
            };
            f.push(c);
        }
        KeyCode::Enter => {
            if app.password_form.new_password != app.password_form.confirm_password {
                app.show_notice(
                    "Password Mismatch",
                    "New password and confirmation do not match.",
                    true,
                );
                return;
            }
            match backend.change_password(
                &app.password_form.old_password,
                &app.password_form.new_password,
            ) {
                Ok(msg) => {
                    app.password_form = PasswordForm::default();
                    app.screen = Screen::CustomizationMenu;
                    app.show_notice("Password Updated", msg, false);
                }
                Err(e) => app.show_notice("Change Password Failed", e.to_string(), true),
            }
        }
        _ => {}
    }
}

fn handle_network_form(app: &mut App, backend: &mut dyn ApiBackend, key: KeyEvent) {
    match key.code {
        KeyCode::Tab | KeyCode::Down => {
            app.network_form.active_field = (app.network_form.active_field + 1) % 6;
        }
        KeyCode::BackTab | KeyCode::Up => {
            app.network_form.active_field = (app.network_form.active_field + 5) % 6;
        }
        KeyCode::Char(' ') if app.network_form.active_field == 0 => {
            app.network_form.dhcp = !app.network_form.dhcp;
        }
        KeyCode::Backspace => {
            if let Some(buf) = active_network_buf(&mut app.network_form) {
                buf.pop();
            }
        }
        KeyCode::Char(c) => {
            if let Some(buf) = active_network_buf(&mut app.network_form) {
                buf.push(c);
            }
        }
        KeyCode::Enter => match app.network_form.to_request() {
            Ok(req) => {
                let host_id = app
                    .snapshot
                    .local_host
                    .as_ref()
                    .map(|h| h.id.clone())
                    .unwrap_or_else(|| "localhost".into());
                match backend.update_management_network(&host_id, &req) {
                    Ok(msg) => {
                        app.refresh(backend);
                        app.show_notice("Network Updated", msg, false);
                    }
                    Err(e) => app.show_notice("Network Update Failed", e.to_string(), true),
                }
            }
            Err(msg) => app.show_notice("Invalid Input", msg, true),
        },
        _ => {}
    }
}

fn active_network_buf(f: &mut NetworkForm) -> Option<&mut String> {
    match f.active_field {
        1 => Some(&mut f.ip),
        2 => Some(&mut f.prefix),
        3 => Some(&mut f.gateway),
        4 => Some(&mut f.dns),
        5 => Some(&mut f.vlan_id),
        _ => None,
    }
}

fn handle_net_test_form(app: &mut App, backend: &mut dyn ApiBackend, key: KeyEvent) {
    match key.code {
        KeyCode::Backspace => {
            app.net_test_form.target.pop();
        }
        KeyCode::Char(c) => {
            app.net_test_form.target.push(c);
        }
        KeyCode::Enter => {
            let target = app.net_test_form.target.trim().to_string();
            if target.is_empty() {
                app.net_test_form.last_result =
                    Some("Please enter a target IP address or hostname.".into());
                return;
            }
            match backend.test_management_network(&target) {
                Ok(msg) => app.net_test_form.last_result = Some(msg),
                Err(e) => app.net_test_form.last_result = Some(format!("Test failed: {e}")),
            }
        }
        _ => {}
    }
}

fn handle_modal_key(app: &mut App, backend: &mut dyn ApiBackend, key: KeyEvent) {
    let Some(modal) = app.modal.take() else {
        return;
    };

    match modal {
        Modal::Auth(mut form) => match key.code {
            KeyCode::Esc => {}
            KeyCode::Tab | KeyCode::Up | KeyCode::Down => {
                form.active_field = 1 - form.active_field;
                app.modal = Some(Modal::Auth(form));
            }
            KeyCode::Backspace => {
                if form.active_field == 0 {
                    form.username.pop();
                } else {
                    form.password.pop();
                }
                app.modal = Some(Modal::Auth(form));
            }
            KeyCode::Char(c) => {
                if form.active_field == 0 {
                    form.username.push(c);
                } else {
                    form.password.push(c);
                }
                app.modal = Some(Modal::Auth(form));
            }
            KeyCode::Enter => match backend.login(&form.username, &form.password) {
                Ok(()) => {
                    app.refresh(backend);
                    match form.target {
                        AuthTarget::CustomizationMenu => {
                            app.screen = Screen::CustomizationMenu;
                        }
                        AuthTarget::PowerModal => {
                            app.modal = Some(Modal::Power);
                        }
                    }
                }
                Err(e) => {
                    form.password.clear();
                    form.error = Some(e.to_string());
                    app.modal = Some(Modal::Auth(form));
                }
            },
            _ => app.modal = Some(Modal::Auth(form)),
        },
        Modal::Power => match key.code {
            KeyCode::Esc => {
                if app.screen == Screen::MainStatus {
                    backend.logout();
                }
            }
            KeyCode::F(2) | KeyCode::Char('s') | KeyCode::Char('S') => {
                open_power_confirm(app, PowerAction::Shutdown);
            }
            KeyCode::F(11) | KeyCode::Char('r') | KeyCode::Char('R') => {
                open_power_confirm(app, PowerAction::Reboot);
            }
            _ => app.modal = Some(Modal::Power),
        },
        Modal::Confirm {
            title,
            body,
            action,
        } => match key.code {
            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                if app.screen == Screen::MainStatus {
                    backend.logout();
                }
            }
            KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => match action {
                ConfirmAction::RestartManagementNetwork => {
                    let host_id = app
                        .snapshot
                        .local_host
                        .as_ref()
                        .map(|h| h.id.clone())
                        .unwrap_or_else(|| "localhost".into());
                    match backend.sync_host(&host_id) {
                        Ok(msg) => {
                            app.refresh(backend);
                            app.show_notice("Management Network Reloaded", msg, false);
                        }
                        Err(e) => app.show_notice("Reload Failed", e.to_string(), true),
                    }
                }
                ConfirmAction::ForceUnenroll => match backend.force_unenroll() {
                    Ok(msg) => {
                        app.refresh(backend);
                        app.show_notice("Unenrolled", msg, false);
                    }
                    Err(e) => app.show_notice("Unenroll Failed", e.to_string(), true),
                },
                ConfirmAction::ShutdownSystem => match backend.power_action(PowerAction::Shutdown) {
                    Ok(msg) => app.show_notice("Shut Down", msg, false),
                    Err(e) => app.show_notice("Shut Down Failed", e.to_string(), true),
                },
                ConfirmAction::RebootSystem => match backend.power_action(PowerAction::Reboot) {
                    Ok(msg) => app.show_notice("Restart", msg, false),
                    Err(e) => app.show_notice("Restart Failed", e.to_string(), true),
                },
            },
            _ => {
                app.modal = Some(Modal::Confirm {
                    title,
                    body,
                    action,
                })
            }
        },
        Modal::Notice { .. } => {
            if matches!(key.code, KeyCode::Enter | KeyCode::Esc | KeyCode::Char(' ')) {
                if app.screen == Screen::MainStatus {
                    backend.logout();
                }
            } else {
                app.modal = Some(modal);
            }
        }
    }
}
