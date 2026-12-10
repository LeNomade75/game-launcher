mod capture;
mod commands;
mod diagnostics;
mod discord_rpc;
mod epic_local;
mod gamepad;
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
    copy_capture_to_clipboard, delete_capture, download_and_install_update, open_release_page, get_boost_status, get_clip_waveform,
    get_discord_rpc_status, get_epic_path, get_launcher_diagnostics, export_launcher_diagnostics, get_game_achievements, get_game_details, get_games,
    get_hd_backdrop, get_latest_overlay_toast, get_playtime_analytics, get_replay_status,
    debug_log, get_debug_log_path, get_platform_info, get_gamepad_status, get_plugins, get_running_games, get_settings, get_steam_path, get_steam_social, get_uninstalled_steam_games, install_cs2_gsi,
    install_dota2_gsi, install_steam_game, launch_game, list_audio_devices, list_captures, open_app_data_folder,
    open_captures_folder, open_game_folder, remove_custom_game, rename_capture,
    reset_custom_heroes, restore_boost, run_manual_boost, save_replay_clip, save_settings,
    send_capture_to_discord_webhook, set_custom_hero, set_plugin_enabled, update_gamepad_settings, set_game_boost_config, share_clip_link,
    start_replay_buffer, stop_game, stop_replay_buffer, take_screenshot,
    test_overlay_notification, toggle_favorite, toggle_pin_capture, trim_clip, uninstall_app,
    update_boost_settings, update_capture_settings, update_discord_settings, update_preferences,
    update_profile_customization,
};
use tauri_plugin_global_shortcut::ShortcutState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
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
            let handle = app.handle().clone();
            let settings = storage::load_settings(&handle);
            let _ = capture::sync_global_shortcuts(&handle, &settings.capture);
            gamepad::apply_settings(settings.gamepad_enabled, settings.gamepad_home_shortcut);
            gamepad::start_gamepad_thread(handle.clone());
            if settings.capture.auto_start_replay {
                let bg = handle.clone();
                std::thread::spawn(move || {
                    let _ = capture::start_replay_buffer(&bg);
                });
            }
            std::thread::spawn(|| {
                discord_rpc::sync_discord_presence(true, discord_rpc::DEFAULT_DISCORD_CLIENT_ID, None);
            });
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
            get_playtime_analytics,
            launch_game,
            get_running_games,
            stop_game,
            get_settings,
            save_settings,
            get_plugins,
            set_plugin_enabled,
            get_gamepad_status,
            update_gamepad_settings,
            update_preferences,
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
            open_release_page,
            get_uninstalled_steam_games,
            install_steam_game,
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
