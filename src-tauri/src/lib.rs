mod auth;
mod igdb;
mod capture;
#[cfg(target_os = "macos")]
mod macos_capture;
mod commands;
mod ffmpeg;
mod diagnostics;
mod discord_rpc;
mod epic_local;
#[cfg(target_os = "linux")]
mod heroic_local;
mod launchers_local;
mod models;
mod ocr;
mod optimizer;
mod overlay;
mod platform;
mod plugins;
mod proc_scan;
mod save_manager;
mod steam_api;
mod steam_local;
mod storage;
mod thumbs;
mod valorant;
mod vdf;
mod watcher;

use commands::{
    add_custom_game, add_timeline_bookmark, apply_boost_preset, apply_windows_gaming_baseline,
    capture_clip_frame, check_for_update, clean_shader_and_temp_cache, compress_for_discord,
    copy_capture_to_clipboard, delete_capture, download_and_install_update, get_boost_status, get_clip_waveform,
    get_app_version, get_discord_rpc_status, get_epic_path, get_launcher_diagnostics, export_launcher_diagnostics, get_game_achievements, get_game_details, get_games,
    get_hd_backdrop, get_latest_overlay_toast, get_playtime_analytics, get_prism_instance_details, export_playtime_csv, get_replay_status, get_storage_overview,
    get_running_games, get_plugins, set_plugin_enabled, get_settings, get_steam_path, get_steam_social, get_uninstalled_steam_games, install_steam_game, import_playnite_custom_games, install_cs2_gsi,
    debug_log, get_debug_log_path, get_platform_info, get_microphone_input_level, install_dota2_gsi, launch_game, list_audio_devices, list_captures, open_app_data_folder,
    open_captures_folder, open_game_folder, remove_custom_game, set_custom_game_logo, set_game_discord_rpc_profile, rename_capture,
    reset_custom_heroes, reset_local_playtime_data, restore_boost, run_manual_boost, save_replay_clip, save_settings,
    send_capture_to_discord_webhook, set_custom_hero, set_game_boost_config, share_clip_link,
    start_replay_buffer, stop_game, stop_replay_buffer, take_screenshot,
    test_overlay_notification, toggle_favorite, toggle_pin_capture, trim_clip, uninstall_app,
    update_boost_settings, update_capture_settings, update_discord_settings, update_preferences,
    update_profile_customization, update_cloud_sync_settings, test_supabase_connection,
    apply_clip_audio_volumes,
};
use tauri_plugin_global_shortcut::ShortcutState;
use tauri_plugin_deep_link::DeepLinkExt;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, WindowEvent,
};

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        capture::handle_global_shortcut(app, shortcut);
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--background"]),
        ))
        .setup(|app| {
            let deep_link_handle = app.handle().clone();
            if let Some(urls) = app.deep_link().get_current()? {
                for url in urls {
                    let handle = deep_link_handle.clone();
                    tauri::async_runtime::spawn(auth::handle_deep_link(handle, url.to_string()));
                }
            }
            let event_handle = deep_link_handle.clone();
            app.deep_link().on_open_url(move |event| {
                for url in event.urls() {
                    let handle = event_handle.clone();
                    tauri::async_runtime::spawn(auth::handle_deep_link(handle, url.to_string()));
                }
            });
            let handle = app.handle().clone();
            let settings = storage::load_settings(&handle);

            // Keep the process alive when the main window is closed. The tray
            // remains available on the macOS menu bar and Windows notification area.
            let (open_label, quit_label) = match settings.language.as_str() {
                "fr" => ("Ouvrir Game Launcher", "Quitter Game Launcher"),
                "es" => ("Abrir Game Launcher", "Salir de Game Launcher"),
                "de" => ("Game Launcher öffnen", "Game Launcher beenden"),
                _ => ("Open Game Launcher", "Quit Game Launcher"),
            };
            let open_item = MenuItem::with_id(app, "show", open_label, true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", quit_label, true, None::<&str>)?;
            let tray_menu = Menu::with_items(app, &[&open_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&tray_menu)
                .tooltip("Game Launcher")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let tray = tray_builder.build(app)?;
            app.manage(tray);

            if let Some(window) = app.get_webview_window("main") {
                let close_window = window.clone();
                window.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = close_window.hide();
                    }
                });

                // The autostart plugin registers --background so login launches
                // keep the UI hidden until the user clicks the tray/menu-bar icon.
                if std::env::args().any(|arg| arg == "--background") {
                    let _ = window.hide();
                }
            }

            let _ = capture::sync_global_shortcuts(&handle, &settings.capture);
            // Restore the saved Supabase refresh token on every launch. The
            // refresh lock in auth.rs prevents races with the background watcher.
            if settings.sync_mode == "custom"
                && !settings.supabase_url.trim().is_empty()
                && !settings.supabase_anon_key.trim().is_empty()
            {
                let auth_app = handle.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(error) = auth::restore_session(auth_app).await {
                        eprintln!("Game Launcher account restore failed: {error}");
                    }
                });
            }
            if settings.capture.auto_start_replay {
                let bg = handle.clone();
                std::thread::spawn(move || {
                    let _ = capture::start_replay_buffer(&bg);
                });
            }
            if settings.discord_rpc_enabled && settings.discord_rpc_show_idle && !settings.discord_rpc_only_selected_games {
                let discord_enabled = settings.discord_rpc_enabled;
                let discord_client_id = settings.discord_client_id.clone();
                std::thread::spawn(move || {
                    discord_rpc::sync_discord_presence(
                        discord_enabled,
                        &discord_client_id,
                        None,
                    );
                });
            }
            // Remove stale dedicated-GPU preferences left by earlier Kuro builds.
            std::thread::spawn(optimizer::repair_gpu_preferences_once);
            let rt_app = handle.clone();
            optimizer::start_realtime_boost_daemon(rt_app);
            watcher::start_background_watcher(handle);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_steam_path,
            get_epic_path,
            get_launcher_diagnostics,
            export_launcher_diagnostics,
            get_games,
            get_plugins,
            set_plugin_enabled,
            get_uninstalled_steam_games,
            install_steam_game,
            get_storage_overview,
            get_playtime_analytics,
            reset_local_playtime_data,
            export_playtime_csv,
            launch_game,
            get_running_games,
            stop_game,
            get_settings,
            save_settings,
            update_preferences,
            update_cloud_sync_settings,
            test_supabase_connection,
            auth::game_launcher_sign_up,
            auth::game_launcher_sync_now,
            auth::game_launcher_reset_cloud_playtime_data,
            auth::game_launcher_resend_confirmation,
            auth::game_launcher_sign_in,
            auth::game_launcher_restore_session,
            auth::game_launcher_auth_status,
            auth::game_launcher_sign_out,
            update_profile_customization,
            update_discord_settings,
            get_discord_rpc_status,
            send_capture_to_discord_webhook,
            get_boost_status,
            update_boost_settings,
            apply_boost_preset,
            set_game_boost_config,
            apply_windows_gaming_baseline,
            run_manual_boost,
            restore_boost,
            clean_shader_and_temp_cache,
            get_game_achievements,
            update_capture_settings,
            toggle_favorite,
            add_custom_game,
            import_playnite_custom_games,
            remove_custom_game,
            set_custom_game_logo,
            set_game_discord_rpc_profile,
            get_steam_social,
            get_hd_backdrop,
            get_game_details,
            get_prism_instance_details,
            set_custom_hero,
            open_game_folder,
            open_app_data_folder,
            uninstall_app,
            reset_custom_heroes,
            install_cs2_gsi,
            install_dota2_gsi,
            list_audio_devices,
            get_microphone_input_level,
            get_platform_info,
            ffmpeg::install_ffmpeg,
            igdb::get_igdb_status,
            igdb::set_igdb_credentials,
            igdb::clear_igdb_credentials,
            igdb::test_igdb_connection,
            igdb::search_igdb_games,
            commands::get_autostart_enabled,
            commands::set_autostart_enabled,
            debug_log,
            get_debug_log_path,
            get_replay_status,
            start_replay_buffer,
            stop_replay_buffer,
            save_replay_clip,
            trim_clip,
            apply_clip_audio_volumes,
            compress_for_discord,
            share_clip_link,
            get_clip_waveform,
            capture_clip_frame,
            rename_capture,
            add_timeline_bookmark,
            get_latest_overlay_toast,
            test_overlay_notification,
            copy_capture_to_clipboard,
            toggle_pin_capture,
            take_screenshot,
            list_captures,
            delete_capture,
            open_captures_folder,
            get_app_version,
            check_for_update,
            download_and_install_update,
            save_manager::save_manager_status,
            save_manager::save_manager_set_ludusavi_path,
            save_manager::save_manager_install_ludusavi,
            save_manager::download_playnite_exporter,
            save_manager::save_manager_launch_gui,
            save_manager::save_manager_run,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|_app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            capture::stop_replay_buffer_process();
            discord_rpc::disconnect_discord_rpc();
            let _ = optimizer::restore_after_game();
        }
    });
}
