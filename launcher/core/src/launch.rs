//! Build the engine command line. Resolution flags are the engine's existing `-xres/-yres`;
//! arbitrary-size and zoom support land with the Phase 2 engine patches.
use crate::proc::quiet;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct LaunchOptions {
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    /// Full path to a mod folder/.big, if any.
    pub mod_path: Option<String>,
    #[serde(default)]
    pub mod_args: Vec<String>,
    /// Tunnel agent address and our virtual IP; the patched engine reads these from the environment.
    #[serde(default)]
    pub relay: Option<(String, String)>,
    /// Extra environment for the engine (e.g. `GEN_AUTO_SKIRMISH=1`).
    #[serde(default)]
    pub env: Vec<(String, String)>,
    /// GenTool-style higher camera. Off unless the user asks, so online games keep the retail view.
    #[serde(default)]
    pub raised_camera: bool,
    /// Where to write what the engine prints (its network and error lines); replaced on every launch.
    #[serde(default)]
    pub log: Option<std::path::PathBuf>,
    /// Folder for the engine's per-frame simulation logs (see `syncdiff`). `None` = not recording.
    #[serde(default)]
    pub sync_logs: Option<std::path::PathBuf>,
}

pub fn args(o: &LaunchOptions) -> Vec<String> {
    let mut a = vec![
        if o.fullscreen { "-fullscreen" } else { "-win" }.to_string(),
        "-xres".into(),
        o.width.to_string(),
        "-yres".into(),
        o.height.to_string(),
    ];
    if let Some(m) = &o.mod_path {
        a.extend(["-mod".into(), m.clone()]);
    }
    a.extend(o.mod_args.iter().cloned());
    // The first ten seconds of simulation frame by frame, then every checksum frame (every 100) for the rest of the game: enough to see where two
    // players' games first differ, at the start or minutes in. (The engine decides which frames to write; see CRCDebug.cpp.)
    if let Some(dir) = &o.sync_logs {
        a.extend(["-DebugCRCFromFrame".into(), "0".into(), "-DebugCRCUntilFrame".into(), "1000000".into(), "-SaveDebugCRCPerFrame".into(), dir.to_string_lossy().to_string()]);
        // Per-object lines, not only the frame total, so a desync log says which object diverged.
        a.push("-LogObjectCRCs".into());
        // The game state is only written out when a checksum is taken (every 100 frames normally): every 10 narrows down where it went wrong.
        a.extend(["-NetCRCInterval".into(), "10".into(), "-ReplayCRCInterval".into(), "10".into()]);
    }
    // EA and Generals logo movies. The engine's own -nologo; the menu scene stays.
    a.push("-nologo".into());
    a
}

/// The engine only creates the last folder of the sync-log path and ignores failure, so a missing
/// parent means the per-frame files are never written. Make the folder before the game starts.
pub fn prepare_sync_logs(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)
}

