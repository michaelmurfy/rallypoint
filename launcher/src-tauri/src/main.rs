// No console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use generals_core::{ra2, ra2flags, ra2launch, ra2lobby, ra2maps, generals, bundle, agent::{Agent, Status}, assets::{self, AssetJob}, config::Config, diagnose, engine, graphics, syncdiff, icons, launch, maps, mods, pictures, steam, maporg, mapshare, mapview, music, reset, selfupdate, update, zh_lobby};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;
use tauri::{Emitter, Manager};

const MODS_JSON: &str = include_str!("../../../mods/mods.json");
const MAP_PACKS_JSON: &str = include_str!("../../../mods/mappacks.json");
const RA2_MAP_PACKS_JSON: &str = include_str!("../../../mods/ra2-mappacks.json");

#[derive(Default)]
struct Relay(Mutex<Option<Agent>>);
#[derive(Default)]
struct Downloads(Mutex<Option<(AssetJob, assets::Title)>>);
/// A mod the user is currently downloading in their browser: we watch their Downloads folder for it.
struct Watch {
    id: String,
    since: SystemTime,
}
/// The server (lower case `host:port`) the running agent was started for.
#[derive(Default)]
struct RelayServer(Mutex<String>);
#[derive(Default)]
struct ModWatch(Mutex<Option<Watch>>);
#[derive(Default)]
struct MapJobs(Mutex<Option<maps::MapJob>>);
/// The newest release found by the last update check.
#[derive(Default)]
struct Updates(Mutex<Option<update::UpdateInfo>>, Mutex<&'static str>);

/// The map editor while it runs: a second one would only be another copy of the same slow start.
#[derive(Default)]
struct Editor(Mutex<Option<std::process::Child>>);

fn base(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().data_dir().map_err(|e| e.to_string())?.join("GeneralsZH"))
}

/// What the engine printed on its last run.
fn engine_log(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(base(app)?.join("engine.log"))
}

fn mods_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(base(app)?.join("Mods"))
}

fn config_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(base(app)?.join("config.json"))
}

fn catalog() -> Result<Vec<mods::Mod>, String> {
    mods::load_manifest(MODS_JSON).map_err(|e| e.to_string())
}

/// Open a catalog page in the user's browser. Only https URLs, and only ones from our own catalog.
fn open_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("only https links can be opened".into());
    }
    #[cfg(target_os = "macos")]
    let mut c = std::process::Command::new("open");
    #[cfg(windows)]
    let mut c = { let mut c = std::process::Command::new("rundll32"); c.arg("url.dll,FileProtocolHandler"); c };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut c = std::process::Command::new("xdg-open");
    c.arg(url).spawn().map(|_| ()).map_err(|e| e.to_string())
}

fn open_folder(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path).map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    let mut c = std::process::Command::new("open");
    #[cfg(windows)]
    let mut c = std::process::Command::new("explorer");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut c = std::process::Command::new("xdg-open");
    c.arg(path).spawn().map(|_| ()).map_err(|e| e.to_string())
}

// ---- game files ----------------------------------------------------------------------------------

#[tauri::command]
fn detect_games() -> Vec<steam::GameInstall> {
    steam::detect()
}

#[derive(serde::Serialize)]
struct GameCheck {
    ok: bool,
    message: String,
}

/// Is `path` a Zero Hour data folder?
#[tauri::command]
fn check_game_dir(path: String) -> GameCheck {
    let p = Path::new(path.trim());
    if path.trim().is_empty() {
        GameCheck { ok: false, message: "Choose the folder that contains INIZH.big".into() }
    } else if p.join("INIZH.big").is_file() {
        GameCheck { ok: true, message: "Zero Hour found".into() }
    } else if p.join("INI.big").is_file() {
        GameCheck { ok: false, message: "That's the original Generals. Rallypoint needs Zero Hour's folder (it has INIZH.big)".into() }
    } else {
        GameCheck { ok: false, message: "No Zero Hour files in that folder (INIZH.big is missing)".into() }
    }
}

/// Checks behind "You have encountered a serious error": game files, base game, last crash report.
/// The engine to run: the override, then the one chosen in Settings (64-bit unless the player picked 32-bit).
fn find_engine(app: &tauri::AppHandle, data: &Path) -> Option<PathBuf> {
    let x86 = config_path(app).map(|p| Config::load(&p).engine_arch == "x86").unwrap_or(false);
    engine::find(std::env::var("RALLYPOINT_ENGINE").ok().as_deref(), app.path().resource_dir().ok().as_deref(), data, x86)
}

#[tauri::command]
fn diagnose(app: tauri::AppHandle, game_dir: String) -> Result<diagnose::Report, String> {
    let base = base(&app)?;
    let data = app.path().data_dir().map_err(|e| e.to_string())?;
    let engine = find_engine(&app, &data);
    let base_game = steam::base_game_for(&steam::detect(), &assets::generals_dir(&base));
    let docs = app.path().document_dir().map_err(|e| e.to_string())?;
    Ok(diagnose::run(Path::new(game_dir.trim()), base_game.as_deref(), engine.as_deref(), &docs, Some(&engine_log(&app)?)))
}

#[tauri::command]
fn open_game_data_folder(app: tauri::AppHandle) -> Result<(), String> {
    let d = app.path().document_dir().map_err(|e| e.to_string())?.join(maps::USER_DATA_LEAF);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    open_folder(&d)
}

#[tauri::command]
fn assets_start(app: tauri::AppHandle, jobs: tauri::State<Downloads>, user: String, password: String, title: Option<String>) -> Result<(), String> {
    let title = if title.as_deref() == Some("ra2") { assets::Title::Ra2 } else { assets::Title::Generals };
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    c.steam_user = user.trim().to_string();
    let _ = c.save(&path);
    let job = AssetJob::start_title(&base(&app)?, title, user.trim(), password).map_err(|e| e.to_string())?;
    *jobs.0.lock().unwrap() = Some((job, title));
    Ok(())
}

#[tauri::command]
fn assets_status(app: tauri::AppHandle, jobs: tauri::State<Downloads>) -> assets::AssetState {
    let (state, title) = jobs.0.lock().unwrap().as_ref().map(|(j, t)| (j.state(), *t)).unwrap_or_default();
    if state.phase == assets::Phase::Done {
        // Point the launcher at the freshly downloaded files.
        if let (Ok(path), Ok(root)) = (config_path(&app), base(&app)) {
            let mut c = Config::load(&path);
            let (slot, dir) = match title {
                assets::Title::Generals => (&mut c.game_dir, assets::zero_hour_dir(&root)),
                // the files may sit one folder down: keep the folder that really holds them
                assets::Title::Ra2 => (&mut c.ra2.game_dir, ra2::find_under(&assets::ra2_dir(&root)).map(|i| i.dir).unwrap_or_else(|| assets::ra2_dir(&root))),
            };
            let dir = dir.to_string_lossy().to_string();
            if *slot != dir {
                *slot = dir;
                let _ = c.save(&path);
            }
        }
    }
    state
}

/// Answer the download's prompt: the password or the Steam Guard code.
#[tauri::command]
fn assets_submit(jobs: tauri::State<Downloads>, text: String) {
    if let Some((j, _)) = jobs.0.lock().unwrap().as_ref() {
        j.submit(&text);
    }
}

/// While the download waits for approval in the Steam Mobile app: ask for a code instead.
#[tauri::command]
fn assets_use_code(jobs: tauri::State<Downloads>) {
    if let Some((j, _)) = jobs.0.lock().unwrap().as_ref() {
        j.use_code();
    }
}

/// Remove the Steam sign-in the downloader remembers (earlier versions kept it for good): how many were found.
#[tauri::command]
fn steam_forget_login(app: tauri::AppHandle) -> Result<usize, String> {
    Ok(assets::forget_saved_logins(&base(&app)?))
}

/// Put Rallypoint back to a first run: wipes its app data (see `reset`), then restarts so the setup wizard comes up.
/// Returns only when something could not be removed; the page shows what.
#[tauri::command]
async fn reset_rallypoint(app: tauri::AppHandle, delete_game_files: bool) -> Result<Vec<String>, String> {
    let (root, docs) = (base(&app)?, app.path().document_dir().ok().map(|d| d.join(maps::USER_DATA_LEAF)));
    let r = tauri::async_runtime::spawn_blocking(move || reset::reset(&root, docs.as_deref(), delete_game_files)).await.map_err(|e| e.to_string())?;
    if r.failed.is_empty() {
        app.restart();
    }
    Ok(r.failed)
}

#[tauri::command]
fn assets_cancel(jobs: tauri::State<Downloads>) {
    *jobs.0.lock().unwrap() = None; // dropping the job stops it
}

// ---- config ---------------------------------------------------------------------------------------

/// What the UI may see. The serial (a credential the user never handles) is deliberately not part of it.
#[derive(serde::Serialize)]
struct ConfigView {
    server: String,
    room: String,
    game_dir: String,
    steam_user: String,
    setup_done: bool,
    check_updates: bool,
    /// The player opted in to beta releases, and whether the running build is itself a beta.
    beta_updates: bool,
    version_is_beta: bool,
    sync_logs: bool,
    camera_height: u32,
    /// "pro" or "hd".
    control_bar: String,
    /// "x64" or "x86", and whether both Windows engines are bundled (otherwise the choice is not shown).
    engine_arch: String,
    span_monitors: bool,
    engines_bundled: bool,
    /// The map editor is bundled (Windows).
    editor_available: bool,
    /// This platform has an Enhanced renderer (macOS, or Windows with the 64-bit engine).
    renderer_available: bool,
    /// "classic" or "enhanced" (the Vulkan renderer, only in the 64-bit Windows engine).
    renderer: String,
    /// The Enhanced renderer's effect settings: every one, with the player's value or the default.
    effects: Vec<(String, String)>,
    /// "performance", "balanced", "cinematic", or "custom" when the settings match none of them.
    effect_preset: &'static str,
    /// The lobby name the player chose (empty: none), and the one used then (this computer's name).
    player_name: String,
    default_player_name: String,
    version: &'static str,
    os: &'static str,
    /// "generals" or "ra2": which game the launcher shows.
    game: String,
    ra2: ra2::Ra2Config,
    /// This build carries the Red Alert 2 engine.
    ra2_engine: bool,
}

#[tauri::command]
fn get_config(app: tauri::AppHandle) -> Result<ConfigView, String> {
    let c = Config::load(&config_path(&app)?);
    let camera_height = c.camera();
    let game = if c.is_ra2() { "ra2" } else { "generals" }.to_string();
    Ok(ConfigView {
        server: c.server,
        room: c.room,
        game_dir: c.game_dir,
        steam_user: c.steam_user,
        setup_done: c.setup_done,
        check_updates: !c.skip_update_check,
        beta_updates: c.beta_updates,
        version_is_beta: update::is_prerelease(update::current_version()),
        sync_logs: c.sync_logs,
        camera_height,
        control_bar: if c.control_bar == "pro" { "pro".into() } else { "hd".into() },
        engine_arch: if c.engine_arch == "x86" { "x86".into() } else { "x64".into() },
        span_monitors: c.span_monitors,
        engines_bundled: engine::both_bundled(app.path().resource_dir().ok().as_deref()),
        editor_available: engine::editor(app.path().resource_dir().ok().as_deref()).is_some(),
        renderer_available: graphics::renderer_available(std::env::consts::OS, engine::both_bundled(app.path().resource_dir().ok().as_deref())),
        renderer: if c.renderer == "enhanced" { "enhanced".into() } else { "classic".into() },
        effects: graphics::effects_view(&c.effects, cfg!(target_os = "macos")),
        effect_preset: graphics::current_preset(&c.effects, cfg!(target_os = "macos")),
        player_name: c.player_name,
        default_player_name: generals_core::config::machine_name(),
        version: update::current_version(),
        os: std::env::consts::OS,
        game,
        ra2: c.ra2,
        ra2_engine: ra2launch::engine(app.path().resource_dir().ok().as_deref()).is_some(),
    })
}

