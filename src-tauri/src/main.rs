// Prevents an extra console window on Windows in release. DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::net::{SocketAddr, TcpStream};
use std::sync::Mutex;
use std::time::Duration;

use tauri::path::BaseDirectory;
use tauri::{Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_shell::process::{CommandChild, CommandEvent};
use tauri_plugin_shell::ShellExt;

/// The port the bundled Node server listens on. Kept in sync with the value
/// passed to the sidecar via the PORT env var below.
const PORT: u16 = 3001;

/// Holds the running Node sidecar so we can terminate it when the app exits.
struct SidecarChild(Mutex<Option<CommandChild>>);

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(SidecarChild(Mutex::new(None)))
        .setup(|app| {
            let handle = app.handle().clone();

            // Config must live in a writable location: the bundled server.js sits
            // in a read-only resource dir, so redirect config.json to app config dir.
            let cfg_dir = app
                .path()
                .app_config_dir()
                .expect("failed to resolve app config dir");
            std::fs::create_dir_all(&cfg_dir).ok();
            let cfg_path = cfg_dir.join("config.json");

            // Resolve the bundled server.js (placed at the resource root by tauri.conf.json).
            let server_js = app
                .path()
                .resolve("server.js", BaseDirectory::Resource)
                .expect("failed to resolve server.js resource");

            // Spawn the Node sidecar. We pass --openssl-legacy-provider explicitly so
            // server.js does not self-restart (which would orphan a detached process).
            let sidecar = app
                .shell()
                .sidecar("node")
                .expect("failed to create node sidecar command")
                .args([
                    "--openssl-legacy-provider",
                    server_js.to_string_lossy().as_ref(),
                ])
                .env("DEEZER_CONFIG_PATH", cfg_path.to_string_lossy().to_string())
                .env("PORT", PORT.to_string())
                .env("DEBUG", "0");

            let (mut rx, child) = sidecar.spawn().expect("failed to spawn node sidecar");
            app.state::<SidecarChild>().0.lock().unwrap().replace(child);

            // Forward sidecar stdout/stderr to the parent console (debug builds).
            tauri::async_runtime::spawn(async move {
                while let Some(event) = rx.recv().await {
                    match event {
                        CommandEvent::Stdout(bytes) | CommandEvent::Stderr(bytes) => {
                            print!("[server] {}", String::from_utf8_lossy(&bytes));
                        }
                        CommandEvent::Terminated(payload) => {
                            eprintln!("[server] sidecar terminated: {:?}", payload);
                        }
                        _ => {}
                    }
                }
            });

            // Wait for the server to start listening, then open the real window
            // pointed at it. This guarantees we never load before the server is up.
            std::thread::spawn(move || {
                let addr: SocketAddr = ([127, 0, 0, 1], PORT).into();
                for _ in 0..300 {
                    if TcpStream::connect_timeout(&addr, Duration::from_millis(400)).is_ok() {
                        let h = handle.clone();
                        let _ = handle.run_on_main_thread(move || {
                            open_main_window(&h);
                        });
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
                eprintln!("[tauri] server did not become reachable on port {PORT}");
            });

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            // Make sure the Node sidecar is killed when the app shuts down.
            if let RunEvent::ExitRequested { .. } = event {
                if let Some(child) = app_handle.state::<SidecarChild>().0.lock().unwrap().take() {
                    let _ = child.kill();
                }
            }
        });
}

/// Create the main application window pointed at the local Node server and
/// close the startup splash window if present.
fn open_main_window(app: &tauri::AppHandle) {
    if app.get_webview_window("main").is_some() {
        return;
    }
    let url = format!("http://localhost:{PORT}");
    match WebviewWindowBuilder::new(
        app,
        "main",
        WebviewUrl::External(url.parse().expect("valid url")),
    )
    .title("Deezer Album Shuffle")
    .inner_size(1100.0, 780.0)
    .min_inner_size(900.0, 600.0)
    .center()
    .build()
    {
        Ok(_) => {
            if let Some(splash) = app.get_webview_window("splash") {
                let _ = splash.close();
            }
        }
        Err(e) => eprintln!("[tauri] failed to open main window: {e}"),
    }
}