/// Loading picture for a mod folder. The engine otherwise paints `Install_Final.bmp` from the game
/// folder, which is Zero Hour's. Shockwave ships `Install_Final_shw.bmp` and Rise of the Reds
/// `Install_Final_rotr.bmp` beside their archives.
pub fn splash_bitmap(mod_dir: &Path) -> Option<std::path::PathBuf> {
    for name in ["Install_Final.bmp", "Install_Final_shw.bmp", "Install_Final_rotr.bmp"] {
        let path = mod_dir.join(name);
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

/// The game's own picture for the Play page, as the bytes of a BMP. `layers` are the mod folders being played, base first
/// (Shockwave, then Chaos on top). From the top layer down, each gives its loose loading picture, else a menu picture from
/// its archives; then Zero Hour's `Install_Final.bmp` from the game folder. Read from the player's files at run time
/// (nothing of it ships with Rallypoint). Only a plain BMP of sane size, or a TGA that decodes.
pub fn game_art(game_dir: &Path, layers: &[std::path::PathBuf]) -> Option<Vec<u8>> {
    let bmp = |path: &Path| -> Option<Vec<u8>> {
        let meta = std::fs::metadata(path).ok()?;
        if !meta.is_file() || meta.len() < 64 || meta.len() > 6 * 1024 * 1024 {
            return None;
        }
        let bytes = std::fs::read(path).ok()?;
        bytes.starts_with(b"BM").then_some(bytes)
    };
    for dir in layers.iter().rev() {
        if let Some(b) = splash_bitmap(dir).and_then(|p| bmp(&p)) {
            return Some(b);
        }
        if let Some(img) = crate::generals::menu_art(dir).and_then(|t| crate::mapview::decode_tga(&t).ok()) {
            return Some(crate::mapview::to_bmp(&crate::mapview::crop_backdrop(&img)));
        }
    }
    bmp(&game_dir.join("Install_Final.bmp"))
}

/// "Stronger AI" (0 off, 1 to 3): the engine's computer players build faster (structures, teams and rebuilds),
/// run extra supply gatherers plus free supplies, start attack teams with less banked, and fight at least as
/// well as Medium (1) or Brutal (2-3). For a skirmish it is local; in a relay room every player starts with the
/// master's level (it is part of the simulation id, so mismatches are refused at the lobby). Anything but 1 to 3 sets nothing.
pub fn ai_boost_env(level: u32) -> Option<(String, String)> {
    (1..=3).contains(&level).then(|| ("GEN_AI_BOOST".to_string(), level.to_string()))
}

/// Environment for a skirmish started from the map list: the map (a folder in the game's Maps folder, which `exists` checks),
/// how many computer opponents (1 to 7), how hard they are, which start position (1 to 8) the player takes and the game speed (50 to 200 percent) and the starting money (1,000 to 1,000,000). Anything else is refused: these come from the page.
pub fn skirmish_env(map: Option<&str>, ai: Option<u32>, difficulty: Option<&str>, start: Option<u32>, speed: Option<u32>, cash: Option<u32>, exists: impl Fn(&str) -> bool) -> Result<Vec<(String, String)>, String> {
    let mut env = vec![];
    if let Some(m) = map {
        if !crate::maporg::is_safe_name(m) || !exists(m) {
            return Err(format!("{m:?} isn't a map you have (is it switched on?)"));
        }
        env.push(("GEN_AUTO_MAP".to_string(), m.to_string()));
    }
    if let Some(n) = ai {
        if !(1..=7).contains(&n) {
            return Err("a skirmish has 1 to 7 opponents".into());
        }
        env.push(("GEN_AUTO_AI".to_string(), n.to_string()));
    }
    if let Some(d) = difficulty {
        if !["easy", "medium", "brutal"].contains(&d) {
            return Err("the difficulty is easy, medium or brutal".into());
        }
        env.push(("GEN_AUTO_DIFF".to_string(), d.to_string()));
    }
    if let Some(n) = start {
        if !(1..=8).contains(&n) {
            return Err("a start position is 1 to 8".into());
        }
        env.push(("GEN_AUTO_START".to_string(), n.to_string()));
    }
    // The game speed in percent; 100 is normal and sets nothing.
    if let Some(n) = speed {
        if !(50..=200).contains(&n) {
            return Err("the game speed is 50 to 200 percent".into());
        }
        if n != 100 {
            env.push(("GEN_GAME_SPEED".to_string(), n.to_string()));
        }
    }
    // Starting money; none keeps the game's own choice.
    if let Some(n) = cash {
        if !(1_000..=1_000_000).contains(&n) {
            return Err("the starting money is 1,000 to 1,000,000".into());
        }
        env.push(("GEN_AUTO_CASH".to_string(), n.to_string()));
    }
    Ok(env)
}

/// One place at the table of a skirmish, as the map preview sets it up.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct SlotSpec {
    /// `player` (you, always first), `ai` or `closed`.
    pub kind: String,
    /// For an `ai`: easy, medium or brutal.
    pub difficulty: Option<String>,
    /// The general's internal name (`FactionChinaTankGeneral`); `None` is random.
    pub faction: Option<String>,
    /// Team 0 to 3; `None` is every one for themselves.
    pub team: Option<u32>,
    /// Start position 1 to 8 on the map; `None` is random.
    pub start: Option<u32>,
    /// The game's colour number (`generals::colors`); `None` is random. Only the room's game uses it.
    #[serde(default)]
    pub color: Option<u8>,
}

/// The whole table for `GEN_AUTO_SLOTS`: `player,<general|random>,<team|-1>,<start|0>`, `ai,<difficulty>,<general|random>,<team|-1>,<start|0>`
/// or `closed`, joined by `;`, you first, with `,<colour>` after the start when a place has one. Generals must be ones the
/// chosen game offers (`generals`), starts and colours must not repeat.
pub fn skirmish_slots_env(slots: &[SlotSpec], generals: &[crate::generals::General]) -> Result<String, String> {
    if slots.len() < 2 || slots.len() > 8 {
        return Err("a skirmish has 2 to 8 places".into());
    }
    if slots[0].kind != "player" {
        return Err("you are the first place".into());
    }
    if !slots[1..].iter().any(|s| s.kind == "ai") {
        return Err("a skirmish needs at least one computer opponent".into());
    }
    slots_table(slots, generals)
}

/// `GEN_AUTO_SLOTS` for any table, also the one place a player who joins a LAN game sends (`zh_lobby::Lobby::launch_env`).
pub fn slots_table(slots: &[SlotSpec], generals: &[crate::generals::General]) -> Result<String, String> {
    let (mut starts, mut colors) = (std::collections::HashSet::new(), std::collections::HashSet::new());
    let mut parts = vec![];
    for s in slots {
        if s.kind == "closed" {
            parts.push("closed".to_string());
            continue;
        }
        let faction = match &s.faction {
            None => "random".to_string(),
            Some(f) if generals.iter().any(|g| &g.id == f) => f.clone(),
            Some(f) => return Err(format!("{f:?} isn't a general in this game")),
        };
        let team = match s.team {
            None => "-1".to_string(),
            Some(t) if t <= 3 => t.to_string(),
            Some(_) => return Err("a team is 1 to 4".into()),
        };
        let start = match s.start {
            None => "0".to_string(),
            Some(n) if (1..=8).contains(&n) && starts.insert(n) => n.to_string(),
            Some(_) => return Err("a start position is 1 to 8 and each can be taken once".into()),
        };
        let color = match s.color {
            None => String::new(),
            Some(c) if c < 16 && colors.insert(c) => format!(",{c}"),
            Some(_) => return Err("each colour can be taken once".into()),
        };
        match s.kind.as_str() {
            "player" => parts.push(format!("player,{faction},{team},{start}{color}")),
            "ai" => {
                let d = s.difficulty.as_deref().unwrap_or("easy");
                if !["easy", "medium", "brutal"].contains(&d) {
                    return Err("the difficulty is easy, medium or brutal".into());
                }
                parts.push(format!("ai,{d},{faction},{team},{start}{color}"));
            }
            other => return Err(format!("{other:?} isn't a kind of place")),
        }
    }
    Ok(parts.join(";"))
}

/// A table never has more places than the map has start positions (the game's own lobby never offers more, and a game started
/// with more crashes). Places past the map's are dropped; `None` (an official map, or a map that can't be read) leaves the table alone.
pub fn fit_table(slots: &mut Vec<SlotSpec>, starts: Option<u8>) {
    if let Some(n) = starts.filter(|n| *n >= 2) {
        slots.truncate(n as usize);
    }
}

/// Is the network ready for the game? No relay at all means offline play, which is fine. A relay that has
/// not accepted us yet would start the game on the wrong network (and fail with a socket error in the LAN
/// lobby), so that is refused. Returns the agent address and our virtual IP to hand to the engine.
pub fn relay_for_launch(agent: Option<(String, crate::agent::Status)>) -> Result<Option<(String, String)>, String> {
    use crate::agent::Status;
    match agent {
        None => Ok(None),
        Some((local, Status::Connected(v))) => Ok(Some((local, format!("{}.{}.{}.{}", v[0], v[1], v[2], v[3])))),
        Some((_, Status::Connecting)) => Err("Still connecting to the server. Try again in a moment.".into()),
        Some((_, Status::Rejected(_))) => Err("You are not connected to the server (see the Online tab). Fix that, or disconnect to play offline.".into()),
    }
}

/// Runs the engine from the game dir so it finds the `.big` files.
pub fn command(engine: &Path, game_dir: &Path, o: &LaunchOptions) -> Command {
    let mut c = Command::new(engine);
    quiet(&mut c).current_dir(game_dir).args(args(o)); // no stray console if the engine is a console-subsystem build
    c.envs(o.env.iter().map(|(k, v)| (k, v)));
    // The engine fork's external-control API (an unauthenticated HTTP/WebSocket server on 127.0.0.1 that can pause the
    // game and issue commands) is not compiled in (patch 0086). Set after `o.env` so nothing can switch it back on.
    c.env("GEN_API_OFF", "1");
    // The macOS engine only accepts resolutions it advertises; naming the chosen one makes any size (4K, ultrawide,
    // a custom value) valid. Other platforms ignore it.
    if o.width >= 640 && o.height >= 480 {
        c.env("GEN_EXTRA_RES", format!("{}x{}", o.width, o.height));
    }
    if let Some((agent, vip)) = &o.relay {
        c.env("GEN_RELAY", agent).env("GEN_RELAY_VIP", vip);
    }
    // Weather.ini is only in Zero Hour's archives. If the process is not started in that folder, the engine
    // reads this and loads them. A trailing separator is added on the engine side.
    c.env("GEN_ZH_PATH", game_dir);
    // The Dock icon (macOS): the game's own, from the player's install.
    if let Some(ico) = ["GeneralsZH.ico", "Generals.ico"].iter().map(|n| game_dir.join(n)).find(|p| p.is_file()) {
        c.env("GEN_APP_ICON", ico);
    }
    // The engine paints Install_Final.bmp from the game folder unless this names a mod's picture.
    if let Some(dir) = o.mod_path.as_deref() {
        if let Some(bmp) = splash_bitmap(Path::new(dir)) {
            c.env("GEN_SPLASH", bmp);
        }
    }
    if o.raised_camera {
        c.env("GEN_MAX_CAMERA_HEIGHT", "600");
        c.env("GEN_CAMERA_PITCH", "37");
    }
    if let Some(f) = o.log.as_ref().and_then(|p| open_log(p, o)) {
        if let Ok(g) = f.try_clone() {
            c.stdout(g);
        }
        c.stderr(f);
    }
    c
}

/// The map editor: started in the game folder like the engine, with the selected mod's layers (`mod_path`, the folder
/// `mods::stack` made, or a single archive) and the base game, which the editor reads through the same variables.
/// With `wine` (Linux) the Windows editor runs under it, and every path the editor reads is given as a Wine `Z:` path.
/// Without it a native editor gets plain paths; on Linux it also gets `QT_QPA_PLATFORM=xcb` (Xwayland on Wayland) and, when
/// the bundle has `lib/` beside it, `LD_LIBRARY_PATH` with that folder in front of what the launcher was started with.
pub fn editor_command(editor: &Path, game_dir: &Path, base_game: Option<&Path>, mod_path: Option<&str>, map: Option<&Path>, wine: Option<&Path>) -> Command {
    let dos = |p: &Path| if wine.is_some() { std::ffi::OsString::from(format!("Z:{}", p.to_string_lossy().replace('/', "\\"))) } else { p.as_os_str().to_owned() };
    let mut c = match wine {
        Some(w) => {
            let mut c = Command::new(w);
            c.arg(editor);
            c
        }
        None => Command::new(editor),
    };
    quiet(&mut c).current_dir(game_dir);
    // The editor reads the standard MFC command line: a map file opens in it.
    if let Some(m) = map {
        c.arg(dos(m));
    }
    c.env("GEN_ZH_PATH", dos(game_dir));
    if let Some(b) = base_game {
        c.env("GEN_GENERALS_PATH", dos(b));
    }
    if let Some(m) = mod_path {
        let single = [".big", ".gib"].iter().any(|e| m.to_ascii_lowercase().ends_with(e));
        c.env(if single { "GEN_MOD" } else { "GEN_MOD_DIR" }, dos(Path::new(m)));
    }
    if wine.is_none() && cfg!(target_os = "linux") {
        c.env("QT_QPA_PLATFORM", "xcb");
        if let Some(lib) = crate::engine::editor_lib(editor) {
            c.env("LD_LIBRARY_PATH", ld_library_path(&lib, std::env::var_os("LD_LIBRARY_PATH").as_deref()));
        }
    }
    c
}

/// `lib` in front of the existing `LD_LIBRARY_PATH` (if any and not empty).
fn ld_library_path(lib: &Path, existing: Option<&std::ffi::OsStr>) -> std::ffi::OsString {
    let mut v = std::ffi::OsString::from(lib);
    if let Some(e) = existing.filter(|e| !e.is_empty()) {
        v.push(":");
        v.push(e);
    }
    v
}

/// Fresh log file with a first line saying how the engine was started (never the room password or serial).
fn open_log(path: &Path, o: &LaunchOptions) -> Option<std::fs::File> {
    use std::io::Write;
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).ok()?;
    }
    // The game before this one stays as engine.log.1: a crash or desync is often looked at after the next start.
    let _ = std::fs::rename(path, path.with_extension("log.1"));
    let mut f = std::fs::File::create(path).ok()?;
    let splash = o.mod_path.as_deref().and_then(|dir| splash_bitmap(Path::new(dir))).and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_else(|| "retail".into());
    let _ = writeln!(f, "[launcher] {}x{} fullscreen={} relay={} splash={}", o.width, o.height, o.fullscreen, o.relay.as_ref().map(|(a, v)| format!("agent {a}, virtual IP {v}")).unwrap_or_else(|| "off".into()), splash);
    let _ = writeln!(f, "[launcher] arguments: {}", args(o).join(" "));
    // what the skirmish was asked to be (no secrets in these), so a bad table can be traced to the page or the game
    for (k, v) in o.env.iter().filter(|(k, _)| k.starts_with("GEN_AUTO_")) {
        let _ = writeln!(f, "[launcher] {k}={v}");
    }
    Some(f)
}