/// Set the name other players see in the game's lobby; an empty name goes back to this computer's name.
#[tauri::command]
fn set_player_name(app: tauri::AppHandle, name: String) -> Result<String, String> {
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    c.player_name = generals_core::config::clean_player_name(&name);
    c.save(&path).map_err(|e| e.to_string())?;
    Ok(c.lobby_name())
}

#[tauri::command]
fn save_config(app: tauri::AppHandle, server: String, room: String, steam_user: String) -> Result<(), String> {
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    c.server = server.trim().to_string();
    c.room = room.trim().to_string();
    c.steam_user = steam_user.trim().to_string();
    c.save(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn save_game_dir(app: tauri::AppHandle, path: String) -> Result<(), String> {
    let cfg = config_path(&app)?;
    let mut c = Config::load(&cfg);
    c.game_dir = path.trim().to_string();
    c.save(&cfg).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_check_updates(app: tauri::AppHandle, on: bool) -> Result<(), String> {
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    c.skip_update_check = !on;
    c.save(&path).map_err(|e| e.to_string())
}

/// Opt in to (or out of) beta releases. The next check uses it; a beta the last check found is forgotten now, so it
/// cannot be installed after opting out even if that check fails.
#[tauri::command]
fn set_beta_updates(app: tauri::AppHandle, updates: tauri::State<Updates>, on: bool) -> Result<(), String> {
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    c.beta_updates = on;
    c.save(&path).map_err(|e| e.to_string())?;
    let mut found = updates.0.lock().unwrap();
    if !on && found.as_ref().is_some_and(|u| u.beta) {
        *found = None;
    }
    Ok(())
}

/// "Skip this version": the start-up banner stays away for the release the last check found.
#[tauri::command]
fn update_skip(app: tauri::AppHandle, updates: tauri::State<Updates>) -> Result<(), String> {
    let mut found = updates.0.lock().unwrap();
    let info = found.as_mut().ok_or("no release to skip")?;
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    c.skipped_update = info.latest.clone();
    c.save(&path).map_err(|e| e.to_string())?;
    info.skipped = true;
    Ok(())
}

/// Where the engine writes its per-frame sync logs while recording is on.
fn sync_logs_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(base(app)?.join("sync-logs"))
}

#[tauri::command]
fn set_sync_logs(app: tauri::AppHandle, on: bool) -> Result<(), String> {
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    c.sync_logs = on;
    c.save(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_sync_logs_folder(app: tauri::AppHandle) -> Result<(), String> {
    let d = sync_logs_dir(&app)?;
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    open_folder(&d)
}

/// Show a file in its folder (Finder, Explorer, or the folder on Linux).
fn reveal_file(zip: &Path) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg("-R").arg(&zip).spawn();
    #[cfg(windows)]
    {
        // Explorer wants `/select,"path"` as one argument with the quotes inside it: a path with a space, passed the usual
        // way, is split up and Explorer falls back to the Documents folder.
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", zip.display().to_string().replace('/', "\\"))).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(d) = zip.parent() { let _ = open_folder(d); }
}

/// Everything the developer needs to look into a crash or a desync, in one zip in the Downloads folder.
#[tauri::command]
async fn make_debug_bundle(app: tauri::AppHandle, relay: tauri::State<'_, Relay>, include_replay: bool) -> Result<String, String> {
    let base = base(&app)?;
    let cfg = Config::load(&config_path(&app)?);
    let relay_text = match relay.0.lock().unwrap().as_ref() {
        Some(a) => format!("{:?}", a.status()),
        None => "not connected".to_string(),
    };
    let src = bundle::Sources {
        game_data: app.path().document_dir().map_err(|e| e.to_string())?.join(maps::USER_DATA_LEAF),
        game_dir: Some(PathBuf::from(&cfg.game_dir)).filter(|p| p.is_dir()),
        base,
        version: env!("CARGO_PKG_VERSION").to_string(),
        extra: vec![("relay".into(), relay_text)],
        include_replay,
        // their user name is in every path; it is removed from the text files
        home: std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from),
        engine_dir: find_engine(&app, &app.path().data_dir().map_err(|e| e.to_string())?).and_then(|e| e.parent().map(PathBuf::from)),
    };
    let out_dir = mods::downloads_dir().filter(|d| d.is_dir()).unwrap_or_else(|| src.base.clone());
    let zip = tauri::async_runtime::spawn_blocking(move || bundle::create(&src, &out_dir)).await.map_err(|e| e.to_string())??;
    reveal_file(&zip);
    Ok(zip.to_string_lossy().into_owned())
}

/// The Red Alert 2 version of the debug zip: the engine's log of this and the last game, the launch file (no tunnel token),
/// settings, desync reports and what the relay was doing.
#[tauri::command]
async fn make_ra2_debug_bundle(app: tauri::AppHandle, relay: tauri::State<'_, Relay>) -> Result<String, String> {
    let base = base(&app)?;
    let cfg = Config::load(&config_path(&app)?);
    let relay_text = match relay.0.lock().unwrap().as_ref() {
        Some(a) => format!("{:?}", a.status()),
        None => "not connected".to_string(),
    };
    let src = bundle::Ra2Sources {
        native_logs: ra2launch::native_log_dir(),
        game_dir: Some(PathBuf::from(&cfg.ra2.game_dir)).filter(|p| p.is_dir()),
        base,
        version: env!("CARGO_PKG_VERSION").to_string(),
        extra: vec![("relay".into(), relay_text)],
        home: std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from),
    };
    let out_dir = mods::downloads_dir().filter(|d| d.is_dir()).unwrap_or_else(|| src.base.clone());
    let zip = tauri::async_runtime::spawn_blocking(move || bundle::create_ra2(&src, &out_dir)).await.map_err(|e| e.to_string())??;
    reveal_file(&zip);
    Ok(zip.to_string_lossy().into_owned())
}

/// Compare this machine's sync logs with another player's (a folder, or a zip of one): where did the games first differ?
#[tauri::command]
async fn sync_compare(app: tauri::AppHandle, other: String) -> Result<syncdiff::Outcome, String> {
    let (mine, work) = (sync_logs_dir(&app)?, base(&app)?.join("tmp").join("sync-compare"));
    tauri::async_runtime::spawn_blocking(move || syncdiff::compare(&mine, Path::new(other.trim()), &work)).await.map_err(|e| e.to_string())?
}

/// Choose the 32-bit or 64-bit Windows engine; it applies the next time the game starts.
#[tauri::command]
fn set_engine_arch(app: tauri::AppHandle, arch: String) -> Result<(), String> {
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    c.engine_arch = if arch == "x86" { "x86".into() } else { String::new() };
    c.save(&path).map_err(|e| e.to_string())
}

/// Classic (Direct3D 8) or Enhanced (the native Vulkan renderer with the new effects); it applies the next time the game starts.
#[tauri::command]
fn set_span_monitors(app: tauri::AppHandle, on: bool) -> Result<(), String> {
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    c.span_monitors = on;
    c.save(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_renderer(app: tauri::AppHandle, renderer: String) -> Result<(), String> {
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    c.renderer = if renderer == "enhanced" { "enhanced".into() } else { String::new() };
    c.save(&path).map_err(|e| e.to_string())
}

/// One effect setting of the Enhanced renderer (key and value checked against `graphics::EFFECTS`).
#[tauri::command]
fn set_effect(app: tauri::AppHandle, key: String, value: String) -> Result<&'static str, String> {
    graphics::check_effect(&key, &value)?;
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    c.effects.insert(key, value);
    c.save(&path).map_err(|e| e.to_string())?;
    Ok(graphics::current_preset(&c.effects, cfg!(target_os = "macos")))
}

/// Replaces the effect settings with a preset (`graphics::PRESETS`) and returns the list the page shows.
#[tauri::command]
fn set_effect_preset(app: tauri::AppHandle, name: String) -> Result<Vec<(String, String)>, String> {
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    c.effects = graphics::preset(&name).ok_or_else(|| format!("unknown preset {name}"))?;
    c.save(&path).map_err(|e| e.to_string())?;
    Ok(graphics::effects_view(&c.effects, cfg!(target_os = "macos")))
}

#[tauri::command]
fn set_camera_height(app: tauri::AppHandle, height: u32) -> Result<(), String> {
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    c.camera_height = height.clamp(graphics::STANDARD_CAMERA, graphics::MAX_CAMERA);
    c.save(&path).map_err(|e| e.to_string())
}

/// Put the graphics fix's quality settings into the game's `Options.ini` (the original is kept once).
#[tauri::command]
fn graphics_apply_high(app: tauri::AppHandle) -> Result<(), String> {
    graphics::apply_high_quality(&app.path().document_dir().map_err(|e| e.to_string())?.join(maps::USER_DATA_LEAF))
}

#[tauri::command]
fn set_setup_done(app: tauri::AppHandle, done: bool) -> Result<(), String> {
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    c.setup_done = done;
    c.save(&path).map_err(|e| e.to_string())
}

/// Mark the Red Alert 2 first-run wizard done (or clear it to run again). Does not touch Generals' `setup_done`.
#[tauri::command]
fn set_ra2_setup_done(app: tauri::AppHandle, done: bool) -> Result<(), String> {
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    c.ra2.setup_done = done;
    c.save(&path).map_err(|e| e.to_string())
}

// ---- online ---------------------------------------------------------------------------------------

/// Joins `room` on the relay, creating it with `password` if nobody is in it. Signing up with the server is automatic.
#[tauri::command]
fn relay_connect(app: tauri::AppHandle, relay: tauri::State<Relay>, relay_server: tauri::State<RelayServer>, password: String) -> Result<(), String> {
    let c = Config::load(&config_path(&app)?);
    if c.server.is_empty() {
        return Err("Enter the server address first".into());
    }
    if c.room.is_empty() {
        return Err("Enter a room name first".into());
    }
    let pinned = c.server_keys.get(&c.server.to_lowercase()).and_then(|k| generals_proto::secure::from_hex(k));
    // No password typed: use the one saved for this server and room, if any.
    let password = if password.is_empty() { c.room_password(&c.server, &c.room).unwrap_or("").to_string() } else { password };
    if c.is_ra2() && c.relay_room().len() > generals_proto::MAX_ROOM {
        return Err(format!("Red Alert 2 room names are at most {} characters", generals_proto::MAX_ROOM - generals_core::config::RA2_ROOM_PREFIX.len()));
    }
    let agent = Agent::start(&c.server, c.serial_for(&c.server), &c.relay_room(), &password, pinned).map_err(|e| e.to_string())?;
    *relay_server.0.lock().unwrap() = c.server.to_lowercase(); // what the agent was started for, whatever the settings say later
    *relay.0.lock().unwrap() = Some(agent); // dropping the old agent leaves its room
    Ok(())
}

/// Remember (or, with an empty password, forget) the room password for a saved server. The page never reads it back.
#[tauri::command]
fn room_password_save(app: tauri::AppHandle, server: String, room: String, password: String) -> Result<(), String> {
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    c.set_room_password(&server, &room, &password);
    c.save(&path).map_err(|e| e.to_string())
}

/// Which of these (server, room) pairs have a remembered password.
#[tauri::command]
fn room_passwords_saved(app: tauri::AppHandle, pairs: Vec<(String, String)>) -> Result<Vec<bool>, String> {
    let c = Config::load(&config_path(&app)?);
    Ok(pairs.iter().map(|(s, r)| c.room_password(s, r).is_some()).collect())
}

/// Where the connection stands and what to check: shown while connecting, and after the server goes quiet.
#[tauri::command]
fn relay_connection(relay: tauri::State<Relay>) -> Option<generals_core::agent::Connection> {
    relay.0.lock().unwrap().as_ref().map(|a| a.connection())
}

/// Forget the saved identity of the configured server, so the next connection trusts whatever answers (use after
/// the server's owner says its key changed).
#[tauri::command]
fn relay_forget_key(app: tauri::AppHandle) -> Result<(), String> {
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    c.server_keys.remove(&c.server.to_lowercase());
    c.save(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn relay_disconnect(relay: tauri::State<Relay>) {
    *relay.0.lock().unwrap() = None;
}

/// The room master chooses the "Stronger AI" level (0 to 3) every player's game starts with. The relay ignores anyone else.
#[tauri::command]
fn relay_set_ai(relay: tauri::State<Relay>, level: u8) -> Result<(), String> {
    let guard = relay.0.lock().unwrap();
    let agent = guard.as_ref().ok_or("You are not connected to a server")?;
    agent.set_ai(level);
    Ok(())
}

/// The room master locks the "Stronger AI" level so only they may change it (or unlocks it again). The relay ignores anyone else.
#[tauri::command]
fn relay_set_ai_lock(relay: tauri::State<Relay>, locked: bool) -> Result<(), String> {
    let guard = relay.0.lock().unwrap();
    let agent = guard.as_ref().ok_or("You are not connected to a server")?;
    agent.set_ai_lock(locked);
    Ok(())
}

/// Latency, packet loss and the relay's own load figures; `None` unless connected.
#[tauri::command]
fn relay_diagnostics(relay: tauri::State<Relay>) -> Option<generals_core::agent::Diagnostics> {
    relay.0.lock().unwrap().as_ref().and_then(|a| a.diagnostics())
}

#[tauri::command]
fn relay_status(app: tauri::AppHandle, relay: tauri::State<Relay>, relay_server: tauri::State<RelayServer>) -> String {
    use generals_proto::Reason::*;
    let guard = relay.0.lock().unwrap();
    // First connect: the server signed us up behind the scenes; keep the result for next time.
    if let (Some(a), Ok(path)) = (guard.as_ref(), config_path(&app)) {
        let (serial, key) = (a.take_issued(), a.take_learned_key());
        if serial.is_some() || key.is_some() {
            let mut c = Config::load(&path);
            let server = relay_server.0.lock().unwrap().clone();
            if let Some(serial) = serial {
                c.set_serial(&server, serial);
            }
            // First visit to this server: remember who it is, so a different one answering later is caught.
            if let Some(key) = key {
                c.server_keys.insert(server, generals_proto::secure::to_hex(&key));
            }
            let _ = c.save(&path);
        }
    }
    match guard.as_ref().map(|a| a.status()) {
        None => "Offline".into(),
        Some(Status::Connecting) => "Connecting...".into(),
        Some(Status::Connected(v)) => format!("Connected as {}.{}.{}.{}", v[0], v[1], v[2], v[3]),
        Some(Status::Rejected(r)) => match r {
            x if x == WrongPassword as u8 => "Wrong room password",
            x if x == RoomFull as u8 => "That room is full",
            x if x == BadRoom as u8 => "Room names use letters, numbers, spaces, - _ . (max 32)",
            x if x == ServerKeyChanged as u8 => "This server's identity changed",
            x if x == RateLimited as u8 => "Too many attempts, try again in a few minutes",
            x if x == Full as u8 => "Server is full",
            x if x == RegistrationClosed as u8 => "This server is private",
            x if x == UnknownSerial as u8 || x == Revoked as u8 || x == InUse as u8 => "This computer can't join right now",
            _ => "Rejected by server",
        }
        .into(),
    }
}

// ---- mods -----------------------------------------------------------------------------------------

#[derive(serde::Serialize)]
struct ModEntry {
    #[serde(flatten)]
    info: mods::Mod,
    installed: Option<mods::Installed>,
}

#[derive(serde::Serialize)]
struct ModList {
    catalog: Vec<ModEntry>,
    /// Installed folders that aren't in the catalog (added from a file or folder).
    other: Vec<mods::Installed>,
}

#[tauri::command]
fn mods_list(app: tauri::AppHandle) -> Result<ModList, String> {
    let installed = mods::list_installed(&mods_dir(&app)?);
    let catalog = catalog()?;
    let other = installed.iter().filter(|i| !catalog.iter().any(|m| m.path == i.folder)).cloned().collect();
    let catalog = catalog.into_iter().map(|m| ModEntry { installed: installed.iter().find(|i| i.folder == m.path).cloned(), info: m }).collect();
    Ok(ModList { catalog, other })
}

/// Open the mod's official download page. We then watch the Downloads folder, but only to *suggest* the file:
/// nothing is installed until the user picks one (or confirms the suggestion).
#[tauri::command]
fn mods_get( watch: tauri::State<ModWatch>, id: String) -> Result<(), String> {
    let m = catalog()?.into_iter().find(|m| m.id == id).ok_or("unknown mod")?;
    open_url(&m.download_page)?;
    *watch.0.lock().unwrap() = Some(Watch { id, since: SystemTime::now() });
    Ok(())
}

#[derive(serde::Serialize, Default)]
struct WatchStatus {
    /// "idle", "waiting" or "found"
    state: &'static str,
    id: String,
    /// File name of the suggested download.
    message: String,
    path: String,
}

/// Polled by the UI while a download is expected. Only looks; never installs.
#[tauri::command]
fn mods_poll(watch: tauri::State<ModWatch>) -> Result<WatchStatus, String> {
    let (id, since) = match watch.0.lock().unwrap().as_ref() {
        Some(w) => (w.id.clone(), w.since),
        None => return Ok(WatchStatus { state: "idle", ..Default::default() }),
    };
    let m = catalog()?.into_iter().find(|m| m.id == id).ok_or("unknown mod")?;
    Ok(match mods::downloads_dir().and_then(|d| mods::find_download(&d, since, &m.detect)) {
        Some(f) => WatchStatus { state: "found", id, message: f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), path: f.to_string_lossy().into_owned() },
        None => WatchStatus { state: "waiting", id, ..Default::default() },
    })
}

#[tauri::command]
fn downloads_dir() -> Option<String> {
    mods::downloads_dir().filter(|d| d.is_dir()).map(|d| d.to_string_lossy().into_owned())
}

#[tauri::command]
fn mods_cancel_watch(watch: tauri::State<ModWatch>) {
    *watch.0.lock().unwrap() = None;
}

/// Install from a file or folder the user chose or dropped on the window. With `id`, it is installed as that catalog mod
/// (so it lands in the right folder and add-ons are checked against their base mod).
#[tauri::command]
async fn mods_install(app: tauri::AppHandle, watch: tauri::State<'_, ModWatch>, path: String, id: Option<String>) -> Result<mods::Installed, String> {
    let src = PathBuf::from(path.trim());
    let dir = mods_dir(&app)?;
    let folder = match id {
        Some(id) => {
            // An add-on goes in after its base: it is played on top of it, and has nothing to play on without.
            let cat = catalog()?;
            if let Some(base) = mods::missing_base(&cat, &id, &dir) {
                return Err(format!("Install {} first.", base.name));
            }
            cat.into_iter().find(|m| m.id == id).ok_or("unknown mod")?.path
        }
        None => mods::folder_for_archive(&src).ok_or("couldn't work out a name for that mod")?,
    };
    let installed = tauri::async_runtime::spawn_blocking(move || mods::install(&src, &dir, &folder)).await.map_err(|e| e.to_string())??;
    *watch.0.lock().unwrap() = None; // whatever we were waiting for has arrived
    Ok(installed)
}

#[tauri::command]
fn mods_remove(app: tauri::AppHandle, folder: String) -> Result<(), String> {
    mods::remove(&mods_dir(&app)?, &folder)
}

/// The picture for the Play page: the chosen game's own (a mod's loading or menu picture, or Zero Hour's), as a data URL,
/// read from the player's files. `game_folders` are the mod folders being played, base first. `None` when there is none.
#[tauri::command]
async fn game_art(app: tauri::AppHandle, game_dir: String, game_folders: Vec<String>) -> Result<Option<String>, String> {
    let mods = mods_dir(&app)?;
    let mut layers = vec![];
    for f in &game_folders {
        if !maporg::is_safe_name(f) {
            return Err("unexpected mod folder".into());
        }
        layers.push(mods.join(f));
    }
    tauri::async_runtime::spawn_blocking(move || {
        launch::game_art(std::path::Path::new(&game_dir), &layers).map(|b| format!("data:image/bmp;base64,{}", mapview::base64(&b)))
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn open_mods_folder(app: tauri::AppHandle) -> Result<(), String> {
    open_folder(&mods_dir(&app)?)
}

/// Open the mod's official download page, without watching for anything: the player points to the files.
#[tauri::command]
fn open_download_page(id: String) -> Result<(), String> {
    let m = catalog()?.into_iter().find(|m| m.id == id).ok_or("unknown mod")?;
    open_url(if m.download_page.is_empty() { &m.homepage } else { &m.download_page })
}

/// Rallypoint's own repository: the version in the sidebar and Settings > Rallypoint link to it.
#[tauri::command]
fn open_github() -> Result<(), String> {
    open_url(&format!("https://github.com/{}", update::REPO))
}

/// A mod's official page.
#[tauri::command]
fn open_homepage(id: String) -> Result<(), String> {
    open_url(&catalog()?.into_iter().find(|m| m.id == id).ok_or("unknown mod")?.homepage)
}

// ---- maps -----------------------------------------------------------------------------------------

/// Where the game looks for maps: `<Documents>/Command and Conquer Generals Zero Hour Data/Maps`.
fn maps_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().document_dir().map_err(|e| e.to_string())?.join(maps::USER_DATA_LEAF).join("Maps"))
}

/// Where switched-off maps wait: `<app data>/GeneralsZH/MapLibrary`.
fn map_library(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(base(app)?.join("MapLibrary"))
}

#[derive(serde::Serialize)]
struct MapsInfo {
    dir: String,
    count: usize,
    packs: Vec<maps::MapPack>,
}

#[tauri::command]
fn maps_info(app: tauri::AppHandle) -> Result<MapsInfo, String> {
    let dir = maps_dir(&app)?;
    let packs = maps::load_packs(MAP_PACKS_JSON).map_err(|e| e.to_string())?;
    Ok(MapsInfo { count: maps::count_maps(&dir), dir: dir.to_string_lossy().into_owned(), packs })
}

#[tauri::command]
fn maps_install_pack(app: tauri::AppHandle, jobs: tauri::State<MapJobs>, id: String) -> Result<(), String> {
    let pack = maps::load_packs(MAP_PACKS_JSON).map_err(|e| e.to_string())?.into_iter().find(|p| p.id == id).ok_or("unknown map pack")?;
    if pack.manual {
        return Err("This pack is downloaded from its own page: open the page, then choose the file you downloaded".into());
    }
    let job = maps::MapJob::start(pack, maps_dir(&app)?, map_library(&app)?, base(&app)?.join("tmp"));
    *jobs.0.lock().unwrap() = Some(job);
    Ok(())
}

#[tauri::command]
fn maps_status(jobs: tauri::State<MapJobs>) -> maps::MapState {
    jobs.0.lock().unwrap().as_ref().map(|j| j.state()).unwrap_or_default()
}

#[tauri::command]
fn maps_cancel(jobs: tauri::State<MapJobs>) {
    *jobs.0.lock().unwrap() = None;
}

/// Add maps from an archive or folder the user chose or dropped. `pack` is the catalog pack it belongs to, if any: a big
/// pack is added switched off, for the organiser. Anything else is added switched on under "Other maps".
#[tauri::command]
async fn maps_install_path(app: tauri::AppHandle, path: String, pack: Option<String>) -> Result<usize, String> {
    let (dir, lib, work) = (maps_dir(&app)?, map_library(&app)?, base(&app)?.join("tmp"));
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let known = match pack {
        Some(id) => Some(maps::load_packs(MAP_PACKS_JSON).map_err(|e| e.to_string())?.into_iter().find(|p| p.id == id).ok_or("unknown map pack")?),
        None => None,
    };
    let (name, enabled) = known.map(|p| (p.name, !p.start_disabled)).unwrap_or_else(|| (maporg::OTHER.to_string(), true));
    tauri::async_runtime::spawn_blocking(move || maps::install_from_path(&PathBuf::from(path.trim()), &dir, &lib, &work, &name, enabled)).await.map_err(|e| e.to_string())?
}

/// Every map, on or off, with its pack.
#[tauri::command]
async fn maps_organiser(app: tauri::AppHandle) -> Result<Vec<maporg::MapEntry>, String> {
    let (dir, lib) = (maps_dir(&app)?, map_library(&app)?);
    tauri::async_runtime::spawn_blocking(move || maporg::list(&dir, &lib)).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn maps_set_enabled(app: tauri::AppHandle, names: Vec<String>, enabled: bool) -> Result<usize, String> {
    let (dir, lib) = (maps_dir(&app)?, map_library(&app)?);
    tauri::async_runtime::spawn_blocking(move || maporg::set_enabled(&dir, &lib, &names, enabled)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn maps_delete(app: tauri::AppHandle, names: Vec<String>) -> Result<usize, String> {
    let (dir, lib) = (maps_dir(&app)?, map_library(&app)?);
    tauri::async_runtime::spawn_blocking(move || maporg::delete(&dir, &lib, &names)).await.map_err(|e| e.to_string())?
}

/// The generals the game offers with these mods laid over it (the game folder is the one on the Play page).
#[tauri::command]
async fn skirmish_generals(app: tauri::AppHandle, game_dir: PathBuf, mod_folders: Option<Vec<String>>) -> Result<Vec<generals::General>, String> {
    let cat = catalog()?;
    let ordered = mods::with_bases(&cat, &mod_folders.unwrap_or_default());
    let layers: Vec<PathBuf> = ordered.iter().map(|f| mods_dir(&app).map(|d| d.join(f))).collect::<Result<_, _>>()?;
    tauri::async_runtime::spawn_blocking(move || generals::generals(&game_dir, &layers)).await.map_err(|e| e.to_string())
}

/// A portrait or emblem, and the game's own words, for every general in `skirmish_generals`.
#[tauri::command]
async fn skirmish_sides(app: tauri::AppHandle, game_dir: PathBuf, mod_folders: Option<Vec<String>>) -> Result<Vec<pictures::Side>, String> {
    let cat = catalog()?;
    let ordered = mods::with_bases(&cat, &mod_folders.unwrap_or_default());
    let layers: Vec<PathBuf> = ordered.iter().map(|f| mods_dir(&app).map(|d| d.join(f))).collect::<Result<_, _>>()?;
    tauri::async_runtime::spawn_blocking(move || pictures::sides(&game_dir, &layers)).await.map_err(|e| e.to_string())
}

/// The same for Red Alert 2's countries.
#[tauri::command]
async fn ra2_sides(game_dir: PathBuf) -> Result<Vec<pictures::Side>, String> {
    tauri::async_runtime::spawn_blocking(move || pictures::ra2_sides(&game_dir)).await.map_err(|e| e.to_string())
}

/// The picture behind the Online page, from the player's files.
#[tauri::command]
async fn online_art(game: String, game_dir: PathBuf) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let art = if game == "ra2" { pictures::ra2_online(&game_dir) } else { pictures::online(&game_dir) };
        art.map(|b| format!("data:image/bmp;base64,{}", mapview::base64(&b)))
    })
    .await
    .map_err(|e| e.to_string())
}

/// The player colours of the game with these mods, in the game's order (a colour's place is its number).
#[tauri::command]
async fn multiplayer_colors(app: tauri::AppHandle, game_dir: PathBuf, mod_folders: Option<Vec<String>>) -> Result<Vec<generals::PlayerColor>, String> {
    let cat = catalog()?;
    let ordered = mods::with_bases(&cat, &mod_folders.unwrap_or_default());
    let layers: Vec<PathBuf> = ordered.iter().map(|f| mods_dir(&app).map(|d| d.join(f))).collect::<Result<_, _>>()?;
    tauri::async_runtime::spawn_blocking(move || generals::colors(&game_dir, &layers)).await.map_err(|e| e.to_string())
}

/// What the game with these mods calls its three computer levels (easy, medium, hard).
#[tauri::command]
async fn skirmish_ai_names(app: tauri::AppHandle, game_dir: PathBuf, mod_folders: Option<Vec<String>>) -> Result<[String; 3], String> {
    let cat = catalog()?;
    let ordered = mods::with_bases(&cat, &mod_folders.unwrap_or_default());
    let layers: Vec<PathBuf> = ordered.iter().map(|f| mods_dir(&app).map(|d| d.join(f))).collect::<Result<_, _>>()?;
    tauri::async_runtime::spawn_blocking(move || generals::ai_names(&game_dir, &layers)).await.map_err(|e| e.to_string())
}

/// Where the game's own maps live, lowest priority first: the original Generals (Zero Hour reads its maps too), the game folder, then the mods.
fn official_dirs(app: &tauri::AppHandle, game_dir: &Path, mod_folders: Option<Vec<String>>) -> Result<Vec<PathBuf>, String> {
    let cat = catalog()?;
    let mut dirs: Vec<PathBuf> = steam::base_game_for(&steam::detect(), &assets::generals_dir(&base(app)?)).into_iter().collect();
    dirs.push(game_dir.to_path_buf());
    for f in mods::with_bases(&cat, &mod_folders.unwrap_or_default()) {
        dirs.push(mods_dir(app)?.join(f));
    }
    Ok(dirs)
}

/// Zero Hour's music folders: the original Generals, Zero Hour and every installed mod, whether or not it is selected.
fn music_dirs(app: &tauri::AppHandle, game_dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut dirs = official_dirs(app, game_dir, None)?;
    for m in catalog()? {
        let d = mods_dir(app)?.join(&m.path);
        if d.is_dir() {
            dirs.push(d);
        }
    }
    Ok(dirs)
}

/// The soundtrack of the game on screen, read from the player's own files: Zero Hour with the original Generals and every
/// installed mod, or Red Alert 2 with Yuri's Revenge.
#[tauri::command]
async fn music_tracks(app: tauri::AppHandle, game: String, game_dir: PathBuf) -> Result<Vec<music::Track>, String> {
    let dirs = if game == "ra2" { Vec::new() } else { music_dirs(&app, &game_dir)? };
    let names = catalog()?.into_iter().map(|m| (m.path, m.name)).collect();
    tauri::async_runtime::spawn_blocking(move || if game == "ra2" { music::ra2_tracks(&game_dir) } else { music::zh_tracks(&dirs, &names) })
        .await
        .map_err(|e| e.to_string())?
}

/// One track's audio as raw bytes (an `ArrayBuffer` on the page): MP3 for Zero Hour, 16-bit WAV for Red Alert 2.
#[tauri::command]
async fn music_audio(app: tauri::AppHandle, game: String, game_dir: PathBuf, id: String) -> Result<tauri::ipc::Response, String> {
    // Linux: without GStreamer's audio output the web view aborts and takes the launcher with it.
    music::playback_check(game != "ra2")?;
    let dirs = if game == "ra2" { Vec::new() } else { music_dirs(&app, &game_dir)? };
    let bytes = tauri::async_runtime::spawn_blocking(move || if game == "ra2" { music::ra2_audio(&game_dir, &id) } else { music::zh_audio(&dirs, &id) })
        .await
        .map_err(|e| e.to_string())??;
    Ok(tauri::ipc::Response::new(bytes))
}

/// The skirmish maps of every game that is installed (Zero Hour and each catalog mod), each tagged with the games that ship it.
#[tauri::command]
async fn maps_official(app: tauri::AppHandle, game_dir: PathBuf) -> Result<Vec<maporg::GameMap>, String> {
    let cat = catalog()?;
    let cache = map_library(&app)?.join("official.json");
    let mut games: Vec<(String, Vec<PathBuf>)> = vec![("zh".to_string(), official_dirs(&app, &game_dir, None)?)];
    for m in &cat {
        let dir = mods_dir(&app)?.join(&m.path);
        if dir.is_dir() {
            games.push((m.id.clone(), vec![dir]));
        }
    }
    tauri::async_runtime::spawn_blocking(move || maporg::official_games(&games, &cache)).await.map_err(|e| e.to_string())
}

/// An official map's preview picture and start positions.
#[tauri::command]
async fn official_map_view(app: tauri::AppHandle, game_dir: PathBuf, mod_folders: Option<Vec<String>>, name: String) -> Result<mapview::MapView, String> {
    let dirs = official_dirs(&app, &game_dir, mod_folders)?;
    tauri::async_runtime::spawn_blocking(move || maporg::official_view(&dirs, &name)).await.map_err(|e| e.to_string())?
}

/// How many players each map is for (its start positions), read once per map and remembered.
#[tauri::command]
async fn maps_players(app: tauri::AppHandle) -> Result<std::collections::BTreeMap<String, u8>, String> {
    let (dir, lib) = (maps_dir(&app)?, map_library(&app)?);
    tauri::async_runtime::spawn_blocking(move || {
        let maps: Vec<_> = maporg::list(&dir, &lib).into_iter().map(|m| { let p = if m.enabled { dir.join(&m.name) } else { lib.join("disabled").join(&m.name) }; (m.name, p) }).collect();
        mapview::counts(&maps, &lib.join("players.json"))
    })
    .await
    .map_err(|e| e.to_string())
}

/// A map's preview picture and start positions, whether it is switched on or off.
#[tauri::command]
async fn map_view(app: tauri::AppHandle, name: String) -> Result<mapview::MapView, String> {
    if !maporg::is_safe_name(&name) {
        return Err("not a map name".into());
    }
    let (on, off) = (maps_dir(&app)?.join(&name), map_library(&app)?.join("disabled").join(&name));
    let dir = [on, off].into_iter().find(|d| d.is_dir()).ok_or("that map isn't installed")?;
    tauri::async_runtime::spawn_blocking(move || mapview::view(&name, &dir)).await.map_err(|e| e.to_string())?
}

/// Open the pack's own page (for packs that cannot be fetched automatically).
#[tauri::command]
fn maps_open_pack_page(id: String) -> Result<(), String> {
    let pack = maps::load_packs(MAP_PACKS_JSON).map_err(|e| e.to_string())?.into_iter().find(|p| p.id == id).ok_or("unknown map pack")?;
    if !pack.homepage.starts_with("https://") {
        return Err("unexpected link".into());
    }
    open_url(&pack.homepage)
}

// ---- updates --------------------------------------------------------------------------------------

/// Ask GitHub for a newer release. `None` means up to date. Errors are for the Settings button; the startup check ignores them.
#[tauri::command]
async fn update_check(app: tauri::AppHandle, updates: tauri::State<'_, Updates>) -> Result<Option<update::UpdateInfo>, String> {
    let c = Config::load(&config_path(&app)?);
    let found = tauri::async_runtime::spawn_blocking(move || update::check(update::current_version(), c.beta_updates, &c.skipped_update)).await.map_err(|e| e.to_string())??;
    *updates.0.lock().unwrap() = found.clone();
    Ok(found)
}

/// Download and verify the update, then replace the running app and restart it. Returns only when it could not
/// restart by itself (the installer was opened for the user instead).
#[tauri::command]
async fn update_install(app: tauri::AppHandle, updates: tauri::State<'_, Updates>) -> Result<String, String> {
    let info = updates.0.lock().unwrap().clone().ok_or("check for updates first")?;
    let data = base(&app)?;
    let (data2, info2) = (data.clone(), info.clone());
    *updates.1.lock().unwrap() = "Downloading";
    let phase = app.clone();
    let started = tauri::async_runtime::spawn_blocking(move || {
        // Into a folder only this user can use, not Downloads where any program of this user could swap the file after
        // it was checked; the checksum is checked again right before it is run.
        let work = data2.join("update");
        let file = update::download(&info2, &work.join("download"))?;
        file.unchanged()?;
        *phase.state::<Updates>().1.lock().unwrap() = "Installing";
        if selfupdate::apply(&file.path, &work)? {
            selfupdate::save_marker(&data2, &selfupdate::WhatsNew { version: info2.latest.clone(), notes: info2.notes.clone() })?;
            Ok(None)
        } else {
            update::open_installer(&file).map(Some)
        }
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(|r| r);
    let started = match started {
        Ok(v) => v,
        Err(e) => {
            *updates.1.lock().unwrap() = "";
            return Err(e);
        }
    };
    match started {
        Some(msg) => {
            *updates.1.lock().unwrap() = "";
            Ok(msg)
        }
        None => {
            *updates.1.lock().unwrap() = "Restarting";
            app.exit(0);
            Ok("Restarting…".into())
        }
    }
}

#[derive(serde::Serialize)]
struct UpdateProgress {
    phase: String,
    done: u64,
    total: u64,
}

/// Where the running update is: what it is doing and, while downloading, how many bytes of the installer have arrived.
#[tauri::command]
fn update_progress(app: tauri::AppHandle, updates: tauri::State<Updates>) -> Result<UpdateProgress, String> {
    let phase = updates.1.lock().unwrap().to_string();
    let total = updates.0.lock().unwrap().as_ref().and_then(|u| u.asset.as_ref()).map(|a| a.size).unwrap_or(0);
    let done = std::fs::read_dir(base(&app)?.join("update").join("download"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .max()
        .unwrap_or(0);
    Ok(UpdateProgress { phase, done, total })
}

/// Release notes to show once after an update.
#[tauri::command]
fn whats_new_take(app: tauri::AppHandle) -> Result<Option<selfupdate::WhatsNew>, String> {
    Ok(selfupdate::take_marker(&base(&app)?, update::current_version()))
}

/// The release notes of the last three releases, built into this version.
#[tauri::command]
fn changelog() -> &'static str {
    include_str!("../../../docs/release-notes.md")
}

#[tauri::command]
fn open_release_page(updates: tauri::State<Updates>) -> Result<(), String> {
    let page = updates.0.lock().unwrap().as_ref().map(|u| u.page.clone()).ok_or("no release to show")?;
    if !page.starts_with("https://github.com/") {
        return Err("unexpected release link".into());
    }
    open_url(&page)
}

// ---- launching ------------------------------------------------------------------------------------

#[tauri::command]
async fn icons_install(app: tauri::AppHandle) -> Result<mods::Installed, String> {
    let dir = mods_dir(&app)?;
    let work = base(&app)?.join("tmp");
    tauri::async_runtime::spawn_blocking(move || icons::install(&dir, &work)).await.map_err(|e| e.to_string())?
}

/// Choose the command bar: "hd" (sharp icons) or "pro" (Control Bar Pro for a window of this size, downloaded now unless it is already there).
#[tauri::command]
async fn set_control_bar(app: tauri::AppHandle, choice: String, width: u32, height: u32) -> Result<(), String> {
    let path = config_path(&app)?;
    let pro = choice == "pro";
    if pro {
        let dir = mods_dir(&app)?;
        let work = base(&app)?.join("tmp");
        tauri::async_runtime::spawn_blocking(move || icons::install_pro(&dir, &work, width, height)).await.map_err(|e| e.to_string())??;
    }
    let mut c = Config::load(&path);
    c.control_bar = if pro { "pro".into() } else { String::new() };
    c.save(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn launch_game(app: tauri::AppHandle, relay: tauri::State<Relay>, zh: tauri::State<ZhLobby>, game_dir: PathBuf, mod_folders: Option<Vec<String>>, width: u32, height: u32, fullscreen: bool, skirmish: bool, skirmish_map: Option<String>, skirmish_ai: Option<u32>, skirmish_difficulty: Option<String>, skirmish_start: Option<u32>, skirmish_speed: Option<u32>, skirmish_cash: Option<u32>, ai_boost: Option<u32>, mut skirmish_slots: Option<Vec<launch::SlotSpec>>, room: Option<bool>) -> Result<(), String> {
    let base = base(&app)?;
    let data = app.path().data_dir().map_err(|e| e.to_string())?;
    let exe = find_engine(&app, &data)
        .ok_or("This build has no game engine for your platform yet")?;
    if !game_dir.join("INIZH.big").is_file() {
        return Err(format!("{} has no Zero Hour data (INIZH.big missing)", game_dir.display()));
    }
    let cat = catalog()?;
    let ordered = mods::with_bases(&cat, &mod_folders.clone().unwrap_or_default());
    if let Some((a, b)) = mods::conflict(&cat, &ordered) {
        return Err(format!("{a} and {b} can't be played together. Untick one of them."));
    }
    let mut mod_args = vec![];
    for name in &ordered {
        if let Some(m) = cat.iter().find(|m| &m.path == name) {
            mod_args.extend(m.args.iter().cloned());
        }
    }
    let mod_path = mods::stack(&mods_dir(&app)?, &ordered, mods::RUN_GAME)?.map(|p| p.to_string_lossy().to_string());
    // Connected to a server: the engine gets our virtual IP. Still connecting or rejected: don't start on the wrong network.
    let relay_cfg = launch::relay_for_launch(relay.0.lock().unwrap().as_ref().map(|a| (a.local.to_string(), a.status())))?;
    let relay_cfg_on = relay_cfg.is_some();
    // In a game through the relay every player starts with the level its room master chose.
    let room_ai = relay.0.lock().unwrap().as_ref().and_then(|a| a.room_ai());
    // No more places than the map has start positions (more than that crashes the game at start).
    if let (Some(slots), Some(map)) = (skirmish_slots.as_mut(), skirmish_map.as_deref().filter(|m| maporg::is_safe_name(m))) {
        launch::fit_table(slots, maps_dir(&app).ok().and_then(|d| mapview::player_count(&d.join(map))));
    }
    // The whole table (you, each computer player with its general and team, start positions): checked against the generals this game and mod offer.
    let skirmish_table = match &skirmish_slots {
        Some(slots) => {
            let layers: Vec<PathBuf> = ordered.iter().map(|f| mods_dir(&app).map(|d| d.join(f))).collect::<Result<_, _>>()?;
            Some((launch::skirmish_slots_env(slots, &generals::generals(&game_dir, &layers))?, slots.iter().find(|s| s.kind == "ai").and_then(|s| s.difficulty.clone())))
        }
        None => None,
    };
    // Host or Join in the room on the Online page: the room's game, with this player's place from `zh_lobby_place`, set up by the engine.
    let status = relay.0.lock().unwrap().as_ref().map(|a| a.status());
    let room_env = match (room.unwrap_or(false), status) {
        (true, Some(Status::Connected(vip))) => {
            let layers: Vec<PathBuf> = ordered.iter().map(|f| mods_dir(&app).map(|d| d.join(f))).collect::<Result<_, _>>()?;
            zh.0.lock().unwrap().launch_env(vip, &generals::generals(&game_dir, &layers))?
        }
        (true, _) => return Err("You are not in a room (see the Online page)".into()),
        (false, _) => vec![],
    };
    // An official map the loaded game does not ship (a Shockwave map under Zero Hour): unpack it from whichever installed game does,
    // so it plays like any other map on this mod. The copy is temporary: hidden from the map list, deleted at the next launch.
    if let Ok(d) = maps_dir(&app) { maporg::purge_unpacked(&d); }
    if let Some(name) = skirmish_map.as_deref().filter(|m| maporg::is_safe_name(m)) {
        let have = maps_dir(&app).map(|d| d.join(name).is_dir()).unwrap_or(false) || official_dirs(&app, &game_dir, mod_folders.clone()).is_ok_and(|d| maporg::is_official(&d, name));
        if !have {
            for m in &cat {
                let dir = mods_dir(&app)?.join(&m.path);
                if dir.is_dir() && maporg::extract_official(&[dir], name, &maps_dir(&app)?)? {
                    break;
                }
            }
        }
    }
    let skirmish_env = launch::skirmish_env(skirmish_map.as_deref(), skirmish_ai, skirmish_difficulty.as_deref(), skirmish_start, skirmish_speed, skirmish_cash, |name| maps_dir(&app).map(|d| d.join(name).is_dir()).unwrap_or(false) || official_dirs(&app, &game_dir, mod_folders.clone()).is_ok_and(|d| maporg::is_official(&d, name)))?;
    let opts = launch::LaunchOptions {
        log: engine_log(&app).ok(),
        sync_logs: if Config::load(&config_path(&app)?).sync_logs {
            let dir = sync_logs_dir(&app)?;
            launch::prepare_sync_logs(&dir).map_err(|e| e.to_string())?;
            Some(dir)
        } else {
            None
        },
        width,
        height,
        fullscreen,
        mod_path,
        mod_args,
        relay: relay_cfg,
        env: {
            let mut env = vec![];
            if skirmish {
                env.push(("GEN_AUTO_SKIRMISH".to_string(), "1".to_string()));
                env.extend(skirmish_env.iter().cloned());
                env.extend(launch::ai_boost_env(ai_boost.unwrap_or(0)));
                if let Some((table, diff)) = &skirmish_table {
                    env.push(("GEN_AUTO_SLOTS".to_string(), table.clone()));
                    env.push(("GEN_AUTO_DIFF".to_string(), diff.clone().unwrap_or_else(|| "easy".to_string())));
                }
            }
            if !skirmish && relay_cfg_on {
                env.extend(launch::ai_boost_env(room_ai.unwrap_or(0).into()));
            }
            env.extend(room_env);
            env.push(graphics::camera_env(Config::load(&config_path(&app)?).camera()));
            {
                let c = Config::load(&config_path(&app)?);
                if c.span_monitors {
                    env.push(("GEN_SPAN_MONITORS".to_string(), "1".to_string())); // read by the Linux engine only
                }
                if let Some(r) = graphics::renderer_env(&c.renderer, &exe, std::env::consts::OS) {
                    env.push(r);
                    env.extend(graphics::effects_env(&c.effects));
                    env.extend(graphics::assets_env(&exe, &c.effects));
                }
            }
            // The window title names what is being played: the top mod, else the game.
            let title = ordered.last().and_then(|n| cat.iter().find(|m| &m.path == n)).map(|m| m.name.clone()).unwrap_or_else(|| "Command & Conquer Generals Zero Hour".to_string());
            env.push(("GEN_WINDOW_TITLE".to_string(), title));
            // The name other players see in the lobby: the player's own, else this computer's.
            env.push(("GEN_PLAYER_NAME".to_string(), Config::load(&config_path(&app)?).lobby_name()));
            // The agent only listens to an engine that presents this (other local processes can reach its port).
            if relay_cfg_on {
                if let Some(t) = relay.0.lock().unwrap().as_ref().map(|a| a.token_hex()) {
                    env.push(("GEN_RELAY_TOKEN".to_string(), t));
                }
            }
            // Zero Hour also reads the base game's files.
            if let Some(b) = steam::base_game_for(&steam::detect(), &assets::generals_dir(&base)) {
                env.push(("GEN_GENERALS_PATH".to_string(), b.to_string_lossy().to_string()));
            }
            env
        },
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)); // bundles can lose the exec bit
    }
    // Games of earlier launches are over: the agent forgets their sockets, so this one's are admitted.
    if let Some(a) = relay.0.lock().unwrap().as_ref() {
        a.new_engine();
    }
    let mut child = launch::command(&exe, &game_dir, &opts).spawn().map_err(|e| format!("{}: {e}", exe.display()))?;
    // Wait for it on a thread of its own: a finished child nobody waits for stays a zombie on Linux, and a game that
    // dies at start tells the player why instead of just vanishing.
    let (log, started, handle) = (engine_log(&app)?, std::time::Instant::now(), app.clone());
    // The host's game is open: the room's setup stays put and only the players here now may join, until it closes.
    let room = room.unwrap_or(false);
    if room {
        zh.0.lock().unwrap().set_started(true);
    }
    std::thread::spawn(move || {
        let ok = child.wait().map(|s| s.success()).unwrap_or(true);
        if room {
            handle.state::<ZhLobby>().0.lock().unwrap().set_started(false);
        }
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        if let Some(msg) = launch::early_death(&text, ok, started.elapsed().as_secs()) {
            let _ = handle.emit("game-died", msg);
        }
    });
    // Remember the folder that worked.
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    if c.game_dir != game_dir.to_string_lossy() {
        c.game_dir = game_dir.to_string_lossy().into();
        let _ = c.save(&path);
    }
    Ok(())
}

/// Open the map editor (WorldBuilder) with the given mod layers (the same stack a game would get), on one of the player's maps when `map` names it.
#[tauri::command]
fn launch_editor(app: tauri::AppHandle, running: tauri::State<Editor>, game_dir: PathBuf, mod_folders: Option<Vec<String>>, map: Option<String>) -> Result<(), String> {
    let editor = engine::editor(app.path().resource_dir().ok().as_deref()).ok_or("This build has no map editor for your platform")?;
    if !game_dir.join("INIZH.big").is_file() {
        return Err(format!("{} has no Zero Hour data (INIZH.big missing)", game_dir.display()));
    }
    let cat = catalog()?;
    let ordered = mods::with_bases(&cat, &mod_folders.unwrap_or_default());
    if let Some((a, b)) = mods::conflict(&cat, &ordered) {
        return Err(format!("{a} and {b} can't be used together. Untick one of them."));
    }
    let map_file = match map.as_deref() {
        None => None,
        Some(n) if maporg::is_safe_name(n) => {
            let f = maps_dir(&app)?.join(n).join(format!("{n}.map"));
            if !f.is_file() {
                return Err(format!("{n} isn't switched on, so the editor can't open it. Switch it on in the list first."));
            }
            Some(f)
        }
        Some(_) => return Err("That isn't a map name".into()),
    };
    let mut slot = running.0.lock().unwrap();
    if slot.as_mut().is_some_and(|c| c.try_wait().ok().flatten().is_none()) {
        return Err("World Builder is already open. Close it to open another map.".into());
    }
    let mod_path = mods::stack(&mods_dir(&app)?, &ordered, mods::RUN_EDITOR)?.map(|p| p.to_string_lossy().to_string());
    let base_game = steam::base_game_for(&steam::detect(), &assets::generals_dir(&base(&app)?));
    *slot = Some(launch::editor_command(&editor, &game_dir, base_game.as_deref(), mod_path.as_deref(), map_file.as_deref()).spawn().map_err(|e| format!("{}: {e}", editor.display()))?);
    Ok(())
}

// ---- sending maps to the room ----------------------------------------------------------------------

/// Map sharing (see `mapshare`): the state machine and the clock it runs on (milliseconds since `.1`). A background thread
/// (`map_share_pump`) moves messages between it and the agent; the commands below only change its state.
struct MapShareState(Mutex<mapshare::MapShare>, std::time::Instant);
impl Default for MapShareState {
    fn default() -> Self {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos()) ^ std::process::id().rotate_left(16);
        MapShareState(Mutex::new(mapshare::MapShare::new(seed)), std::time::Instant::now())
    }
}

fn share_library(app: &tauri::AppHandle) -> Result<mapshare::DirLibrary, String> {
    Ok(mapshare::DirLibrary { maps_dir: maps_dir(app)?, disabled_dir: map_library(app)?.join("disabled"), ra2_dir: ra2_maps_dir(app)? })
}

/// Every 40 ms: hand what the relay sent to the state machine, let it say what it wants to say, send that. Takes the relay
/// lock first and the share lock second, everywhere.
fn map_share_pump(app: tauri::AppHandle) {
    let (mut cfg_at, mut name, mut game, mut auto) = (std::time::Instant::now() - std::time::Duration::from_secs(10), String::new(), generals_proto::MAP_GENERALS, false);
    let mut lib: Option<mapshare::DirLibrary> = None;
    loop {
        std::thread::sleep(std::time::Duration::from_millis(40));
        if cfg_at.elapsed() > std::time::Duration::from_secs(2) {
            cfg_at = std::time::Instant::now();
            if let Ok(c) = config_path(&app).map(|p| Config::load(&p)) {
                (name, game, auto) = (c.lobby_name(), if c.is_ra2() { generals_proto::MAP_RA2 } else { generals_proto::MAP_GENERALS }, c.map_auto_accept_here());
            }
            lib = share_library(&app).ok();
        }
        let (relay, st) = (app.state::<Relay>(), app.state::<MapShareState>());
        let guard = relay.0.lock().unwrap();
        let vip = match guard.as_ref().map(|a| a.status()) {
            Some(Status::Connected(v)) => Some(v),
            _ => None,
        };
        let now = st.1.elapsed().as_millis() as u64;
        let mut share = st.0.lock().unwrap();
        share.set_self(now, vip, &name, game, auto);
        let (Some(agent), Some(_)) = (guard.as_ref(), vip) else { continue };
        let incoming = agent.take_map();
        if let Some(lib) = &lib {
            for (from, msg) in incoming {
                share.receive(now, from, msg, lib);
            }
        }
        share.tick(now);
        for (to, msg) in share.drain() {
            agent.send_map(to, msg);
        }
    }
}

/// What the page shows about map sharing: who is in the room, offers waiting for an answer, transfers going each way.
#[tauri::command]
fn map_share_view(share: tauri::State<MapShareState>) -> mapshare::ShareView {
    share.0.lock().unwrap().view(share.1.elapsed().as_millis() as u64)
}

/// Send one of the player's maps to some of the players in the room (`to`: their addresses from `map_share_view`). For
/// Generals `name` is the map's folder, for Red Alert 2 its file. Returns how many offers went out.
#[tauri::command]
async fn map_share_send(app: tauri::AppHandle, share: tauri::State<'_, MapShareState>, name: String, to: Vec<String>) -> Result<usize, String> {
    let c = Config::load(&config_path(&app)?);
    let vips: Vec<_> = to.iter().filter_map(|s| mapshare::MapShare::parse_vip(s)).collect();
    if vips.is_empty() {
        return Err("Choose at least one player.".into());
    }
    let prepared = if c.is_ra2() {
        let app2 = app.clone();
        let entry = tauri::async_runtime::spawn_blocking(move || ra2_find_map(&app2, &name)).await.map_err(|e| e.to_string())??;
        if entry.path.starts_with(ra2_maps_cache(&app)?) {
            return Err("This map comes with the game, so everyone already has it.".into());
        }
        tauri::async_runtime::spawn_blocking(move || mapshare::prepare_ra2(&entry.path)).await.map_err(|e| e.to_string())??
    } else {
        if !maporg::is_safe_name(&name) {
            return Err("That is not a map name.".into());
        }
        let (on, off) = (maps_dir(&app)?.join(&name), map_library(&app)?.join("disabled").join(&name));
        let dir = [on, off].into_iter().find(|d| d.is_dir()).ok_or("That map isn't installed, so there is nothing to send. Maps that come with the game are on everyone's computer.")?;
        tauri::async_runtime::spawn_blocking(move || mapshare::prepare_generals(&dir)).await.map_err(|e| e.to_string())??
    };
    let now = share.1.elapsed().as_millis() as u64;
    let n = share.0.lock().unwrap().send(now, &vips, &prepared)?;
    Ok(n)
}

/// Answer an incoming offer: accept, replace the map of the same name, decline, or decline and block that player.
#[tauri::command]
fn map_share_reply(share: tauri::State<MapShareState>, from: String, id: u32, reply: mapshare::Reply) -> Result<(), String> {
    let from = mapshare::MapShare::parse_vip(&from).ok_or("not a player")?;
    share.0.lock().unwrap().respond(share.1.elapsed().as_millis() as u64, from, id, reply);
    Ok(())
}

/// Stop sending a map to one player.
#[tauri::command]
fn map_share_cancel(share: tauri::State<MapShareState>, to: String, id: u32) -> Result<(), String> {
    let to = mapshare::MapShare::parse_vip(&to).ok_or("not a player")?;
    share.0.lock().unwrap().cancel_out(share.1.elapsed().as_millis() as u64, to, id);
    Ok(())
}

/// Take a finished entry off the list (`incoming`: a map someone sent us, otherwise one we sent).
#[tauri::command]
fn map_share_dismiss(share: tauri::State<MapShareState>, incoming: bool, who: String, id: u32) -> Result<(), String> {
    let who = mapshare::MapShare::parse_vip(&who).ok_or("not a player")?;
    let mut s = share.0.lock().unwrap();
    if incoming { s.dismiss_in(who, id) } else { s.dismiss_out(who, id) }
    Ok(())
}

/// Take maps from the room's master without asking, in the room the launcher is set to join. Off until the player turns it on.
#[tauri::command]
fn map_share_auto_accept(app: tauri::AppHandle, on: bool) -> Result<(), String> {
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    c.set_map_auto_accept_here(on);
    c.save(&path).map_err(|e| e.to_string())
}

// ---- Zero Hour lobby -------------------------------------------------------------------------------

/// The launcher's Zero Hour lobby (see `zh_lobby`), fed by `zh_lobby_poll`; times are milliseconds since `.1`.
struct ZhLobby(Mutex<zh_lobby::Lobby>, std::time::Instant);
impl Default for ZhLobby {
    fn default() -> Self {
        ZhLobby(Mutex::default(), std::time::Instant::now())
    }
}

/// One round of the lobby: read what the room sent, say who we are, and return what the page shows. `None` unless
/// connected. The page calls it every second while Zero Hour is the game.
#[tauri::command]
fn zh_lobby_poll(app: tauri::AppHandle, relay: tauri::State<Relay>, lobby: tauri::State<ZhLobby>) -> Option<zh_lobby::LobbyView> {
    let name = config_path(&app).map(|p| Config::load(&p).lobby_name()).unwrap_or_default();
    let guard = relay.0.lock().unwrap();
    let mut l = lobby.0.lock().unwrap();
    let Some(Status::Connected(vip)) = guard.as_ref().map(|a| a.status()) else {
        *l = zh_lobby::Lobby::default();
        return None;
    };
    let agent = guard.as_ref()?;
    let now = lobby.1.elapsed().as_millis() as u64;
    l.set_self(vip[3], &name, agent.diagnostics().and_then(|d| d.room_master));
    l.set_playing(agent.in_game());
    // Only one game's page polls at a time, so this is the only reader of the lobby channel.
    for (from, blob) in agent.take_lobby() {
        l.receive(now, from, &blob);
    }
    l.prune(now);
    for blob in l.outgoing() {
        agent.send_lobby(&blob);
    }
    Some(l.view())
}

/// A player picks the map (from their own maps) and the options; the start positions come from the file, not the page.
#[tauri::command]
fn zh_lobby_room(
    app: tauri::AppHandle,
    lobby: tauri::State<ZhLobby>,
    map: String,
    official: bool,
    game: String,
    cash: Option<u32>,
    speed: u32,
    limit_superweapons: bool,
    ai: Vec<zh_lobby::AiSeat>,
) -> Result<(), String> {
    if !maporg::is_safe_name(&map) {
        return Err("That isn't a map name".into());
    }
    let starts = if official {
        let c = Config::load(&config_path(&app)?);
        if c.game_dir.is_empty() {
            return Err("Rallypoint doesn't have your Zero Hour folder yet".into());
        }
        let mod_folders = if game == "zh" {
            None
        } else {
            let m = catalog()?.into_iter().find(|m| m.id == game).ok_or("Unknown game")?;
            Some(vec![m.path])
        };
        let dirs = official_dirs(&app, Path::new(&c.game_dir), mod_folders)?;
        if !maporg::is_official(&dirs, &map) {
            return Err(format!("{map:?} isn't a map you have (is it switched on?)"));
        }
        maporg::official(&dirs, &map_library(&app)?.join("official.json"))
            .into_iter()
            .find(|m| m.name.eq_ignore_ascii_case(&map))
            .map(|m| m.players)
            .ok_or_else(|| format!("{map:?} isn't a map you have (is it switched on?)"))?
    } else {
        let dir = maps_dir(&app)?.join(&map);
        if !dir.is_dir() {
            return Err(format!("{map:?} isn't a map you have (is it switched on?)"));
        }
        mapview::player_count(&dir).ok_or_else(|| format!("{map:?} couldn't be read"))?
    };
    if !(2..=8).contains(&starts) {
        return Err(format!("{map:?} is for {starts} players, which isn't a multiplayer map"));
    }
    let settings = zh_lobby::RoomSettings { map, official, game, starts, cash, speed, limit_superweapons, ai, host: 0, lock: None, started: vec![], rev: 0 };
    lobby.0.lock().unwrap().set_settings(settings)
}

/// This player's own general, team, start and colour, shown to the room and played by Host or Join.
#[tauri::command]
fn zh_lobby_place(lobby: tauri::State<ZhLobby>, place: zh_lobby::Place) -> Result<(), String> {
    lobby.0.lock().unwrap().set_place(place)
}

/// Lock the room's setup to this player, or let everyone change it again.
#[tauri::command]
fn zh_lobby_lock(lobby: tauri::State<ZhLobby>, locked: bool) -> Result<(), String> {
    lobby.0.lock().unwrap().set_lock(locked)
}

/// Make this player's game the room's host, for when someone else chose the map first.
#[tauri::command]
fn zh_lobby_take_host(lobby: tauri::State<ZhLobby>) -> Result<(), String> {
    lobby.0.lock().unwrap().take_host()
}

// ---- Red Alert 2 -----------------------------------------------------------------------------------

/// The launcher's Red Alert 2 lobby (see `ra2lobby`), fed by `ra2_lobby_poll`; times are milliseconds since `.1`.
struct Ra2Lobby(Mutex<ra2lobby::Lobby>, std::time::Instant);
impl Default for Ra2Lobby {
    fn default() -> Self {
        Ra2Lobby(Mutex::default(), std::time::Instant::now())
    }
}

/// Which game the launcher shows: "generals" or "ra2". Rooms are per game, so a change leaves the relay room.
#[tauri::command]
fn set_game(app: tauri::AppHandle, relay: tauri::State<Relay>, lobby: tauri::State<Ra2Lobby>, zh: tauri::State<ZhLobby>, game: String) -> Result<(), String> {
    if game != "generals" && game != "ra2" {
        return Err("Unknown game".into());
    }
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    if c.is_ra2() != (game == "ra2") {
        *relay.0.lock().unwrap() = None;
        *lobby.0.lock().unwrap() = ra2lobby::Lobby::default();
        *zh.0.lock().unwrap() = zh_lobby::Lobby::default();
    }
    c.game = game;
    c.save(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn ra2_detect() -> Vec<ra2::Ra2Install> {
    ra2::detect()
}

/// The game's own country flags (side emblem + national flag), read from the player's `ra2.mix`/`ra2md.mix` and
/// returned as PNG data URLs. EA art is never shipped or written to disk by the launcher.
#[tauri::command]
async fn ra2_country_flags(game_dir: String) -> Result<Vec<ra2flags::Ra2Flag>, String> {
    tauri::async_runtime::spawn_blocking(move || ra2flags::country_flags(Path::new(&game_dir)))
        .await
        .map_err(|e| e.to_string())?
}

/// The game's own title art (Yuri's Revenge's title picture, else the logo `launchermd.bmp` / `LAUNCHER.BMP` from the
/// player's game folder), returned as a BMP data URL. EA art is never shipped or written to disk by the launcher.
#[tauri::command]
async fn ra2_game_art(game_dir: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = Path::new(&game_dir);
        pictures::ra2_title(dir).or_else(|| ra2::game_art(dir)).map(|b| format!("data:image/bmp;base64,{}", mapview::base64(&b)))
    })
    .await
    .map_err(|e| e.to_string())
}

/// Is `path` a Red Alert 2 with Yuri's Revenge? Saved when it is.
#[tauri::command]
fn ra2_check_dir(app: tauri::AppHandle, path: String) -> Result<GameCheck, String> {
    let p = path.trim();
    if p.is_empty() {
        return Ok(GameCheck { ok: false, message: "Choose the folder that contains ra2md.mix".into() });
    }
    match ra2::check_dir(Path::new(p)) {
        Err(message) => Ok(GameCheck { ok: false, message }),
        Ok(i) => {
            let cfg = config_path(&app)?;
            let mut c = Config::load(&cfg);
            c.ra2.game_dir = i.dir.to_string_lossy().to_string();
            c.save(&cfg).map_err(|e| e.to_string())?;
            Ok(GameCheck { ok: true, message: "Yuri's Revenge found".into() })
        }
    }
}

/// Screen size (0 x 0: the screen's own), window, interface size, world zoom, sound, and the default side and colour.
#[tauri::command(rename_all = "snake_case")]
fn ra2_set_settings(
    app: tauri::AppHandle,
    width: u32,
    height: u32,
    windowed: bool,
    side: i32,
    color: i32,
    ui_scale: Option<u32>,
    world_zoom: Option<u32>,
    sound: Option<bool>,
) -> Result<(), String> {
    let (ui_scale, world_zoom) = (ui_scale.unwrap_or(0), world_zoom.unwrap_or(0));
    if !(-1..ra2launch::SIDES).contains(&side) || !(-1..ra2launch::COLORS).contains(&color) {
        return Err("That setting is out of range".into());
    }
    ra2::validate_display(width, height, ui_scale, world_zoom)?;
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    c.ra2 = ra2::Ra2Config {
        width,
        height,
        windowed,
        ui_scale,
        world_zoom,
        sound: sound.unwrap_or(true),
        side,
        color,
        ..c.ra2
    };
    c.save(&path).map_err(|e| e.to_string())
}

/// The Red Alert 2 picture settings (Settings > Graphics).
#[tauri::command(rename_all = "snake_case")]
fn ra2_set_gfx(app: tauri::AppHandle, gfx: ra2::Ra2Gfx) -> Result<(), String> {
    gfx.validate()?;
    let path = config_path(&app)?;
    let mut c = Config::load(&path);
    c.ra2.gfx = gfx;
    c.save(&path).map_err(|e| e.to_string())
}

/// The launcher's own Red Alert 2 map folder, `<app data>/GeneralsZH/RA2Maps` (made on first use); maps dropped there
/// are listed beside the ones in the game folder.
fn ra2_maps_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let d = base(app)?.join("RA2Maps");
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    Ok(d)
}

/// Where `--extract-maps` writes plain INI + index.json: `<app data>/GeneralsZH/ra2/maps-cache`.
fn ra2_maps_cache(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(base(app)?.join("ra2").join("maps-cache"))
}

/// Bundled community `.mmx`/`.yro` zips: in the app resources, or the repo `mods/ra2-mappacks` when developing.
fn ra2_mappacks_dir(app: &tauri::AppHandle) -> Option<PathBuf> {
    if let Ok(r) = app.path().resource_dir() {
        for name in ["ra2-mappacks", "mods/ra2-mappacks"] {
            let p = r.join(name);
            if p.is_dir() {
                return Some(p);
            }
        }
    }
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods/ra2-mappacks");
    dev.is_dir().then_some(dev)
}

fn ra2_map_list(app: &tauri::AppHandle) -> Result<Vec<ra2maps::Ra2Entry>, String> {
    let c = Config::load(&config_path(app)?);
    let mut dirs = vec![];
    let cache_dir = ra2_maps_cache(app)?;
    let packs = ra2_maps_dir(app)?;
    if !c.ra2.game_dir.is_empty() {
        let game = PathBuf::from(&c.ra2.game_dir);
        if let Some(eng) = ra2launch::engine(app.path().resource_dir().ok().as_deref()) {
            // Best-effort: a failed extract still leaves any previous cache and the loose maps.
            let _ = ra2maps::refresh_extract_with(&eng, &game, &cache_dir, Some(&packs));
        }
        dirs.push(game);
    }
    dirs.push(packs);
    Ok(ra2maps::list_all(&dirs, &map_library(app)?.join("ra2.json"), Some(&cache_dir)))
}

/// A map by its file name (loose or extracted), in the player's own folders / cache only.
fn ra2_find_map(app: &tauri::AppHandle, file: &str) -> Result<ra2maps::Ra2Entry, String> {
    if !ra2launch::safe_map_name(file) {
        return Err("That is not a map file name".into());
    }
    ra2_map_list(app)?
        .into_iter()
        .find(|e| e.path.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(file)))
        .ok_or_else(|| format!("You don't have the map {file}"))
}

#[tauri::command]
async fn ra2_maps(app: tauri::AppHandle) -> Result<Vec<ra2maps::Ra2Entry>, String> {
    tauri::async_runtime::spawn_blocking(move || ra2_map_list(&app)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn ra2_map_view(app: tauri::AppHandle, file: String) -> Result<ra2maps::Ra2View, String> {
    tauri::async_runtime::spawn_blocking(move || ra2maps::view(&ra2_find_map(&app, &file)?.path)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn ra2_open_maps_folder(app: tauri::AppHandle) -> Result<(), String> {
    open_folder(&ra2_maps_dir(&app)?)
}

#[derive(serde::Serialize)]
struct Ra2CommunityPacks {
    packs: Vec<ra2maps::CommunityPack>,
    /// `.mmx`/`.yro` already in the player's RA2Maps folder.
    installed_files: usize,
    /// Bundled zips are present (dev tree or release resources).
    available: bool,
}

#[tauri::command]
fn ra2_community_packs(app: tauri::AppHandle) -> Result<Ra2CommunityPacks, String> {
    let packs = ra2maps::load_community_packs(RA2_MAP_PACKS_JSON).map_err(|e| e.to_string())?;
    let dest = ra2_maps_dir(&app)?;
    Ok(Ra2CommunityPacks {
        packs,
        installed_files: ra2maps::community_pack_file_count(&dest),
        available: ra2_mappacks_dir(&app).is_some(),
    })
}

/// Unpack every bundled community map pack into Rallypoint's RA2Maps folder (and sync into the game folder on the next
/// map list so `--extract-maps` can read them).
#[tauri::command]
async fn ra2_install_community_packs(app: tauri::AppHandle) -> Result<(usize, usize), String> {
    let packs = ra2maps::load_community_packs(RA2_MAP_PACKS_JSON).map_err(|e| e.to_string())?;
    let src = ra2_mappacks_dir(&app).ok_or("This build has no community map packs bundled")?;
    let dest = ra2_maps_dir(&app)?;
    let work = base(&app)?.join("tmp");
    tauri::async_runtime::spawn_blocking(move || ra2maps::install_community_packs(&packs, &src, &dest, &work))
        .await
        .map_err(|e| e.to_string())?
}

/// Start Red Alert 2 with `setup`: a skirmish, or an online game from the lobby (then through the relay's tunnel).
#[tauri::command]
fn ra2_launch(app: tauri::AppHandle, relay: tauri::State<Relay>, setup: ra2launch::Ra2Setup) -> Result<(), String> {
    let c = Config::load(&config_path(&app)?);
    if c.ra2.game_dir.is_empty() {
        return Err("Rallypoint doesn't have your Red Alert 2 files yet".into());
    }
    let online = setup.players.iter().filter(|p| p.ai.is_none()).count() > 1;
    let map = ra2_find_map(&app, &setup.map)?;
    let mut setup = ra2launch::validate(setup, map.players as usize, online)?;
    let engine = ra2launch::engine(app.path().resource_dir().ok().as_deref()).ok_or("The RA2 engine is not in this build yet")?;
    if online {
        let guard = relay.0.lock().unwrap();
        let agent = guard.as_ref().ok_or("You are not connected to a server")?;
        let Status::Connected(vip) = agent.status() else { return Err("You are not connected to a server".into()) };
        let token = agent.arm_tunnel();
        setup.tunnel = Some(ra2launch::Tunnel { port: agent.tunnel_port(), id: vip[3], token });
    }
    // this machine's seat: the player with our tunnel id online, the one human in a skirmish
    let local = match setup.tunnel {
        Some(t) => setup.players.iter().position(|p| p.tunnel_id == Some(t.id)).ok_or("You are not in this game")?,
        None => setup.players.iter().position(|p| p.ai.is_none()).ok_or("A skirmish needs you in it")?,
    };
    if setup.tunnel.is_none() {
        setup.players[local].name = c.lobby_name(); // the page sends a placeholder; the saved name wins
    }
    let ini = ra2launch::launch_ini(&setup, &map.map, local)?;
    let file = base(&app)?.join("ra2").join("launch.ini");
    std::fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&file, ini).map_err(|e| e.to_string())?;
    let mut cmd = ra2launch::command(&engine, Path::new(&c.ra2.game_dir), &file, &c.ra2);
    ra2launch::attach_log(&mut cmd, &file.with_file_name("engine.log")); // Settings > Help > Debug logs
    cmd.spawn().map_err(|e| format!("{}: {e}", engine.display()))?;
    Ok(())
}

/// Start Red Alert 2 with no setup: the engine opens its own main menu, where the player picks a campaign,
/// loads a save or sets up a game.
#[tauri::command]
fn ra2_campaign(app: tauri::AppHandle) -> Result<(), String> {
    let c = Config::load(&config_path(&app)?);
    if c.ra2.game_dir.is_empty() {
        return Err("Rallypoint doesn't have your Red Alert 2 files yet".into());
    }
    let engine = ra2launch::engine(app.path().resource_dir().ok().as_deref()).ok_or("The RA2 engine is not in this build yet")?;
    let mut cmd = ra2launch::command_plain(&engine, Path::new(&c.ra2.game_dir), &c.ra2);
    ra2launch::attach_log(&mut cmd, &base(&app)?.join("ra2").join("engine.log")); // Settings > Help > Debug logs
    cmd.spawn().map_err(|e| format!("{}: {e}", engine.display()))?;
    Ok(())
}

/// One round of the lobby: read what the room sent, say who we are, and return what the page shows. `None` unless
/// connected. The page calls it every second while Red Alert 2 is the game.
#[tauri::command]
fn ra2_lobby_poll(app: tauri::AppHandle, relay: tauri::State<Relay>, lobby: tauri::State<Ra2Lobby>) -> Option<ra2lobby::LobbyView> {
    let name = config_path(&app).map(|p| Config::load(&p).lobby_name()).unwrap_or_default();
    let guard = relay.0.lock().unwrap();
    let mut l = lobby.0.lock().unwrap();
    let Some(Status::Connected(vip)) = guard.as_ref().map(|a| a.status()) else {
        *l = ra2lobby::Lobby::default();
        return None;
    };
    let agent = guard.as_ref()?;
    let now = lobby.1.elapsed().as_millis() as u64;
    l.set_self(vip[3], &name, agent.diagnostics().and_then(|d| d.room_master));
    for (from, blob) in agent.take_lobby() {
        l.receive(now, from, &blob);
    }
    l.prune(now);
    for blob in l.outgoing() {
        agent.send_lobby(&blob);
    }
    Some(l.view())
}

#[tauri::command]
fn ra2_lobby_seat(lobby: tauri::State<Ra2Lobby>, seat: ra2lobby::Seat) -> Result<(), String> {
    lobby.0.lock().unwrap().set_seat(seat)
}

/// The host picks the map (by file name, from its own list) and the options; the starts and the map's name come from
/// the file, not the page.
#[tauri::command]
fn ra2_lobby_room(
    app: tauri::AppHandle,
    lobby: tauri::State<Ra2Lobby>,
    map: String,
    credits: u32,
    speed: u8,
    crates: Option<bool>,
    superweapons: Option<bool>,
    allies: Option<bool>,
    auto_repair: Option<bool>,
    crate_minimum: Option<u32>,
    ai_boost: Option<u8>,
    ai: Vec<ra2lobby::AiSeat>,
) -> Result<(), String> {
    let m = ra2_find_map(&app, &map)?;
    let crates_on = crates.unwrap_or(true);
    let boost = ai_boost.unwrap_or(0);
    if boost > 3 {
        return Err("Stronger AI level must be 0 to 3".into());
    }
    let settings = ra2lobby::RoomSettings {
        map,
        map_name: m.name,
        starts: m.players,
        credits,
        speed,
        crates: crates_on,
        superweapons: superweapons.unwrap_or(true),
        allies: allies.unwrap_or(true),
        auto_repair: auto_repair.unwrap_or(true),
        crate_minimum: if crates_on { crate_minimum } else { None },
        ai_boost: boost,
        ai,
        rev: 0,
    };
    lobby.0.lock().unwrap().set_settings(settings)
}

/// The host starts: the setup goes to everyone in the room, and back to the page for this player's own launch.
#[tauri::command]
fn ra2_lobby_start(lobby: tauri::State<Ra2Lobby>) -> Result<ra2launch::Ra2Setup, String> {
    let t = SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() ^ d.as_secs() as u32).unwrap_or(0);
    lobby.0.lock().unwrap().start(t ^ std::process::id().rotate_left(16))
}

fn main() {
    tauri::Builder::default()
        // Each start: clear out what the updater downloaded or staged for the version that is now running.
        .setup(|app| {
            let handle = app.handle().clone();
            std::thread::spawn(move || map_share_pump(handle));
            if let Ok(data) = base(app.handle()) {
                std::thread::spawn(move || {
                    update::cleanup(&data, update::current_version());
                });
            }
            Ok(())
        })
        .manage(Relay::default())
        .manage(Downloads::default())
        .manage(RelayServer::default())
        .manage(ModWatch::default())
        .manage(Updates::default())
        .manage(Editor::default())
        .manage(MapJobs::default())
        .manage(Ra2Lobby::default())
        .manage(ZhLobby::default())
        .manage(MapShareState::default())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            detect_games, check_game_dir, diagnose, open_game_data_folder, assets_start, assets_status, assets_submit, assets_use_code, assets_cancel, steam_forget_login, reset_rallypoint,
            get_config, save_config, set_player_name, set_camera_height, set_engine_arch, set_span_monitors, set_renderer, set_effect, set_effect_preset, graphics_apply_high, set_sync_logs, open_sync_logs_folder, make_debug_bundle, make_ra2_debug_bundle, sync_compare, save_game_dir, set_setup_done, set_ra2_setup_done, set_check_updates, set_beta_updates, update_skip,
            update_check, update_install, update_progress, whats_new_take, changelog, open_release_page,
            maps_info, maps_install_pack, maps_status, maps_cancel, maps_install_path, maps_organiser, maps_official, official_map_view, maps_players, music_tracks, music_audio, skirmish_generals, skirmish_sides, ra2_sides, online_art, skirmish_ai_names, multiplayer_colors, map_view, maps_set_enabled, maps_delete, maps_open_pack_page,
            map_share_view, map_share_send, map_share_reply, map_share_cancel, map_share_dismiss, map_share_auto_accept,
            relay_connect, relay_disconnect, room_password_save, room_passwords_saved, relay_connection, relay_forget_key, relay_status, relay_diagnostics, relay_set_ai, relay_set_ai_lock,
            mods_list, mods_get, mods_poll, downloads_dir, mods_cancel_watch, mods_install, mods_remove, open_mods_folder, game_art, open_github, open_homepage, open_download_page, icons_install, set_control_bar,
            launch_game, launch_editor, zh_lobby_poll, zh_lobby_room, zh_lobby_place, zh_lobby_lock, zh_lobby_take_host,
            set_game, ra2_detect, ra2_country_flags, ra2_game_art, ra2_check_dir, ra2_set_settings, ra2_set_gfx, ra2_maps, ra2_map_view, ra2_open_maps_folder, ra2_community_packs, ra2_install_community_packs, ra2_launch, ra2_campaign, ra2_lobby_poll, ra2_lobby_seat, ra2_lobby_room, ra2_lobby_start
        ])
        .run(tauri::generate_context!())
        .expect("tauri");
}
