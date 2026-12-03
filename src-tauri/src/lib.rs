mod accounts;
mod instances;
mod launch;
mod modrinth;
mod paths;
mod resources;

use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, State, WindowEvent,
};

struct CloseToTray(AtomicBool);
struct DiscordPresence(Mutex<Option<(String, DiscordIpcClient)>>);
const DISCORD_APPLICATION_ID: &str = "1573743438065832026";

fn show_main_window(app: &tauri::AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        eprintln!("A janela principal do Starply não foi encontrada.");
        return;
    };
    if let Err(error) = window.show() {
        eprintln!("Não foi possível mostrar a janela do Starply: {error}");
    }
    if let Err(error) = window.set_focus() {
        eprintln!("Não foi possível focar a janela do Starply: {error}");
    }
}

#[tauri::command]
fn set_close_to_tray(enabled: bool, setting: State<'_, CloseToTray>) {
    setting.0.store(enabled, Ordering::Relaxed);
}

#[tauri::command]
fn set_discord_presence(enabled: bool, presence: State<'_, DiscordPresence>) -> Result<(), String> {
    let mut current = presence
        .0
        .lock()
        .map_err(|error| format!("Não foi possível acessar o Discord Rich Presence: {error}"))?;

    if !enabled {
        if let Some((_, mut client)) = current.take() {
            let mut errors = Vec::new();
            if let Err(error) = client.clear_activity() {
                errors.push(format!(
                    "Não foi possível limpar a atividade do Discord: {error}"
                ));
            }
            if let Err(error) = client.close() {
                errors.push(format!(
                    "Não foi possível encerrar a conexão com Discord: {error}"
                ));
            }
            if !errors.is_empty() {
                return Err(errors.join(" "));
            }
        }
        return Ok(());
    }

    if let Some((active_id, client)) = current.as_mut() {
        if active_id == DISCORD_APPLICATION_ID {
            return client
                .set_activity(
                    activity::Activity::new()
                        .details("Usando o Starply")
                        .state("Launcher aberto"),
                )
                .map_err(|error| {
                    format!("Não foi possível atualizar a atividade do Discord: {error}")
                });
        }
    }

    if let Some((_, mut client)) = current.take() {
        if let Err(error) = client.clear_activity() {
            eprintln!("Não foi possível limpar a atividade anterior do Discord: {error}");
        }
        if let Err(error) = client.close() {
            eprintln!("Não foi possível encerrar a conexão anterior com Discord: {error}");
        }
    }

    let mut client = DiscordIpcClient::new(DISCORD_APPLICATION_ID);
    client
        .connect()
        .map_err(|error| format!("Não foi possível conectar ao Discord: {error}"))?;
    if let Err(error) = client.set_activity(
        activity::Activity::new()
            .details("Usando o Starply")
            .state("Launcher aberto"),
    ) {
        if let Err(close_error) = client.close() {
            eprintln!("Não foi possível encerrar a conexão com Discord: {close_error}");
        }
        return Err(format!(
            "Não foi possível definir a atividade do Discord: {error}"
        ));
    }

    *current = Some((DISCORD_APPLICATION_ID.to_string(), client));
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(CloseToTray(AtomicBool::new(false)))
        .manage(DiscordPresence(Mutex::new(None)))
        .manage(launch::GameSupervisor::default())
        .manage(accounts::MicrosoftLoginState::default())
        .setup(|app| {
            let open = MenuItem::with_id(app, "open", "Abrir Starply", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Sair do Starply", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            let icon = app
                .default_window_icon()
                .cloned()
                .expect("ícone padrão do Starply ausente");

            TrayIconBuilder::new()
                .icon(icon)
                .menu(&menu)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => show_main_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        show_main_window(tray.app_handle());
                    }
                })
                .build(app)?;

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.state::<CloseToTray>().0.load(Ordering::Relaxed) {
                    api.prevent_close();
                    if let Err(error) = window.hide() {
                        eprintln!("Não foi possível ocultar o launcher na bandeja: {error}");
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            accounts::load_accounts,
            accounts::add_offline_account,
            accounts::start_microsoft_login,
            accounts::poll_microsoft_login,
            accounts::cancel_microsoft_login,
            accounts::set_active_account,
            accounts::remove_account,
            accounts::save_locker_asset,
            instances::load_instances,
            instances::save_instances,
            modrinth::install_modrinth_project,
            resources::get_resource_usage,
            launch::launch_minecraft,
            launch::get_minecraft_runtime,
            launch::stop_minecraft,
            launch::open_instance_folder,
            set_close_to_tray,
            set_discord_presence
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o aplicativo Starply");
}
