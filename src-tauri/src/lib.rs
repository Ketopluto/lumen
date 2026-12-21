mod commands;
mod models;
mod services;
mod utils;

use services::database::Database;
use services::desktop;
use services::scheduler::SlideshowScheduler;
use services::wallpaper_engine::{self, LiveState};
use std::sync::Arc;
use tauri::{AppHandle, Manager};

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    // The UI is unloaded while in the tray; rebuild it off the event-loop thread.
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = create_main(&app) {
            log::warn!("Could not open the main window: {}", e);
        }
    });
}

/// The main window isn't kept alive in the tray: closing it frees the whole UI webview,
/// so Lumen costs only a few MB in the background (plus the live wallpaper, if one is playing).
fn create_main(app: &AppHandle) -> Result<(), String> {
    if app.get_webview_window("main").is_some() {
        return Ok(());
    }
    // A visible window means Lumen belongs in the Dock and owns the menu bar again.
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    let mut config = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == "main")
        .cloned()
        .ok_or("missing main window config")?;
    config.visible = true;
    let builder = tauri::WebviewWindowBuilder::from_config(app, &config)
        .map_err(|e| e.to_string())?
        .initialization_script(desktop::bootstrap_script());
    // macOS draws its own traffic lights, so it keeps the system frame and floats them over the
    // content instead of the custom titlebar the other platforms draw.
    #[cfg(target_os = "macos")]
    let builder = builder
        .decorations(true)
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true);
    let window = builder.build().map_err(|e| e.to_string())?;
    let _ = window.set_focus();
    Ok(())
}

/// Sets one file as the wallpaper, off the caller's thread.
fn apply_file(app: &AppHandle, path: std::path::PathBuf) {
    let path = path.to_string_lossy().to_string();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let db = app.state::<Arc<Database>>().inner().clone();
        let fit = db.settings().fit_mode;
        let info = models::WallpaperInfo::from_local(&path);
        if let Err(e) = wallpaper_engine::apply(&app, &db, &info, &fit, None).await {
            log::warn!("Could not set {} as wallpaper: {}", path, e);
        }
    });
}

/// `lumen.exe <image-or-video>` sets that file as the wallpaper — also when Lumen is already
/// running (the second instance forwards its arguments here). Returns true if a file was given.
fn apply_from_args(app: &AppHandle, args: &[String], cwd: &str) -> bool {
    let Some(path) = args
        .iter()
        .skip(1)
        .filter(|a| !a.starts_with("--"))
        .map(|a| std::path::Path::new(cwd).join(a))
        .find(|p| p.is_file())
    else {
        return false;
    };
    apply_file(app, path);
    true
}

