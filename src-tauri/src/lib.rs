//! SeedreamPlayground Tauri 后端入口。
//! 注册全部命令，初始化应用状态（reqwest client、设置、历史）。

mod ark_api;
mod commands;
mod downloader;
mod error;
mod events;
mod history;
mod models;
mod settings;

use std::sync::Arc;

use tauri::Manager;

use commands::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger_init();

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let settings_repo = Arc::new(
                settings::SettingsRepo::load(app.handle())
                    .map_err(|e| format!("设置加载失败: {}", e))?,
            );
            let history_repo = Arc::new(
                history::HistoryRepo::load(app.handle())
                    .map_err(|e| format!("历史记录加载失败: {}", e))?,
            );
            app.manage(AppState::new(settings_repo, history_repo));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::validate_api_key,
            commands::pick_directory,
            commands::generate,
            commands::generate_stream,
            commands::cancel_generate,
            commands::list_records,
            commands::list_sessions,
            commands::upsert_record,
            commands::delete_record,
            commands::delete_session,
            commands::export_session_images,
            commands::rename_session,
            commands::rename_record,
            commands::toggle_favorite,
            commands::download_image,
            commands::pick_ref_images,
            commands::open_path,
            commands::open_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn env_logger_init() {
    // 轻量日志初始化：无外部依赖，log crate 宏在无 logger 时为空操作。
    // 使用 env_logger（Cargo 已引入）按 RUST_LOG 过滤，默认 info。
    let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .try_init();
}
