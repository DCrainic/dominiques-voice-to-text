#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use whisprfree_lib::audio;
use whisprfree_lib::downloader;
use whisprfree_lib::recorder::{Recorder, RecordingState};
use whisprfree_lib::settings::Settings;
use whisprfree_lib::transcribe_local;

struct AppState {
    recorder: Recorder,
    settings: Mutex<Settings>,
    app_dir: PathBuf,
}

fn get_app_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("com.whisprfree.app")
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn save_settings(state: State<AppState>, settings: Settings) -> Result<(), String> {
    settings.save(&state.app_dir)?;
    *state.settings.lock().unwrap() = settings;
    Ok(())
}

#[tauri::command]
fn list_microphones() -> Vec<audio::MicDevice> {
    audio::list_microphones()
}

#[tauri::command]
fn get_recording_state(state: State<AppState>) -> RecordingState {
    state.recorder.get_state()
}

#[tauri::command]
fn check_model_downloaded(state: State<AppState>, model_size: String) -> bool {
    let model_file = transcribe_local::model_filename(&model_size);
    state.app_dir.join(&model_file).exists()
}

#[tauri::command]
async fn download_model(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    model_size: String,
) -> Result<(), String> {
    let url = transcribe_local::model_download_url(&model_size);
    let model_file = transcribe_local::model_filename(&model_size);
    let dest = state.app_dir.join(&model_file);
    downloader::download_model(app, &url, &dest).await
}

#[tauri::command]
async fn toggle_recording(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    do_toggle_recording(&app, &state).await
}

/// Shared logic for toggle recording, used by both the Tauri command and hotkey handler.
async fn do_toggle_recording(
    app: &tauri::AppHandle,
    state: &AppState,
) -> Result<String, String> {
    let current_state = state.recorder.get_state();
    match current_state {
        RecordingState::Ready => {
            let mic = state.settings.lock().unwrap().microphone.clone();
            state.recorder.start_recording(app, &mic)?;
            Ok("recording".to_string())
        }
        RecordingState::Recording => {
            let settings = state.settings.lock().unwrap().clone();
            let result = state
                .recorder
                .stop_and_transcribe(app, &settings, &state.app_dir)
                .await?;
            Ok(result)
        }
        RecordingState::Transcribing => {
            Err("Currently transcribing, please wait".to_string())
        }
    }
}

