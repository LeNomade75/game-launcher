mod auth;
mod capture;
mod commands;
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
mod save_manager;
mod steam_api;
mod steam_local;
mod storage;
mod thumbs;
mod vdf;
mod watcher;

use commands::{
    add_custom_game, add_timeline_bookmark, apply_boost_preset, apply_windows_gaming_baseline,
    capture_clip_frame, check_for_update, clean_shader_and_temp_cache, compress_for_discord,
    copy_capture_to_clipboard, delete_capture, download_and_install_update, get_boost_status, get_clip_waveform,
    get_discord_rpc_status, get_epic_path, get_game_achievements, get_game_details, get_games,
    get_hd_backdrop, get_latest_overlay_toast, get_playtime_analytics, export_playtime_csv, get_replay_status,
    get_running_games, get_settings, get_steam_path, get_steam_social, import_playnite_custom_games, install_cs2_gsi,
    debug_log, get_debug_log_path, get_platform_info, install_dota2_gsi, launch_game, list_audio_devices, list_captures, open_app_data_folder,
    open_captures_folder, open_game_folder, remove_custom_game, rename_capture,
    reset_custom_heroes, reset_local_playtime_data, restore_boost, run_manual_boost, save_replay_clip, save_settings,
    send_capture_to_discord_webhook, set_custom_hero, set_game_boost_config, share_clip_link,
    start_replay_buffer, stop_game, stop_replay_buffer, take_screenshot,
    test_overlay_notification, toggle_favorite, toggle_pin_capture, trim_clip, uninstall_app,
    update_boost_settings, update_capture_settings, update_discord_settings, update_preferences,
    update_profile_customization, update_cloud_sync_settings, test_supabase_connection,
};
use tauri_plugin_global_shortcut::ShortcutState;
use tauri_plugin_deep_link::DeepLinkExt;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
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
            if settings.discord_rpc_enabled {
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
            let rt_app = handle.clone();
            optimizer::start_realtime_boost_daemon(rt_app);
            watcher::start_background_watcher(handle);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_steam_path,
            get_epic_path,
            get_games,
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
            get_steam_social,
            get_hd_backdrop,
            get_game_details,
            set_custom_hero,
            open_game_folder,
            open_app_data_folder,
            uninstall_app,
            reset_custom_heroes,
            install_cs2_gsi,
            install_dota2_gsi,
            list_audio_devices,
            get_platform_info,
            debug_log,
            get_debug_log_path,
            get_replay_status,
            start_replay_buffer,
            stop_replay_buffer,
            save_replay_clip,
            trim_clip,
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
            check_for_update,
            download_and_install_update,
            save_manager::save_manager_status,
            save_manager::save_manager_set_ludusavi_path,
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
