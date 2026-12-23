//! Red Alert 2 / Yuri's Revenge: find the player's own copy. Rallypoint's RA2 engine reads its data from there, and it
//! needs Yuri's Revenge (`ra2.mix`, `ra2md.mix`, `language.mix`, `multimd.mix`); nothing of EA's is shipped.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const STEAM_APP: u32 = crate::assets::RA2_APP;

/// The archives the engine loads. `ra2md.mix` and `multimd.mix` are Yuri's Revenge's. The engine also reads its data
/// tables out of `gamemd.exe`, which has to be one of the builds in `ra2exe`.
pub const DATA_FILES: [&str; 4] = ["ra2.mix", "ra2md.mix", "language.mix", "multimd.mix"];

/// Window sizes listed in the engine Options combobox (`main.cpp`).
pub const WINDOW_PRESETS: &[(u32, u32)] =
    &[(640, 480), (800, 600), (1024, 768), (1280, 720), (1600, 900), (1920, 1080)];

/// The native port's per-run Enhancements settings, `key=value,key=value` (`ra2/native/platform/sdl/enhancements.cpp`).
pub const ENHANCEMENTS_ENV: &str = "RA2_NATIVE_ENHANCEMENTS";

/// Environment variable for the presentation settings, `Key=value;Key=value`. Kept for the native port's graphics lane.
pub const GFX_ENV: &str = "RA2_GFX";

/// Values the launcher may store for `ui_scale` (0 = Automatic: nothing is sent and the engine goes by the screen height, patch 0125).
pub const UI_SCALE_CHOICES: &[u32] = &[1, 2, 3];
/// Values for `world_zoom` in percent (0 = Automatic, as above; 100 = the screen's own pixels, however small they are).
pub const WORLD_ZOOM_CHOICES: &[u32] = &[100, 150, 200];

/// Checks width/height (0×0 = the display's own size, resolved by the engine to its native pixels),
/// the interface size and the world zoom. A half-set size is refused: the engine reads both or neither.
pub fn validate_display(width: u32, height: u32, ui_scale: u32, world_zoom: u32) -> Result<(), String> {
    if width > 16_384 || height > 16_384 {
        return Err("That resolution is too large".into());
    }
    if (width == 0) != (height == 0) {
        return Err("Set both the width and the height, or neither for the display's own size".into());
    }
    if width > 0 && height > 0 && (width < 640 || height < 480) {
        return Err("Resolution must be at least 640×480".into());
    }
    if ui_scale != 0 && !UI_SCALE_CHOICES.contains(&ui_scale) {
        return Err("Unknown interface size".into());
    }
    if world_zoom != 0 && !WORLD_ZOOM_CHOICES.contains(&world_zoom) {
        return Err("Unknown world zoom".into());
    }
    Ok(())
}

/// Picture settings (Settings > Graphics). The defaults, empty strings and zeros, are the picture of
/// builds before these settings existed, and send nothing to the engine.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ra2Gfx {
    /// "", "nearest", "integer", "bilinear" or "sharp": how the finished picture reaches the window.
    pub scale: String,
    /// 0..2: a soft copy over the nearest/integer picture.
    pub smooth: u8,
    /// 0..2: glow on very bright things (lasers, superweapons).
    pub bloom: u8,
    /// 0..2: darker corners.
    pub vignette: u8,
    /// "", "warm", "cool" or "vivid".
    pub grade: String,
    /// 0, 2 or 3: vehicles, aircraft and voxel turrets at that many times the detail. Costs processor time per unit.
    pub hd_vehicles: u8,
    /// The mouse wheel or a trackpad pinch zooms the map in play.
    pub wheel_zoom: bool,
}

impl Ra2Gfx {
    pub fn validate(&self) -> Result<(), String> {
        let ok = |v: &str, allowed: &[&str]| v.is_empty() || allowed.contains(&v);
        if !ok(&self.scale, &["nearest", "integer", "bilinear", "sharp"])
            || !ok(&self.grade, &["warm", "cool", "vivid"])
            || self.smooth > 2
            || self.bloom > 2
            || self.vignette > 2
            || ![0, 2, 3].contains(&self.hd_vehicles)
        {
            return Err("Unknown graphics setting".into());
        }
        Ok(())
    }