fn quit(app: &AppHandle) {
    // Stop playing but remember the wallpaper: quitting is not the same as choosing to stop it.
    wallpaper_engine::shutdown_live(app);
    app.exit(0);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Logging first, so that everything after it — including the data migration, which moves
    // the whole profile around — is on the record. A run started at logon is a run nobody is
    // watching, and twice now the only evidence of what it did has been a window-tree dump.
    services::logging::init();
    log::info!(
        "Lumen {} starting (args: {}, data: {})",
        env!("CARGO_PKG_VERSION"),
        std::env::args().skip(1).collect::<Vec<_>>().join(" "),
        utils::app_data_dir().display()
    );
    utils::migrate_legacy_data();
    let db =
        Arc::new(Database::new(&utils::app_data_dir().join("lumen.db")).expect("Failed to open the Lumen database"));
    let scheduler = Arc::new(SlideshowScheduler::new(db.clone()));
    // Answer the diagnostic before anything touches the database or the desktop.
    if services::netcheck::requested(&std::env::args().collect::<Vec<_>>()) {
        std::process::exit(services::netcheck::run());
    }
    // Read-only, and deliberately not routed through the running instance: the point is to see
    // what is on disk and on the desktop without asking the app that is being doubted.
    if services::state_report::requested(&std::env::args().collect::<Vec<_>>()) {
        std::process::exit(services::state_report::run());
    }
    let start_minimized = std::env::args().any(|a| a == "--minimized");
    let selftest = services::selftest::requested(&std::env::args().collect::<Vec<_>>());

    let mut builder = tauri::Builder::default();
    // A second launch normally hands its arguments to the running Lumen and exits — which would
    // make `--selftest` report nothing at all on a machine where Lumen is already running.
    if !selftest {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            if !apply_from_args(app, &args, &cwd) {
                show_main(app);
            }
        }));
    }
    builder
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .manage(db.clone())
        .manage(scheduler.clone())
        .manage(LiveState::default())
        .invoke_handler(tauri::generate_handler![
            commands::wallpaper::set_wallpaper,
            commands::wallpaper::download_wallpaper,
            commands::wallpaper::stop_live_wallpaper,
            commands::wallpaper::set_live_paused,
            commands::wallpaper::get_live_status,
            commands::wallpaper::get_current_wallpaper,
            commands::sources::search,
            commands::platform::get_capabilities,
            commands::platform::get_monitors,
            commands::platform::get_monitor_wallpapers,
            commands::updates::get_update_status,
            commands::updates::install_update,
            commands::wallpaper::clear_monitor_wallpaper,
            commands::media::set_media_support,
            commands::favorites::add_favorite,
            commands::favorites::remove_favorite,
            commands::favorites::get_favorites,
            commands::favorites::create_collection,
            commands::favorites::delete_collection,
            commands::favorites::get_collections,
            commands::favorites::add_to_collection,
            commands::favorites::remove_from_collection,
            commands::history::get_history,
            commands::history::remove_history_entry,
            commands::history::clear_history,
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::scheduler::start_slideshow,
            commands::scheduler::stop_slideshow,
            commands::scheduler::get_slideshow_status,
            commands::filesystem::add_watched_folder,
            commands::filesystem::remove_watched_folder,
            commands::filesystem::get_watched_folders,
            commands::filesystem::get_local_images,
            commands::filesystem::get_thumbnail,
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // With close-to-tray the window simply closes (freeing the UI) and the tray keeps
                // Lumen running — see RunEvent::ExitRequested below.
                if window.label() == "main" && !window.state::<Arc<Database>>().settings().minimize_to_tray {
                    api.prevent_close();
                    quit(window.app_handle());
                }
            }
        })
        .setup(move |app| {
            use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
            use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

            // Before anything touches this machine's desktop: place one surface, report where it
            // landed, exit. It runs off the main thread so the event loop can answer it.
            if selftest {
                let handle = app.handle().clone();
                std::thread::spawn(move || std::process::exit(services::selftest::run(&handle)));
                return Ok(());
            }

            // One-time move to the persistent defaults (start with Windows, keep playing on battery)
            // for settings saved before they existed. Later changes in Settings are respected.
            if db.get_setting("persistence_defaults").ok().flatten().is_none() {
                let mut s = db.settings();
                s.start_on_boot = true;
                s.pause_on_battery = false;
                let _ = db.save_settings(&s);
                let _ = db.set_setting("persistence_defaults", "1");
            }
            let settings = db.settings();
            // Keep the startup entry pointing at this exe (it moves when Lumen is reinstalled).
            // Debug builds skip this so a dev build never registers itself.
            #[cfg(not(debug_assertions))]
            match services::autostart::set(app.handle(), settings.start_on_boot) {
                Ok(()) => log::info!("start with the session: {}", settings.start_on_boot),
                Err(e) => log::warn!("could not set start-at-login: {}", e),
            }

            // Local files the UI may display: thumbnails, downloads and watched folders.
            let scope = app.asset_protocol_scope();
            let _ = scope.allow_directory(utils::thumbnails_dir(), false);
            let _ = std::fs::create_dir_all(&settings.download_dir);
            let _ = scope.allow_directory(&settings.download_dir, true);
            for folder in db.get_watched_folders().unwrap_or_default() {
                let _ = scope.allow_directory(&folder.path, folder.recursive);
            }

            let show = MenuItem::with_id(app, "show", "Open Lumen", true, None::<&str>)?;
            let pause_live = MenuItem::with_id(app, "pause_live", "Pause / resume live wallpaper", true, None::<&str>)?;
            let stop_live = MenuItem::with_id(app, "stop_live", "Stop live wallpaper", true, None::<&str>)?;
            let separator = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit (stops live wallpaper)", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &pause_live, &stop_live, &separator, &quit_item])?;

            TrayIconBuilder::with_id("main")
                .icon(app.default_window_icon().cloned().ok_or("missing app icon")?)
                .tooltip("Lumen")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main(app),
                    "pause_live" => wallpaper_engine::toggle_manual_pause(app),
                    "stop_live" => wallpaper_engine::stop_live(app, true),
                    "quit" => quit(app),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;

            let args: Vec<String> = std::env::args().collect();
            let cwd = std::env::current_dir()
                .map(|d| d.to_string_lossy().to_string())
                .unwrap_or_default();
            let opened_file = apply_from_args(app.handle(), &args, &cwd);
            if !start_minimized && !opened_file {
                create_main(app.handle())?;
            } else {
                // Started into the tray: no Dock icon and no menu bar until a window is opened.
                #[cfg(target_os = "macos")]
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            }

            // Bring back whatever was running last session — unless Lumen was started to open a
            // file, which the old wallpaper would otherwise replace a moment later.
            if !opened_file {
                let handle = app.handle().clone();
                let scheduler = scheduler.clone();
                tauri::async_runtime::spawn(async move {
                    wallpaper_engine::restore_live(&handle);
                    scheduler.restore(handle.clone()).await;
                });
            }
            wallpaper_engine::spawn_pause_monitor(app.handle().clone());

            // Keep up with the latest release. Quiet unless there is genuinely something newer.
            services::updater::spawn_startup_check(app.handle());

            log::info!("Lumen started");
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Lumen")
        .run(|app, event| match event {
            // Closing the last window keeps Lumen in the tray; only Quit (which sets an exit code) exits.
            tauri::RunEvent::ExitRequested { api, code, .. } => {
                if code.is_none() {
                    api.prevent_exit();
                }
            }
            // On macOS, Cmd+Q and "Quit" in the Dock menu terminate the app directly, so make sure
            // the wallpaper window goes with it rather than lingering on the desktop.
            tauri::RunEvent::Exit => wallpaper_engine::shutdown_live(app),
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen { .. } => show_main(app),
            // Finder's "Open With" arrives as an Apple Event, not on the command line.
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Opened { urls } => {
                for url in urls {
                    if let Ok(path) = url.to_file_path() {
                        apply_file(app, path);
                    }
                }
            }
            _ => {}
        });
}