fn main() {
    let app_dir = get_app_dir();
    let settings = Settings::load(&app_dir);
    let initial_hotkey = settings.hotkey.clone();

    tauri::Builder::default()
        // Must be the FIRST plugin: ensures only one process ever runs, so the
        // global hotkey is never lost to a competing zombie instance. A second
        // launch (e.g. clicking the desktop icon again) just focuses this window.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_shell::init())
        // Closing the main window quits the whole app (overlay included).
        // Minimizing does NOT fire CloseRequested, so the app keeps running in
        // the background and the global hotkey stays active.
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { .. } = event {
                    window.app_handle().exit(0);
                }
            }
        })
        .manage(AppState {
            recorder: Recorder::new(),
            settings: Mutex::new(settings),
            app_dir,
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            list_microphones,
            get_recording_state,
            check_model_downloaded,
            download_model,
            toggle_recording,
        ])
        .setup(move |app| {
            // Create the overlay window (small mic icon, top-right, always on top)
            let monitor = app.primary_monitor().ok().flatten();
            let (x, y) = if let Some(m) = monitor {
                let size = m.size();
                let scale = m.scale_factor();
                let logical_w = size.width as f64 / scale;
                // Position 20px from the right edge, 20px from the top
                ((logical_w - 70.0) as i32, 20_i32)
            } else {
                // Fallback for 1920x1080
                (1830, 20)
            };

            let overlay = WebviewWindowBuilder::new(
                app,
                "overlay",
                WebviewUrl::App("src/overlay.html".into()),
            )
            .title("")
            .inner_size(50.0, 50.0)
            .position(x as f64, y as f64)
            .resizable(false)
            .decorations(false)
            .transparent(true)
            .always_on_top(true)
            .skip_taskbar(true)
            .focused(false)
            .shadow(false)
            .visible(false)
            .build();

            // Set main window icon explicitly if needed, though tauri.conf.json usually handles this.
            if let Some(main_window) = app.get_webview_window("main") {
                let _ = main_window.set_icon(app.default_window_icon().cloned().unwrap());
            }

            match overlay {
                Ok(win) => {
                    println!("[WhisprFree] Overlay window created");
                    let _ = win.set_ignore_cursor_events(true);
                }
                Err(e) => eprintln!("[WhisprFree] Failed to create overlay: {}", e),
            }

            let handle = app.handle().clone();

            println!("[WhisprFree] Registering global shortcut: {}", initial_hotkey);

            match app.global_shortcut().on_shortcut(
                initial_hotkey.as_str(),
                move |_app, _shortcut, event| {
                    println!("[WhisprFree] Hotkey event: state={:?}", event.state);
                    let handle = handle.clone();
                    let mode = handle.state::<AppState>().settings.lock().unwrap().recording_mode.clone();
                    
                    match event.state {
                        ShortcutState::Pressed => {
                            // Move overlay to cursor position
                            #[cfg(any(target_os = "windows", target_os = "macos"))]
                            {
                                use enigo::{Enigo, Mouse, Settings};
                                if let Ok(enigo) = Enigo::new(&Settings::default()) {
                                    if let Ok((x, y)) = enigo.location() {
                                        if let Some(overlay) = handle.get_webview_window("overlay") {
                                            let _ = overlay.set_position(tauri::Position::Physical(tauri::PhysicalPosition {
                                                x: (x as f64).round() as i32 - 25,
                                                y: (y as f64).round() as i32 - 25,
                                            }));
                                        }
                                    }
                                }
                            }

                            let h = handle.clone();
                            tauri::async_runtime::spawn(async move {
                                let state = h.state::<AppState>();
                                match mode.as_str() {
                                    "toggle" => {
                                        println!("[WhisprFree] Toggle mode: calling do_toggle_recording");
                                        match do_toggle_recording(&h, &state).await {
                                            Ok(result) => println!("[WhisprFree] Toggle result: {}", result),
                                            Err(e) => eprintln!("[WhisprFree] Toggle error: {}", e),
                                        }
                                    }
                                    "push-to-talk" => {
                                        let current = state.recorder.get_state();
                                        println!("[WhisprFree] PTT mode, current state: {:?}", current);
                                        if current == RecordingState::Ready {
                                            let mic = state
                                                .settings
                                                .lock()
                                                .unwrap()
                                                .microphone
                                                .clone();
                                            match state.recorder.start_recording(&h, &mic) {
                                                Ok(_) => println!("[WhisprFree] Recording started"),
                                                Err(e) => eprintln!("[WhisprFree] Start recording error: {}", e),
                                            }
                                        }
                                    }
                                    _ => {}
                                }
                            });
                        }
                        ShortcutState::Released => {
                            if mode == "push-to-talk" {
                                let h = handle.clone();
                                tauri::async_runtime::spawn(async move {
                                    let state = h.state::<AppState>();
                                    let current = state.recorder.get_state();
                                    if current == RecordingState::Recording {
                                        let settings =
                                            state.settings.lock().unwrap().clone();
                                        match state.recorder.stop_and_transcribe(
                                            &h,
                                            &settings,
                                            &state.app_dir,
                                        ).await {
                                            Ok(result) => println!("[WhisprFree] Transcription: {}", result),
                                            Err(e) => eprintln!("[WhisprFree] Transcription error: {}", e),
                                        }
                                    }
                                });
                            }
                        }
                    }
                },
            ) {
                Ok(_) => println!("[WhisprFree] Global shortcut registered successfully"),
                Err(e) => eprintln!("[WhisprFree] ERROR: Failed to register global shortcut: {}", e),
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