    /// The value for `RA2_GFX`, or `None` when everything is at its default.
    pub fn env_value(&self) -> Option<String> {
        let mut v: Vec<String> = Vec::new();
        if !self.scale.is_empty() {
            v.push(format!("Scale={}", self.scale));
        }
        if self.smooth > 0 {
            v.push(format!("Smooth={}", self.smooth));
        }
        if self.bloom > 0 {
            v.push(format!("Bloom={}", self.bloom));
        }
        if self.vignette > 0 {
            v.push(format!("Vignette={}", self.vignette));
        }
        if !self.grade.is_empty() {
            v.push(format!("Grade={}", self.grade));
        }
        (!v.is_empty()).then(|| v.join(";"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Ra2Install {
    pub dir: PathBuf,
}

/// A file in `dir` whatever the case of its name (Steam on Linux keeps `RA2MD.MIX` as it was shipped).
fn has_file(dir: &Path, name: &str) -> bool {
    resolve_file(dir, name).is_some()
}

/// The path of `name` in `dir` whatever the case of its spelling, or `None` if it is missing.
pub fn resolve_file(dir: &Path, name: &str) -> Option<PathBuf> {
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| p.is_file() && p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(name)))
}

/// `<app data>/GeneralsZH/ra2/maps-cache`: plain INI maps written by the engine's `--extract-maps`.
pub fn maps_cache_dir(app_data: &Path) -> PathBuf {
    app_data.join("ra2").join("maps-cache")
}

/// A folder with all of `DATA_FILES` and a `gamemd.exe` the engine can read.
pub fn check_dir(path: &Path) -> Result<Ra2Install, String> {
    let i = check_data(path)?;
    crate::ra2exe::check(path)?;
    Ok(i)
}

/// A folder with all of `DATA_FILES` (a finished Steam download: the exe is checked when the player picks the folder).
pub fn check_data(path: &Path) -> Result<Ra2Install, String> {
    let missing: Vec<&str> = DATA_FILES.iter().copied().filter(|f| !has_file(path, f)).collect();
    match missing.as_slice() {
        [] => Ok(Ra2Install { dir: path.to_path_buf() }),
        m if m.len() < DATA_FILES.len() && has_file(path, "ra2.mix") => Err(format!("That Red Alert 2 has no Yuri's Revenge ({} missing)", m.join(", "))),
        _ => Err("That folder has no Red Alert 2 and Yuri's Revenge (ra2md.mix)".into()),
    }
}

fn subdirs(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(p).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
    v.sort();
    v
}

/// `dir` itself or the first folder one level below it that is an install.
pub fn find_under(dir: &Path) -> Option<Ra2Install> {
    std::iter::once(dir.to_path_buf()).chain(subdirs(dir)).find_map(|d| check_dir(&d).ok())
}

/// Like `find_under`, data files only.
pub fn find_data_under(dir: &Path) -> Option<Ra2Install> {
    std::iter::once(dir.to_path_buf()).chain(subdirs(dir)).find_map(|d| check_data(&d).ok())
}

/// Installs in Steam libraries and the usual EA app / Origin folders (also inside the default Wine prefix).
pub fn detect() -> Vec<Ra2Install> {
    let mut roots: Vec<PathBuf> = vec![];
    for s in crate::steam::steam_roots() {
        for lib in crate::steam::library_dirs(&s) {
            roots.extend(subdirs(&lib.join("steamapps/common")));
        }
    }
    let mut program_files: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(std::env::var_os).map(PathBuf::from).collect();
    if let Some(h) = std::env::var_os("HOME").filter(|_| !cfg!(windows)) {
        let c = PathBuf::from(h).join(".wine/drive_c");
        program_files.extend([c.join("Program Files"), c.join("Program Files (x86)")]);
    }
    for pf in program_files {
        for vendor in ["EA Games", "Origin Games"] {
            roots.push(pf.join(vendor).join("Command and Conquer Red Alert II"));
            roots.push(pf.join(vendor).join("Command & Conquer The Ultimate Collection").join("Command and Conquer Red Alert II"));
        }
    }
    let mut out: Vec<Ra2Install> = vec![];
    for i in roots.iter().filter_map(|r| find_under(r)) {
        if !out.contains(&i) {
            out.push(i);
        }
    }
    out
}

/// The player's Red Alert 2 settings, kept in the launcher config.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ra2Config {
    /// Empty: whatever `detect` (or the Steam download) finds.
    pub game_dir: String,
    /// 0: the screen's own size.
    pub width: u32,
    pub height: u32,
    pub windowed: bool,
    /// Interface size (`uisize`): 1 Small, 2 Medium (1.5x), 3 Large (2x); 0 = the engine's own.
    #[serde(default)]
    pub ui_scale: u32,
    /// World zoom in percent (`mapzoom`, 150 or 200); 0 = the map at the screen's own pixels.
    #[serde(default)]
    pub world_zoom: u32,
    /// Picture settings for `RA2_GFX` (the native port's graphics lane reads it).
    #[serde(default)]
    pub gfx: Ra2Gfx,
    /// Game sound on. Off starts the engine with `--no-audio`.
    pub sound: bool,
    /// Country 0..9 (America .. Russia, then Yuri: `ra2launch::SIDES`), -1 random.
    pub side: i32,
    /// Colour 0..7, -1 any free one.
    pub color: i32,
    /// The Red Alert 2 first-run wizard has been completed (or skipped). Separate from Generals' `setup_done`.
    #[serde(default)]
    pub setup_done: bool,
}

impl Default for Ra2Config {
    fn default() -> Self {
        Ra2Config { game_dir: String::new(), width: 0, height: 0, windowed: false, ui_scale: 0, world_zoom: 0, gfx: Ra2Gfx::default(), sound: true, side: -1, color: -1, setup_done: false }
    }
}

/// The game's own picture for the Play page, as the bytes of a BMP. Red Alert 2 ships `launchermd.bmp` (the
/// Yuri's Revenge logo) and `LAUNCHER.BMP` (the base Red Alert 2 logo) as loose files in the game folder, so
/// we read those directly (nothing of EA's is shipped with Rallypoint).
pub fn game_art(game_dir: &Path) -> Option<Vec<u8>> {
    let bmp = |path: &Path| -> Option<Vec<u8>> {
        let meta = std::fs::metadata(path).ok()?;
        if !meta.is_file() || meta.len() < 64 || meta.len() > 6 * 1024 * 1024 {
            return None;
        }
        let bytes = std::fs::read(path).ok()?;
        bytes.starts_with(b"BM").then_some(bytes)
    };
    // Case-insensitive lookup for the two logo files.
    let find = |needle: &str| -> Option<PathBuf> {
        std::fs::read_dir(game_dir).ok()?.flatten().map(|e| e.path()).find(|p| {
            p.is_file() && p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(needle))
        })
    };
    for name in ["launchermd.bmp", "LAUNCHER.BMP"] {
        if let Some(path) = find(name) {
            if let Some(b) = bmp(&path) {
                return Some(b);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn graphics_defaults_send_nothing_and_choices_become_one_variable() {
        assert_eq!(Ra2Gfx::default().env_value(), None);
        assert!(Ra2Gfx::default().validate().is_ok());
        let g = Ra2Gfx {
            scale: "sharp".into(),
            smooth: 0,
            bloom: 1,
            vignette: 2,
            grade: "warm".into(),
            hd_vehicles: 2,
            wheel_zoom: true,
        };
        assert!(g.validate().is_ok());
        assert_eq!(
            g.env_value().as_deref(),
            Some("Scale=sharp;Bloom=1;Vignette=2;Grade=warm")
        );
        assert!(Ra2Gfx { scale: "x;Bloom=2".into(), ..Default::default() }.validate().is_err());
        assert!(Ra2Gfx { bloom: 3, ..Default::default() }.validate().is_err());
        assert!(Ra2Gfx { hd_vehicles: 1, ..Default::default() }.validate().is_err());
        // settings of the engine before this one are dropped, not an error
        let old: Ra2Config = serde_json::from_str("{\"gfx\":{\"bloom\":1,\"sprites\":\"off\",\"zoom_smooth\":true,\"zoom_wide\":true}}").unwrap();
        assert_eq!(old.gfx, Ra2Gfx { bloom: 1, ..Default::default() });
        // an old config file without the field loads as the defaults
        let c: Ra2Config = serde_json::from_str("{\"windowed\":true}").unwrap();
        assert_eq!(c.gfx, Ra2Gfx::default());
    }

    use super::*;

    fn touch(p: &Path) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "x").unwrap();
    }

    #[test]
    fn needs_yuris_revenge_data_whatever_the_case_of_the_names() {
        let t = std::env::temp_dir().join(format!("gen-ra2-detect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(&t).unwrap();
        assert!(check_dir(&t).unwrap_err().contains("no Red Alert 2"));
        touch(&t.join("RA2/RA2.MIX"));
        touch(&t.join("RA2/Language.mix"));
        assert!(check_dir(&t.join("RA2")).unwrap_err().contains("no Yuri's Revenge"), "Red Alert 2 alone is not enough");
        assert_eq!(find_under(&t), None);
        for f in ["RA2.MIX", "RA2MD.MIX", "LANGUAGE.MIX", "multimd.mix"] {
            touch(&t.join("YR").join(f));
        }
        assert!(check_dir(&t.join("YR")).unwrap_err().contains("gamemd.exe"), "the engine reads its tables from the exe");
        assert_eq!(find_under(&t), None);
        std::fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn settings_fill_in_what_an_older_file_lacks() {
        let c: Ra2Config = serde_json::from_str(r#"{"windowed":true,"renderer":"gdi"}"#).unwrap();
        assert_eq!(c, Ra2Config { windowed: true, ..Default::default() });
        assert_eq!((c.side, c.color, c.setup_done, c.ui_scale, c.sound), (-1, -1, false, 0, true));
    }

    #[test]
    fn display_limits() {
        assert!(validate_display(0, 0, 0, 0).is_ok());
        assert!(validate_display(1920, 1080, 2, 150).is_ok());
        assert!(validate_display(100, 100, 0, 0).is_err());
        assert!(validate_display(0, 0, 4, 0).is_err());
        assert!(validate_display(0, 0, 0, 175).is_err());
        assert!(validate_display(1920, 0, 0, 0).unwrap_err().contains("both the width and the height"));
        assert!(validate_display(0, 1080, 0, 0).is_err(), "a half-set size would silently become the display's own");
    }
}