/// What to tell the player when the engine ended soon after it started without success (a crash, a fatal X or Vulkan
/// error): the last lines of its log. `None` for a game that ran a while or ended normally.
pub fn early_death(log: &str, success: bool, ran_secs: u64) -> Option<String> {
    if success || ran_secs > 30 {
        return None;
    }
    let tail: Vec<&str> = log.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let tail = tail[tail.len().saturating_sub(3)..].join(" | ");
    Some(if tail.is_empty() {
        format!("The game closed {ran_secs} s after starting and wrote nothing to engine.log.")
    } else {
        format!("The game closed {ran_secs} s after starting. The end of engine.log: {tail}")
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_editor_gets_the_game_folder_and_the_mod() {
        let env = |c: &Command| c.get_envs().map(|(k, v)| (k.to_string_lossy().into_owned(), v.map(|v| v.to_string_lossy().into_owned()))).collect::<Vec<_>>();
        let e = env(&editor_command(Path::new("/e/WorldBuilderZH.exe"), Path::new("/games/zh"), Some(Path::new("/games/g")), Some("/m/.run"), Some(Path::new("/maps/A/A.map")), None));
        assert_eq!(editor_command(Path::new("/e"), Path::new("/g"), None, None, Some(Path::new("/maps/A/A.map")), None).get_args().collect::<Vec<_>>(), ["/maps/A/A.map"]);
        assert!(e.contains(&("GEN_ZH_PATH".into(), Some("/games/zh".into()))) && e.contains(&("GEN_GENERALS_PATH".into(), Some("/games/g".into()))));
        assert!(e.contains(&("GEN_MOD_DIR".into(), Some("/m/.run".into()))));
        let one = env(&editor_command(Path::new("/e/w.exe"), Path::new("/g"), None, Some("/m/Mod.GIB"), None, None));
        assert!(one.iter().any(|(k, _)| k == "GEN_MOD") && !one.iter().any(|(k, _)| k == "GEN_MOD_DIR" || k == "GEN_GENERALS_PATH"));
    }

    #[test]
    fn under_wine_the_editor_gets_dos_paths() {
        let c = editor_command(Path::new("/e/WorldBuilderZH.exe"), Path::new("/games/zh"), None, Some("/m/.run"), Some(Path::new("/maps/A/A.map")), Some(Path::new("/usr/bin/wine")));
        assert_eq!(c.get_program(), "/usr/bin/wine");
        assert_eq!(c.get_args().collect::<Vec<_>>(), ["/e/WorldBuilderZH.exe", "Z:\\maps\\A\\A.map"]);
        let env: Vec<_> = c.get_envs().map(|(k, v)| (k.to_string_lossy().into_owned(), v.map(|v| v.to_string_lossy().into_owned()))).collect();
        assert!(env.contains(&("GEN_ZH_PATH".into(), Some("Z:\\games\\zh".into()))) && env.contains(&("GEN_MOD_DIR".into(), Some("Z:\\m\\.run".into()))));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_native_editor_gets_plain_paths_and_the_bundled_qt() {
        let t = std::env::temp_dir().join(format!("gen-ned-{}", std::process::id()));
        let dir = t.join("engine/editor");
        std::fs::create_dir_all(dir.join("lib")).unwrap();
        let exe = dir.join("worldbuilderzh");
        let c = editor_command(&exe, Path::new("/games/zh"), Some(Path::new("/games/g")), Some("/m/.run"), Some(Path::new("/maps/A/A.map")), None);
        assert_eq!(c.get_program(), exe.as_os_str());
        assert_eq!(c.get_args().collect::<Vec<_>>(), ["/maps/A/A.map"]);
        assert_eq!(c.get_current_dir(), Some(Path::new("/games/zh")));
        let env: Vec<_> = c.get_envs().map(|(k, v)| (k.to_string_lossy().into_owned(), v.map(|v| v.to_string_lossy().into_owned()))).collect();
        for (k, v) in [("GEN_ZH_PATH", "/games/zh"), ("GEN_GENERALS_PATH", "/games/g"), ("GEN_MOD_DIR", "/m/.run"), ("QT_QPA_PLATFORM", "xcb")] {
            assert!(env.contains(&(k.into(), Some(v.into()))), "{k}");
        }
        let ld = env.iter().find(|(k, _)| k == "LD_LIBRARY_PATH").and_then(|(_, v)| v.clone()).unwrap();
        let lib = dir.join("lib").to_string_lossy().into_owned();
        assert!(ld == lib || ld.starts_with(&format!("{lib}:")));
        assert!(!env.iter().any(|(_, v)| v.as_deref().is_some_and(|v| v.starts_with("Z:"))));
        // no bundled Qt: no LD_LIBRARY_PATH
        std::fs::remove_dir(dir.join("lib")).unwrap();
        let c = editor_command(&exe, Path::new("/g"), None, None, None, None);
        assert!(c.get_envs().any(|(k, _)| k == "QT_QPA_PLATFORM") && !c.get_envs().any(|(k, _)| k == "LD_LIBRARY_PATH"));
        std::fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn the_bundled_qt_comes_first_on_the_library_path() {
        let lib = Path::new("/r/engine/editor/lib");
        assert_eq!(ld_library_path(lib, None), "/r/engine/editor/lib");
        assert_eq!(ld_library_path(lib, Some(std::ffi::OsStr::new(""))), "/r/engine/editor/lib");
        assert_eq!(ld_library_path(lib, Some(std::ffi::OsStr::new("/usr/x"))), "/r/engine/editor/lib:/usr/x");
    }

    #[test]
    fn a_wine_editor_gets_no_qt_environment() {
        let c = editor_command(Path::new("/e/WorldBuilderZH.exe"), Path::new("/g"), None, None, None, Some(Path::new("/usr/bin/wine")));
        assert!(!c.get_envs().any(|(k, _)| k == "QT_QPA_PLATFORM" || k == "LD_LIBRARY_PATH"));
    }

    #[test]
    fn stronger_ai_is_one_to_three() {
        assert_eq!(ai_boost_env(0), None);
        assert_eq!(ai_boost_env(4), None);
        assert_eq!(ai_boost_env(2), Some(("GEN_AI_BOOST".to_string(), "2".to_string())));
    }

    use super::*;

    #[test]
    fn a_table_is_cut_to_the_maps_start_positions() {
        let place = |k: &str| SlotSpec { kind: k.into(), difficulty: None, faction: None, team: None, start: None, color: None };
        let table = || vec![place("player"), place("ai"), place("ai"), place("ai"), place("ai"), place("ai"), place("ai"), place("closed")];
        let mut t = table();
        fit_table(&mut t, Some(4));
        assert_eq!(t.len(), 4);
        let mut t = table();
        fit_table(&mut t, None);
        assert_eq!(t.len(), 8, "unknown map: left alone");
        let mut t = table();
        fit_table(&mut t, Some(0));
        assert_eq!(t.len(), 8, "a solo map has no say");
        let mut t = table();
        fit_table(&mut t, Some(8));
        assert_eq!(t.len(), 8);
    }

    #[test]
    fn skirmish_options_are_checked_before_they_reach_the_game() {
        let have = |n: &str| n == "Tournament Desert";
        let e = skirmish_env(Some("Tournament Desert"), Some(3), Some("brutal"), Some(2), Some(150), None, have).unwrap();
        assert!(e.contains(&("GEN_AUTO_MAP".into(), "Tournament Desert".into())) && e.contains(&("GEN_AUTO_AI".into(), "3".into())) && e.contains(&("GEN_AUTO_DIFF".into(), "brutal".into())) && e.contains(&("GEN_AUTO_START".into(), "2".into())));
        assert!(skirmish_env(None, None, None, None, None, None, have).unwrap().is_empty());
        for bad_map in ["Missing", "../x", "a/b", ""] {
            assert!(skirmish_env(Some(bad_map), None, None, None, None, None, have).is_err(), "{bad_map:?}");
        }
        assert!(skirmish_env(None, Some(0), None, None, None, None, have).is_err() && skirmish_env(None, Some(8), None, None, None, None, have).is_err());
        assert!(skirmish_env(None, None, Some("god mode"), None, None, None, have).is_err());
        assert!(e.contains(&("GEN_GAME_SPEED".into(), "150".into())));
        assert!(skirmish_env(None, None, None, None, Some(100), None, have).unwrap().is_empty(), "normal speed sets nothing");
        assert!(skirmish_env(None, None, None, None, Some(49), None, have).is_err() && skirmish_env(None, None, None, None, Some(201), None, have).is_err());
        let c = skirmish_env(None, None, None, None, None, Some(50_000), have).unwrap();
        assert_eq!(c, vec![("GEN_AUTO_CASH".to_string(), "50000".to_string())]);
        assert!(skirmish_env(None, None, None, None, None, Some(999), have).is_err() && skirmish_env(None, None, None, None, None, Some(1_000_001), have).is_err());
        assert!(skirmish_env(None, None, None, Some(0), None, None, have).is_err() && skirmish_env(None, None, None, Some(9), None, None, have).is_err());
    }

    #[test]
    fn a_whole_skirmish_table_becomes_one_checked_setting() {
        use crate::generals::General;
        let gens = vec![General { id: "FactionAmerica".into(), name: "USA".into() }, General { id: "FactionChinaTankGeneral".into(), name: "Tank".into() }];
        let spec = |kind: &str, d: Option<&str>, f: Option<&str>, team: Option<u32>, start: Option<u32>| SlotSpec { kind: kind.into(), difficulty: d.map(String::from), faction: f.map(String::from), team, start, color: None };
        let table = vec![spec("player", None, Some("FactionAmerica"), Some(0), Some(2)), spec("ai", Some("brutal"), Some("FactionChinaTankGeneral"), Some(1), None), spec("ai", Some("easy"), None, None, Some(4)), spec("closed", None, None, None, None)];
        assert_eq!(skirmish_slots_env(&table, &gens).unwrap(), "player,FactionAmerica,0,2;ai,brutal,FactionChinaTankGeneral,1,0;ai,easy,random,-1,4;closed");
        let bad = |t: Vec<SlotSpec>| skirmish_slots_env(&t, &gens).is_err();
        assert!(bad(vec![spec("player", None, None, None, None)]), "needs an opponent");
        assert!(bad(vec![spec("ai", None, None, None, None), spec("ai", None, None, None, None)]), "you come first");
        assert!(bad(vec![spec("player", None, Some("FactionNope"), None, None), spec("ai", None, None, None, None)]), "a general the game does not have");
        assert!(bad(vec![spec("player", None, None, None, Some(1)), spec("ai", None, None, None, Some(1))]), "one start twice");
        assert!(bad(vec![spec("player", None, None, None, Some(9)), spec("ai", None, None, None, None)]));
        assert!(bad(vec![spec("player", None, None, Some(4), None), spec("ai", None, None, None, None)]));
        assert!(bad(vec![spec("player", None, None, None, None), spec("ai", Some("godlike"), None, None, None)]));
        assert!(bad(vec![spec("player", None, None, None, None), spec("zombie", None, None, None, None), spec("ai", None, None, None, None)]));
        assert!(bad((0..9).map(|i| spec(if i == 0 { "player" } else { "ai" }, None, None, None, None)).collect()), "more than eight places");
        // a colour follows the start, and each is taken once
        let tint = |c, s: SlotSpec| SlotSpec { color: Some(c), ..s };
        assert_eq!(slots_table(&[tint(3, spec("player", None, None, None, None)), tint(0, spec("ai", Some("easy"), None, None, None))], &gens).unwrap(), "player,random,-1,0,3;ai,easy,random,-1,0,0");
        assert!(slots_table(&[tint(3, spec("player", None, None, None, None)), tint(3, spec("ai", Some("easy"), None, None, None))], &gens).is_err());
    }

    #[test]
    fn builds_args_with_mod() {
        let o = LaunchOptions { width: 3840, height: 1600, mod_path: Some("/m/Shockwave".into()), mod_args: vec!["-noshellmap".into()], ..Default::default() };
        assert_eq!(args(&o), ["-win", "-xres", "3840", "-yres", "1600", "-mod", "/m/Shockwave", "-noshellmap", "-nologo"]);
    }

    #[test]
    fn extra_env_is_passed() {
        let o = LaunchOptions { env: vec![("GEN_AUTO_SKIRMISH".into(), "1".into())], ..Default::default() };
        let c = command(Path::new("e"), Path::new("."), &o);
        assert!(c.get_envs().any(|(k, v)| k == "GEN_AUTO_SKIRMISH" && v == Some("1".as_ref())));
    }

    #[test]
    fn external_control_api_is_always_off() {
        let o = LaunchOptions { env: vec![("GEN_API_OFF".into(), "".into())], ..Default::default() };
        let c = command(Path::new("e"), Path::new("."), &o);
        let v: Vec<_> = c.get_envs().filter(|(k, _)| *k == "GEN_API_OFF").collect();
        assert_eq!(v, [("GEN_API_OFF".as_ref(), Some("1".as_ref()))]);
    }

    #[test]
    fn chosen_resolution_is_named_for_the_engine() {
        let o = LaunchOptions { width: 3440, height: 1440, fullscreen: true, ..Default::default() };
        assert_eq!(args(&o)[..5], ["-fullscreen", "-xres", "3440", "-yres", "1440"]);
        let c = command(Path::new("e"), Path::new("."), &o);
        assert!(c.get_envs().any(|(k, v)| k == "GEN_EXTRA_RES" && v == Some("3440x1440".as_ref())));
        // nonsense sizes are not advertised
        let c = command(Path::new("e"), Path::new("."), &LaunchOptions { width: 10, height: 10, ..Default::default() });
        assert!(!c.get_envs().any(|(k, _)| k == "GEN_EXTRA_RES"));
    }

    #[test]
    fn engine_output_goes_to_the_log_with_a_header() {
        let t = std::env::temp_dir().join(format!("gen-log-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let log = t.join("sub").join("engine.log");
        let o = LaunchOptions { width: 1920, height: 1080, relay: Some(("127.0.0.1:5000".into(), "10.77.0.2".into())), log: Some(log.clone()), ..Default::default() };
        let _ = command(Path::new("e"), Path::new("."), &o);
        let text = std::fs::read_to_string(&log).unwrap();
        let mut lines = text.lines();
        assert_eq!(lines.next().unwrap(), "[launcher] 1920x1080 fullscreen=false relay=agent 127.0.0.1:5000, virtual IP 10.77.0.2 splash=retail");
        assert!(lines.next().unwrap().starts_with("[launcher] arguments: -win -xres 1920"));
        // starting again keeps the last run
        let _ = command(Path::new("e"), Path::new("."), &o);
        assert!(log.with_extension("log.1").is_file());
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn sync_logging_adds_the_engine_switches_only_when_asked() {
        let off = args(&LaunchOptions { width: 1, height: 1, ..Default::default() });
        assert!(!off.iter().any(|a| a.contains("CRC")));
        let on = args(&LaunchOptions { width: 1, height: 1, sync_logs: Some("/data/sync logs".into()), ..Default::default() });
        let i = on.iter().position(|a| a == "-SaveDebugCRCPerFrame").unwrap();
        assert_eq!(on[i + 1], "/data/sync logs");
        assert!(on.windows(2).any(|w| w[0] == "-DebugCRCFromFrame" && w[1] == "0"));
        assert!(on.iter().any(|a| a == "-LogObjectCRCs"));
        // module data would change the checksum itself, so one player with sync logs on and one with them off would see a false mismatch
        assert!(!on.iter().any(|a| a == "-CRCLogicModuleData"));
        assert!(on.windows(2).any(|w| w[0] == "-DebugCRCUntilFrame" && w[1] == "1000000"));
        assert!(on.windows(2).any(|w| w[0] == "-NetCRCInterval" && w[1] == "10"));
        assert!(on.windows(2).any(|w| w[0] == "-ReplayCRCInterval" && w[1] == "10"));
        let t = std::env::temp_dir().join(format!("gen-sync-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let dir = t.join("sync logs");
        prepare_sync_logs(&dir).unwrap();
        assert!(dir.is_dir());
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn game_only_starts_on_a_ready_network() {
        use crate::agent::Status;
        assert_eq!(relay_for_launch(None), Ok(None));
        assert_eq!(relay_for_launch(Some(("127.0.0.1:9".into(), Status::Connected([10, 77, 0, 2])))), Ok(Some(("127.0.0.1:9".into(), "10.77.0.2".into()))));
        assert!(relay_for_launch(Some(("x".into(), Status::Connecting))).unwrap_err().contains("Still connecting"));
        assert!(relay_for_launch(Some(("x".into(), Status::Rejected(3)))).unwrap_err().contains("not connected"));
    }

    #[test]
    fn relay_sets_env() {
        let o = LaunchOptions { width: 1, height: 1, relay: Some(("127.0.0.1:5000".into(), "10.77.0.2".into())), ..Default::default() };
        let c = command(Path::new("e"), Path::new("."), &o);
        assert!(c.get_envs().any(|(k, v)| k == "GEN_RELAY" && v == Some("127.0.0.1:5000".as_ref())));
        assert!(c.get_envs().any(|(k, v)| k == "GEN_RELAY_VIP" && v == Some("10.77.0.2".as_ref())));
    }

    #[test]
    fn names_the_zero_hour_folder_and_raises_the_camera_only_when_asked() {
        let c = command(Path::new("e"), Path::new("/games/zh"), &LaunchOptions::default());
        assert!(c.get_envs().any(|(k, v)| k == "GEN_ZH_PATH" && v == Some("/games/zh".as_ref())));
        assert!(!c.get_envs().any(|(k, _)| k == "GEN_MAX_CAMERA_HEIGHT"));
        let c = command(Path::new("e"), Path::new("/games/zh"), &LaunchOptions { raised_camera: true, ..Default::default() });
        assert!(c.get_envs().any(|(k, v)| k == "GEN_MAX_CAMERA_HEIGHT" && v == Some("600".as_ref())));
        assert!(c.get_envs().any(|(k, v)| k == "GEN_CAMERA_PITCH" && v == Some("37".as_ref())));
    }

    #[test]
    fn mod_splash_is_the_mods_bitmap_and_shockwaves_name_when_that_is_what_it_ships() {
        let t = std::env::temp_dir().join(format!("gen-splash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(&t).unwrap();
        assert!(splash_bitmap(&t).is_none(), "no picture means the engine keeps Zero Hour's");
        std::fs::write(t.join("Install_Final_rotr.bmp"), b"BM").unwrap();
        assert_eq!(splash_bitmap(&t).unwrap().file_name().unwrap(), "Install_Final_rotr.bmp");
        std::fs::write(t.join("Install_Final_shw.bmp"), b"BM").unwrap();
        assert_eq!(splash_bitmap(&t).unwrap().file_name().unwrap(), "Install_Final_shw.bmp");
        std::fs::write(t.join("Install_Final.bmp"), b"BM").unwrap();
        assert_eq!(splash_bitmap(&t).unwrap().file_name().unwrap(), "Install_Final.bmp");
        let o = LaunchOptions { mod_path: Some(t.to_string_lossy().into()), ..Default::default() };
        let c = command(Path::new("e"), Path::new("."), &o);
        let expected = t.join("Install_Final.bmp");
        assert!(c.get_envs().any(|(k, v)| k == "GEN_SPLASH" && v == Some(expected.as_os_str())));
        let plain = command(Path::new("e"), Path::new("."), &LaunchOptions::default());
        assert!(!plain.get_envs().any(|(k, _)| k == "GEN_SPLASH"));
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn game_art_prefers_the_mods_picture_and_refuses_anything_but_a_bmp() {
        let t = std::env::temp_dir().join(format!("gen-art-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let (game, modd) = (t.join("game"), t.join("mod"));
        std::fs::create_dir_all(&game).unwrap();
        std::fs::create_dir_all(&modd).unwrap();
        assert!(game_art(&game, &[modd.clone()]).is_none());
        std::fs::write(game.join("Install_Final.bmp"), [b"BM".as_slice(), &[1u8; 100]].concat()).unwrap();
        assert_eq!(game_art(&game, &[]).unwrap()[2], 1);
        std::fs::write(modd.join("Install_Final_shw.bmp"), [b"BM".as_slice(), &[2u8; 100]].concat()).unwrap();
        assert_eq!(game_art(&game, &[modd.clone()]).unwrap()[2], 2, "the mod's picture wins");
        std::fs::write(modd.join("Install_Final_shw.bmp"), [b"PNG".as_slice(), &[2u8; 100]].concat()).unwrap();
        assert_eq!(game_art(&game, &[modd.clone()]).unwrap()[2], 1, "not a BMP: fall back to the game's");
        let _ = std::fs::remove_dir_all(t);
    }

    #[test]
    fn a_game_that_dies_at_start_says_why() {
        let m = early_death("a\n\n[linux] window\nX Error of failed request: BadMatch\n  Major opcode 42\n", false, 2).unwrap();
        assert!(m.contains("2 s") && m.ends_with("[linux] window | X Error of failed request: BadMatch | Major opcode 42"), "{m}");
        assert!(early_death("x", true, 2).is_none(), "a normal exit");
        assert!(early_death("x", false, 600).is_none(), "a long game that crashed is not a failed start");
        assert!(early_death("", false, 1).unwrap().contains("nothing"));
    }
}
