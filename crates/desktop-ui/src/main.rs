use automatron_ui::app_state::{self, AppState};
use automatron_ui::client::ClientHandle;
use automatron_ui::endpoint::{self, EndpointOptions, SpawnSpec};
use automatron_ui::status::StatusModel;
use automatron_ui::tray;
use automatron_ui::web;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use tauri::WindowEvent;

const PACKAGED_PERMISSIONS: &[u8] = include_bytes!("../../../config/permissions.json");
const GLOBAL_SHORTCUT: &str = "Alt+Space";

struct Options {
    socket: Option<PathBuf>,
    spawn: bool,
    toggle: bool,
}

fn parse_options(args: &[String]) -> Options {
    let mut options = Options {
        socket: None,
        spawn: true,
        toggle: false,
    };
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "--toggle" => options.toggle = true,
            "--no-spawn" => options.spawn = false,
            "--socket" => {
                index += 1;
                if let Some(value) = args.get(index) {
                    options.socket = Some(PathBuf::from(value));
                }
            }
            _ => {}
        }
        index += 1;
    }
    options
}

fn endpoint_options(socket: Option<PathBuf>) -> EndpointOptions {
    EndpointOptions {
        explicit: socket,
        env: std::env::var_os("AUTOMATRON_HARNESS_SOCKET").map(PathBuf::from),
        runtime_dir: std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from),
    }
}

fn data_dir() -> PathBuf {
    endpoint::data_dir(
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from),
        std::env::var_os("HOME").map(PathBuf::from),
    )
}

fn spawn_spec(socket: &std::path::Path) -> Option<SpawnSpec> {
    let exe = std::env::current_exe().ok()?;
    let dir = data_dir();
    if let Err(error) = endpoint::seed(&dir, PACKAGED_PERMISSIONS) {
        eprintln!("[automatron-ui] could not seed {dir:?}: {error}");
    }
    Some(endpoint::spawn_spec(&exe, socket, &dir))
}

fn connect(socket: Option<PathBuf>, spawn: bool) -> (PathBuf, Option<SpawnSpec>) {
    let options = endpoint_options(socket);
    let live = endpoint::resolve(&options, |path| UnixStream::connect(path).is_ok());
    let socket = live
        .clone()
        .or_else(|| endpoint::candidates(&options).into_iter().next())
        .unwrap_or_else(|| PathBuf::from("/tmp/automatron-harness.sock"));
    let spawn = if live.is_none() && spawn {
        spawn_spec(&socket)
    } else {
        None
    };
    (socket, spawn)
}

fn is_x11() -> bool {
    std::env::var_os("DISPLAY").is_some() && std::env::var_os("WAYLAND_DISPLAY").is_none()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let options = parse_options(&args);
    let toggle_on_start = options.toggle;
    let (socket, spawn) = connect(options.socket, options.spawn);
    let client = ClientHandle::start(socket, spawn);

    let mut builder =
        tauri::Builder::default().plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if argv.iter().any(|arg| arg == "--toggle") {
                app_state::toggle_window(app);
            } else {
                app_state::show_window(app);
            }
        }));

    if is_x11() {
        if let Ok(shortcut) =
            tauri_plugin_global_shortcut::Builder::new().with_shortcut(GLOBAL_SHORTCUT)
        {
            builder = builder.plugin(
                shortcut
                    .with_handler(|app, _shortcut, event| {
                        if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                            app_state::toggle_window(app);
                        }
                    })
                    .build(),
            );
        } else {
            eprintln!("[automatron-ui] could not parse {GLOBAL_SHORTCUT}");
        }
    }

    let exit = builder
        .manage(AppState::new(client))
        .invoke_handler(tauri::generate_handler![
            app_state::submit_prompt,
            app_state::llm_settings,
            app_state::save_llm_settings,
            app_state::clear_llm_settings,
            app_state::chat_prompt,
            app_state::answer_consent,
            app_state::stop_agent,
            app_state::resume_agent,
            app_state::hide_palette,
            app_state::open_external_url,
            app_state::ready,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            tray::setup(&handle);
            app_state::publish_view(&handle, &StatusModel::default().view());
            app_state::start_bridge(handle.clone());
            if toggle_on_start {
                app_state::show_window(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .build(web::context());

    match exit {
        Ok(app) => app.run(|_app, _event| {}),
        Err(error) => {
            eprintln!("[automatron-ui] failed to start: {error}");
            std::process::exit(1);
        }
    }
}
