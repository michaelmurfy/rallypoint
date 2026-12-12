//! The games' own music, for the launcher's music player. Nothing is shipped: tracks are read from the player's files.
//!
//! Red Alert 2 lists its themes in `theme.ini` (`ra2.mix/local.mix`) and Yuri's Revenge in `thememd.ini` (`ra2md.mix`):
//! `[Themes]` names sections, each with `Name=` (a string label in `ra2md.csf`/`ra2.csf`, the title the game's own
//! jukebox shows) and `Sound=` (`<Sound>.wav` in `theme.mix` or `thememd.mix`). The tracks are IMA ADPCM WAVs, which
//! no webview plays, so they are decoded to 16-bit PCM here.
use crate::ra2::resolve_file;
use crate::ra2flags::MixFile;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// One playable track. `id` is what the page hands back to fetch the audio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub album: String,
    /// What the track is in the game when the title does not say it (Zero Hour: `USA 6`), else empty.
    pub note: String,
}

// ---------------------------------------------------------------------------------------------
// Generals and Zero Hour
// ---------------------------------------------------------------------------------------------

const MAX_TRACK: u32 = 64 << 20;
/// Files smaller than this are sound clips (a victory or defeat sting, 5 to 15 seconds), not music: left out of the list.
/// shortcut: judged by size (about 30 seconds at the games' 128 kbps), not by decoding the length; upgrade if a mod ships
/// short clips at a high bit rate or long tracks at a very low one.
const MIN_TRACK: u32 = 512 << 10;

// ---------------------------------------------------------------------------------------------
// Linux: GStreamer
// ---------------------------------------------------------------------------------------------

/// WebKitGTK plays audio through GStreamer, and without `autoaudiosink` its web process aborts instead of reporting an
/// error, which takes the whole launcher down (CachyOS without gst-plugins-good). Checked before a track is handed
/// over: `Err` says what to install. `mp3` also needs a decoder (mpg123, or gst-libav's), a WAV `wavparse`.
pub fn playback_check(mp3: bool) -> Result<(), String> {
    if !cfg!(target_os = "linux") {
        return Ok(());
    }
    let mut dirs: Vec<PathBuf> = ["GST_PLUGIN_SYSTEM_PATH_1_0", "GST_PLUGIN_SYSTEM_PATH", "GST_PLUGIN_PATH_1_0", "GST_PLUGIN_PATH"]
        .iter()
        .filter_map(|v| std::env::var_os(v))
        .flat_map(|v| std::env::split_paths(&v).collect::<Vec<_>>())
        .collect();
    dirs.extend(["/usr/lib/gstreamer-1.0", "/usr/lib64/gstreamer-1.0", "/usr/lib/x86_64-linux-gnu/gstreamer-1.0", "/usr/lib/aarch64-linux-gnu/gstreamer-1.0"].map(PathBuf::from));
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".local/share/gstreamer-1.0/plugins"));
    }
    match missing_gst(&dirs, mp3) {
        Some(what) => Err(format!(
            "Music needs GStreamer's {what}, which this system does not have. Install gst-plugins-good (Arch, CachyOS), gstreamer1.0-plugins-good (Debian, Ubuntu) or gstreamer1-plugins-good (Fedora), then try again"
        )),
        None => Ok(()),
    }
}

/// What is missing from the plugin folders `dirs`, or `None`. When no folder has any GStreamer plugin at all, the
/// layout is one we do not know (NixOS, a Flatpak), so nothing is reported.
/// shortcut: looks for the plugin files rather than asking GStreamer; upgrade to `gst-inspect-1.0` if a distro hides them.
fn missing_gst(dirs: &[PathBuf], mp3: bool) -> Option<&'static str> {
    let has = |f: &str| dirs.iter().any(|d| d.join(f).is_file());
    let any = dirs.iter().any(|d| std::fs::read_dir(d).is_ok_and(|mut r| r.any(|e| e.is_ok_and(|e| e.file_name().to_string_lossy().starts_with("libgst")))));
    if !any {
        None
    } else if !has("libgstautodetect.so") {
        Some("audio output (autoaudiosink)")
    } else if mp3 && !has("libgstmpg123.so") && !has("libgstlibav.so") {
        Some("MP3 decoder")
    } else if !mp3 && !has("libgstwavparse.so") {
        Some("WAV reader")
    } else {
        None
    }
}

/// Every MP3 under `Data\Audio\Tracks` in the archives of `dirs` (the original Generals, Zero Hour, then each mod), each
/// folder on its own: a mod that replaces `USA_01` adds its version beside the original instead of hiding it (a track with the
/// same name and size as an earlier folder's is the same file and is listed once). Ids are `<folder>|<archive path>`. Listed with the newest
/// folder first (a mod, then Zero Hour, then Generals), battle themes by faction, then victory and defeat, cinematics
/// and credits; clips under `MIN_TRACK` are not listed. `names` is each mod folder's name in the catalog (the heading of
/// its tracks), else the folder's own name made readable. The game's data has no song titles (`Music.ini` names are `Game_USA_01`, the MP3 tags are empty), so
/// the titles are the soundtrack's (`SOUNDTRACK`), with what each file is for as the note.
pub fn zh_tracks(dirs: &[PathBuf], names: &HashMap<String, String>) -> Result<Vec<Track>, String> {
    let mut found: Vec<(usize, Track)> = Vec::new();
    let mut seen: std::collections::HashSet<(String, u32)> = Default::default();
    let mut dup = Vec::new();
    for (rank, dir) in dirs.iter().enumerate() {
        let album = zh_album(dir, names);
        let folder = folder_name(dir);
        dup.clear();
        for a in crate::generals::archives(dir) {
            let Ok(entries) = crate::generals::list(&a) else { continue };
            for e in entries.into_iter().filter(|e| is_zh_track(&e.name) && e.size >= MIN_TRACK) {
                let file = e.path.rsplit('\\').next().unwrap_or(&e.path);
                let stem = &file[..file.len().saturating_sub(4)];
                if stem.to_ascii_lowercase().starts_with("silence") {
                    continue;
                }
                let id = format!("{folder}|{}", e.name);
                found.retain(|(_, t)| t.id != id);
                if seen.contains(&(e.name.clone(), e.size)) {
                    continue;
                }
                dup.push((e.name.clone(), e.size));
                let (title, note) = match SOUNDTRACK.iter().find(|(f, _)| f.eq_ignore_ascii_case(stem)) {
                    Some((_, t)) => (t.to_string(), zh_title(stem)),
                    None => (zh_title(stem), String::new()),
                };
                found.push((rank, Track { id, title, album: album.clone(), note }));
            }
        }
        seen.extend(dup.drain(..));
    }
    if found.is_empty() {
        return Err("No music found in the game's archives".into());
    }
    found.sort_by(|(ra, a), (rb, b)| rb.cmp(ra).then_with(|| zh_order(&a.id).cmp(&zh_order(&b.id))).then_with(|| a.id.cmp(&b.id)));
    Ok(found.into_iter().map(|(_, t)| t).collect())
}

fn folder_name(dir: &Path) -> String {
    dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The MP3 `id` (`<folder>|<archive path>`, from `zh_tracks`) from that folder.
pub fn zh_audio(dirs: &[PathBuf], id: &str) -> Result<Vec<u8>, String> {
    let (folder, id) = id.split_once('|').ok_or("not a music track")?;
    if !is_zh_track(id) {
        return Err("not a music track".into());
    }
    for dir in dirs.iter().rev().filter(|d| folder_name(d) == folder) {
        for a in crate::generals::archives(dir).into_iter().rev() {
            let Ok(entries) = crate::generals::list(&a) else { continue };
            if let Some(e) = entries.iter().find(|e| e.name == id) {
                return crate::generals::read(&a, e, MAX_TRACK).map_err(|e| e.to_string());
            }
        }
    }
    Err(format!("{id} is not in the game's archives"))
}

/// The titles of the Generals and Zero Hour soundtracks for the in-game themes, by file name.
const SOUNDTRACK: [(&str, &str); 34] = [
    ("USA_01", "Fight For Peace"), ("USA_02", "Enemies Of The Free World"), ("USA_03", "Search And Destroy"),
    ("USA_04", "Preserving Freedom"), ("USA_05", "Makin' A Sweep"), ("USA_06", "Generals Main Theme"),
    ("USA_07", "Commanche Down"), ("USA_08", "In The Field"), ("USA_09", "Rescue Ops"),
    ("USA_10", "Raid In Progress"), ("USA_11", "Zero Hour Main Theme"),
    ("CHI_01", "The Dragon Awakes"), ("CHI_02", "Red Army Rising"), ("CHI_03", "The Middle Kingdom"),
    ("CHI_04", "Don't Stop Until It's Over"), ("CHI_05", "Runaway Train"), ("CHI_06", "Mother Of All Weapons"),
    ("CHI_07", "Firestorm"), ("CHI_08", "Overlord Moving"), ("CHI_09", "Defenders Of Peace"),
    ("CHI_10", "Helix Armada"), ("CHI_11", "The Final Hour"),
    ("GLA_01", "Dawn Of Courage"), ("GLA_02", "One Path To Freedom"), ("GLA_03", "Toxic Treason"),
    ("GLA_04", "The Sacrifice"), ("GLA_05", "Dancing With Snakes"), ("GLA_06", "Glory"),
    ("GLA_07", "Tides Of Wrath"), ("GLA_08", "Our Day Has Come"), ("GLA_09", "Uprising"),
    ("GLA_10", "Resistance"), ("GLA_11", "GLA Anthem"),
    ("ROTR_Credits", "Song of the Plains"), // Rise of the Reds: the title in the file's own tag; its other tags only say "ROTR ECA 5"
];

fn is_zh_track(name: &str) -> bool {
    name.starts_with("data\\audio\\tracks\\") && name.ends_with(".mp3")
}

fn zh_album(dir: &Path, names: &HashMap<String, String>) -> String {
    if dir.join("INIZH.big").is_file() {
        "Zero Hour".into()
    } else if dir.join("INI.big").is_file() {
        "Generals".into()
    } else {
        let folder = folder_name(dir);
        names.get(&folder).cloned().unwrap_or_else(|| pretty(&folder))
    }
}

/// Battle themes (USA, China, GLA, then Rise of the Reds' Russia and ECA), victory and defeat, loading and cinematics,
/// credits, anything else.
fn zh_order(id: &str) -> (u8, u8) {
    let file = id.rsplit('\\').next().unwrap_or(id);
    let stem = file.strip_suffix(".mp3").unwrap_or(file);
    let side = |s: &str| {
        if s.contains("usa") { 0 } else if s.contains("chi") { 1 } else if s.contains("gla") { 2 }
        else if s.starts_with("rus_") { 3 } else if s.starts_with("eu_") { 4 } else { 9 }
    };
    let kind = if stem.contains("credits") { 3 }
        else if stem.starts_with("end_") || stem.ends_with("_victory") || stem.ends_with("_defeat") { 1 }
        else if stem.starts_with("c_") || stem.ends_with("_loading") { 2 }
        else if side(stem) < 9 { 0 } else { 4 };
    (kind, side(stem))
}

/// `usa_01` -> `USA 1`, `chi_10` -> `China 10`, `end_glaf` -> `GLA defeat`, `c_chi01b` -> `China cinematic 1b`,
/// `end_credits` -> `Credits`, Rise of the Reds' `rus_03` -> `Russia 3`, `eu_loading` -> `ECA loading`; any other name
/// is made readable as it is.
fn zh_title(name: &str) -> String {
    let stem = &name.to_ascii_lowercase()[..];
    let side = |s: &str| match s {
        "usa" => Some("USA"),
        "chi" | "china" => Some("China"),
        "gla" => Some("GLA"),
        "rus" => Some("Russia"),
        "eu" => Some("ECA"),
        _ => None,
    };
    let num = |s: &str| s.trim_start_matches('0').to_string();
    if stem == "end_credits" || stem == "rotr_credits" {
        return "Credits".into();
    }
    if stem == "rotr_shell" {
        return "Menu theme".into();
    }
    if let Some(rest) = stem.strip_prefix("end_") {
        let (who, lost) = rest.strip_suffix('f').map_or((rest, false), |r| (r, true));
        if let Some(s) = side(who) {
            return format!("{s} {}", if lost { "defeat" } else { "victory" });
        }
    }
    if let Some(rest) = stem.strip_prefix("c_") {
        let split = rest.find(|c: char| c.is_ascii_digit()).unwrap_or(rest.len());
        let (who, n) = rest.split_at(split);
        let (who, x) = who.strip_suffix('x').map_or((who, ""), |w| (w, "X"));
        if let Some(s) = side(who) {
            return format!("{s} cinematic {x}{}", num(n)).trim_end().to_string();
        }
    }
    if let Some((who, n)) = stem.split_once('_') {
        if let (Some(s), true) = (side(who), !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
            return format!("{s} {}", num(n));
        }
        if let (Some(s), true) = (side(who), ["victory", "defeat", "loading"].contains(&n)) {
            return format!("{s} {n}");
        }
    }
    title_case(&pretty(name))
}

// ---------------------------------------------------------------------------------------------
// Red Alert 2
// ---------------------------------------------------------------------------------------------

/// The theme archives, in the order the game tries them.
const RA2_THEME_MIXES: [&str; 2] = ["thememd.mix", "theme.mix"];

/// Every theme of the install that has real audio, Red Alert 2's first, then Yuri's Revenge's. A sound shared by two
/// entries (the intro reuses Grinder) is listed once.
pub fn ra2_tracks(game_dir: &Path) -> Result<Vec<Track>, String> {
    let names = ra2_strings(game_dir);
    let mut mixes = ra2_theme_mixes(game_dir);
    if mixes.is_empty() {
        return Err("theme.mix is not in the game folder".into());
    }
    let mut out: Vec<Track> = Vec::new();
    let lists = [("Red Alert 2", ra2_ini(game_dir, false)), ("Yuri's Revenge", ra2_ini(game_dir, true))];
    for (album, ini) in lists {
        let Some(ini) = ini else { continue };
        // Jukebox themes first, so a sound the intro or a screen borrows keeps its own title (Grinder, not Intro).
        let mut themes = parse_themes(&ini);
        themes.sort_by_key(|t| !t.3);
        for (section, label, sound, _) in themes {
            let id = sound.to_ascii_lowercase();
            if out.iter().any(|t| t.id == id) || !mixes.iter_mut().any(|m| is_wav(m, &id)) {
                continue;
            }
            out.push(Track { id, title: ra2_title(&names, &section, &label, &sound), album: album.into(), note: String::new() });
        }
    }
    if out.is_empty() {
        return Err("No music found in theme.mix".into());
    }
    Ok(out)
}

/// The track `sound` as a 16-bit PCM WAV file.
pub fn ra2_audio(game_dir: &Path, sound: &str) -> Result<Vec<u8>, String> {
    let file = format!("{}.wav", sound.to_ascii_lowercase());
    for mut m in ra2_theme_mixes(game_dir) {
        if is_wav(&mut m, sound) {
            return wav_to_pcm(&m.read(&file)?);
        }
    }
    Err(format!("{sound} is not in theme.mix"))
}

fn ra2_theme_mixes(game_dir: &Path) -> Vec<MixFile> {
    RA2_THEME_MIXES.iter().filter_map(|n| resolve_file(game_dir, n)).filter_map(|p| MixFile::open(&p).ok()).collect()
}

/// A real RIFF WAVE entry (some installs carry zero-filled placeholders in `thememd.mix`).
fn is_wav(m: &mut MixFile, sound: &str) -> bool {
    m.read_head(&format!("{sound}.wav"), 12).is_ok_and(|h| h.len() == 12 && &h[..4] == b"RIFF" && &h[8..] == b"WAVE")
}

/// `theme.ini` from `ra2.mix/local.mix`, or `thememd.ini` from `ra2md.mix` (top level or `localmd.mix`).
fn ra2_ini(game_dir: &Path, yuri: bool) -> Option<String> {
    let (archive, nested, ini) = if yuri { ("ra2md.mix", "localmd.mix", "thememd.ini") } else { ("ra2.mix", "local.mix", "theme.ini") };
    let mut top = MixFile::open(&resolve_file(game_dir, archive)?).ok()?;
    let bytes = top.read(ini).ok().or_else(|| top.open_nested(nested).ok()?.read(ini).ok())?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Theme titles by lower-cased label: Yuri's Revenge's table first (it has every title), Red Alert 2's for the rest.
fn ra2_strings(game_dir: &Path) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for (archive, csf) in [("language.mix", "ra2.csf"), ("langmd.mix", "ra2md.csf")] {
        let loose = resolve_file(game_dir, csf).and_then(|p| std::fs::read(p).ok());
        let bytes = loose.or_else(|| MixFile::open(&resolve_file(game_dir, archive)?).ok()?.read(csf).ok());
        if let Some(b) = bytes {
            out.extend(crate::generals::parse_csf(&b).into_iter().map(|(k, v)| (k.to_ascii_lowercase(), v)));
        }
    }
    out
}

/// The jukebox title: the `Name=` label, else a label named after the sound or section (the loading screen plays
/// `Jank`), else the section name. The string table calls Hell March 2 just "HM2".
fn ra2_title(names: &HashMap<String, String>, section: &str, label: &str, sound: &str) -> String {
    let found = [label.to_string(), format!("THEME:{sound}"), format!("THEME:{section}")].iter().find_map(|l| names.get(&l.to_ascii_lowercase()).cloned());
    match found {
        Some(t) if t == "HM2" => "Hell March 2".into(),
        Some(t) => t,
        None if section.eq_ignore_ascii_case("score") => "Score Screen".into(),
        None => title_case(&pretty(section)),
    }
}

/// `CREDITS` -> `Credits`, `march` -> `March`; mixed-case words are left alone.
fn title_case(s: &str) -> String {
    s.split(' ').map(|w| if w.len() > 1 && (w.chars().all(|c| !c.is_ascii_lowercase()) || w.chars().all(|c| !c.is_ascii_uppercase())) && w.chars().any(|c| c.is_ascii_alphabetic()) { w[..1].to_ascii_uppercase() + &w[1..].to_ascii_lowercase() } else { w.to_string() }).collect::<Vec<_>>().join(" ")
}

/// `(section, Name label, Sound, Normal)` for each theme listed under `[Themes]` that has a section with a `Sound`.
fn parse_themes(ini: &str) -> Vec<(String, String, String, bool)> {
    let sections = parse_ini(ini);
    let get = |sec: &str, key: &str| sections.get(&sec.to_ascii_lowercase()).and_then(|s| s.iter().find(|(k, _)| k.eq_ignore_ascii_case(key))).map(|(_, v)| v.clone());
    let Some(list) = sections.get("themes") else { return Vec::new() };
    list.iter()
        .filter(|(_, v)| !v.is_empty())
        .filter_map(|(_, sec)| {
            let sound = get(sec, "Sound")?.trim_start_matches(['$', '#']).to_string();
            let normal = !get(sec, "Normal").is_some_and(|v| v.to_ascii_lowercase().starts_with('n'));
            (!sound.is_empty()).then(|| (sec.clone(), get(sec, "Name").unwrap_or_default(), sound, normal))
        })
        .collect()
}

/// Sections (lower-cased names) of `key=value` lines, `;` comments removed, in file order.
fn parse_ini(text: &str) -> HashMap<String, Vec<(String, String)>> {
    let mut out: HashMap<String, Vec<(String, String)>> = HashMap::new();
    let mut cur = String::new();
    for line in text.lines() {
        let line = line.split(';').next().unwrap_or("").trim();
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            cur = name.trim().to_ascii_lowercase();
        } else if let Some((k, v)) = line.split_once('=') {
            out.entry(cur.clone()).or_default().push((k.trim().into(), v.trim().into()));
        }
    }
    out
}

/// A readable name from an internal one: `EagleHunter` -> `Eagle Hunter`, `USA_01` -> `USA 01`.
fn pretty(id: &str) -> String {
    let mut out = String::new();
    let mut prev: Option<char> = None;
    for c in id.chars() {
        let c = if c == '_' || c == '-' { ' ' } else { c };
        if let Some(p) = prev {
            if c.is_ascii_uppercase() && p.is_ascii_lowercase() || c.is_ascii_digit() && p.is_ascii_alphabetic() {
                out.push(' ');
            }
        }
        if !(c == ' ' && out.ends_with(' ')) {
            out.push(c);
        }
        prev = Some(c);
    }
    out.trim().to_string()
}

// ---------------------------------------------------------------------------------------------
// WAV
// ---------------------------------------------------------------------------------------------

/// Westwood's tracks are IMA ADPCM (format 0x11); plain PCM is passed through. Anything else is an error.
fn wav_to_pcm(b: &[u8]) -> Result<Vec<u8>, String> {
    if b.len() < 12 || &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err("not a WAV file".into());
    }
    let (mut fmt, mut data, mut fact) = (None, None, None);
    let mut p = 12;
    while p + 8 <= b.len() {
        let len = u32::from_le_bytes(b[p + 4..p + 8].try_into().unwrap()) as usize;
        let body = &b[p + 8..(p + 8).saturating_add(len).min(b.len())];
        match &b[p..p + 4] {
            b"fmt " => fmt = Some(body),
            b"data" => data = Some(body),
            b"fact" if body.len() >= 4 => fact = Some(u32::from_le_bytes(body[..4].try_into().unwrap()) as usize),
            _ => {}
        }
        p = p + 8 + len + (len & 1);
    }
    let (fmt, data) = (fmt.ok_or("WAV without fmt")?, data.ok_or("WAV without data")?);
    if fmt.len() < 16 {
        return Err("WAV fmt too short".into());
    }
    let u16at = |i: usize| u16::from_le_bytes([fmt[i], fmt[i + 1]]);
    let (tag, channels, rate, align) = (u16at(0), u16at(2), u32::from_le_bytes(fmt[4..8].try_into().unwrap()), u16at(12) as usize);
    if tag == 1 {
        return Ok(b.to_vec());
    }
    if tag != 0x11 || !(1..=2).contains(&channels) || align <= 4 * channels as usize {
        return Err(format!("unsupported WAV format {tag:#x}"));
    }
    let mut pcm = ima_adpcm(data, channels as usize, align);
    if let Some(frames) = fact {
        pcm.truncate(frames * channels as usize);
    }
    Ok(pcm_wav(&pcm, channels, rate))
}

const IMA_STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190,
    209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500,
    20350, 22385, 24623, 27086, 29794, 32767,
];
const IMA_INDEX: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];

/// Microsoft IMA ADPCM blocks: per channel a 4-byte header (first sample, step index), then 4-byte groups of eight
/// nibbles per channel in turn, low nibble first. Returns interleaved samples.
fn ima_adpcm(data: &[u8], ch: usize, align: usize) -> Vec<i16> {
    let per_block = (align - 4 * ch) * 2 / ch + 1;
    let mut out = Vec::with_capacity(data.len() / align * per_block * ch + per_block * ch);
    for block in data.chunks(align) {
        if block.len() < 4 * ch {
            break;
        }
        let mut pred = [0i32; 2];
        let mut idx = [0i32; 2];
        let mut chans: [Vec<i16>; 2] = [Vec::with_capacity(per_block), Vec::with_capacity(per_block)];
        for c in 0..ch {
            pred[c] = i16::from_le_bytes([block[4 * c], block[4 * c + 1]]) as i32;
            idx[c] = (block[4 * c + 2] as i32).clamp(0, 88);
            chans[c].push(pred[c] as i16);
        }
        for (g, group) in block[4 * ch..].as_chunks::<4>().0.iter().enumerate() {
            let c = g % ch;
            for &byte in group {
                for nib in [byte & 15, byte >> 4] {
                    let step = IMA_STEPS[idx[c] as usize];
                    let mut diff = step >> 3;
                    if nib & 1 != 0 { diff += step >> 2; }
                    if nib & 2 != 0 { diff += step >> 1; }
                    if nib & 4 != 0 { diff += step; }
                    pred[c] = if nib & 8 != 0 { pred[c] - diff } else { pred[c] + diff }.clamp(-32768, 32767);
                    idx[c] = (idx[c] + IMA_INDEX[(nib & 7) as usize]).clamp(0, 88);
                    chans[c].push(pred[c] as i16);
                }
            }
        }
        let n = chans[..ch].iter().map(Vec::len).min().unwrap_or(0);
        for i in 0..n {
            for c in chans.iter().take(ch) {
                out.push(c[i]);
            }
        }
    }
    out
}

fn pcm_wav(samples: &[i16], channels: u16, rate: u32) -> Vec<u8> {
    let data_len = samples.len() as u32 * 2;
    let mut w = Vec::with_capacity(44 + data_len as usize);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + data_len).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&channels.to_le_bytes());
    w.extend_from_slice(&rate.to_le_bytes());
    w.extend_from_slice(&(rate * channels as u32 * 2).to_le_bytes());
    w.extend_from_slice(&(channels * 2).to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        w.extend_from_slice(&s.to_le_bytes());
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gst_plugins_are_checked_only_where_gstreamer_lives() {
        let t = std::env::temp_dir().join(format!("rp-gst-{}", std::process::id()));
        std::fs::create_dir_all(&t).unwrap();
        let dirs = vec![t.clone()];
        assert_eq!(missing_gst(&dirs, true), None); // no plugins at all: an unknown layout
        std::fs::write(t.join("libgstpipewire.so"), b"").unwrap();
        assert_eq!(missing_gst(&dirs, true), Some("audio output (autoaudiosink)")); // CachyOS without gst-plugins-good
        std::fs::write(t.join("libgstautodetect.so"), b"").unwrap();
        assert_eq!(missing_gst(&dirs, true), Some("MP3 decoder"));
        assert_eq!(missing_gst(&dirs, false), Some("WAV reader"));
        std::fs::write(t.join("libgstlibav.so"), b"").unwrap();
        std::fs::write(t.join("libgstwavparse.so"), b"").unwrap();
        assert_eq!(missing_gst(&dirs, true), None);
        assert_eq!(missing_gst(&dirs, false), None);
        std::fs::remove_dir_all(&t).ok();
    }

    #[test]
    fn pretty_names() {
        assert_eq!(pretty("EagleHunter"), "Eagle Hunter");
        assert_eq!(pretty("USA_01"), "USA 01");
        assert_eq!(pretty("200Meters"), "200Meters");
        assert_eq!(title_case("CREDITS"), "Credits");
        assert_eq!(title_case("USA 01"), "Usa 01");
    }

    #[test]
    fn zh_titles_say_what_the_file_is() {
        assert_eq!(zh_title("USA_01"), "USA 1");
        assert_eq!(zh_title("chi_10"), "China 10");
        assert_eq!(zh_title("end_glaf"), "GLA defeat");
        assert_eq!(zh_title("end_usa"), "USA victory");
        assert_eq!(zh_title("c_chi01b"), "China cinematic 1b");
        assert_eq!(zh_title("c_chix01"), "China cinematic X1");
        assert_eq!(zh_title("end_credits"), "Credits");
        assert_eq!(zh_title("hell_march"), "Hell March");
        assert_eq!(zh_title("EU_05"), "ECA 5");
        assert_eq!(zh_title("RUS_10"), "Russia 10");
        assert_eq!(zh_title("RUS_Loading"), "Russia loading");
        assert_eq!(zh_title("EU_Victory"), "ECA victory");
        assert_eq!(zh_title("ROTR_Shell"), "Menu theme");
        assert_eq!(zh_title("ROTR_Credits"), "Credits");
    }

    #[test]
    fn a_mods_tracks_get_its_catalog_name_and_leave_out_the_clips() {
        let t = std::env::temp_dir().join(format!("rp-music-rotr-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let m = t.join("RiseOfTheReds");
        std::fs::create_dir_all(&m).unwrap();
        let song = vec![1u8; MIN_TRACK as usize];
        let rows: Vec<(&str, &[u8])> = vec![
            ("Data\\Audio\\Tracks\\EU_Victory.mp3", &song[..80_000]), ("Data\\Audio\\Tracks\\EU_Defeat.mp3", &song[..200_000]),
            ("Data\\Audio\\Tracks\\EU_05.mp3", &song), ("Data\\Audio\\Tracks\\RUS_Loading.mp3", &song), ("Data\\Audio\\Tracks\\RUS_02.mp3", &song),
            ("Data\\Audio\\Tracks\\ROTR_Credits.mp3", &song), ("Data\\Audio\\Tracks\\ROTR_Shell.mp3", &song),
        ];
        std::fs::write(m.join("!Rotr_Music.gib"), crate::generals::test_big(&rows)).unwrap();
        let names = HashMap::from([("RiseOfTheReds".to_string(), "Rise of the Reds".to_string())]);
        let got: Vec<(String, String)> = zh_tracks(&[m.clone()], &names).unwrap().into_iter().map(|t| (t.album, t.title)).collect();
        let want = ["Russia 2", "ECA 5", "Russia loading", "Song of the Plains", "Menu theme"];
        assert_eq!(got.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>(), want, "battle themes, then loading, credits, the rest; no victory or defeat clips");
        assert!(got.iter().all(|(a, _)| a == "Rise of the Reds"));
        let plain: Vec<String> = zh_tracks(&[m], &HashMap::new()).unwrap().into_iter().map(|t| t.album).collect();
        assert_eq!(plain[0], "Rise Of The Reds", "a folder that is not in the catalog is made readable");
        std::fs::remove_dir_all(&t).ok();
    }

    #[test]
    fn zh_tracks_layer_like_the_game() {
        let t = std::env::temp_dir().join(format!("rp-music-{}", std::process::id()));
        let (g, z) = (t.join("g"), t.join("z"));
        for (d, ini) in [(&g, "INI.big"), (&z, "INIZH.big")] {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join(ini), crate::generals::test_big(&[])).unwrap();
        }
        let song = |tag: &[u8]| [tag, &vec![0u8; MIN_TRACK as usize][..]].concat();
        let (old, credits, silence, new, gla) = (song(b"old"), song(b"c"), song(b"s"), song(b"newer"), song(b"g"));
        std::fs::write(g.join("Music.big"), crate::generals::test_big(&[("Data\\Audio\\Tracks\\USA_01.mp3", &old), ("Data\\Audio\\Tracks\\End_Credits.mp3", &credits), ("Data\\Audio\\Tracks\\Silence60.mp3", &silence), ("Data\\Audio\\Tracks\\End_USA.mp3", b"clip")])).unwrap();
        std::fs::write(z.join("MusicZH.big"), crate::generals::test_big(&[("Data\\Audio\\Tracks\\USA_01.mp3", &new), ("Data\\Audio\\Tracks\\GLA_10.mp3", &gla)])).unwrap();
        let dirs = vec![g, z];
        let tracks = zh_tracks(&dirs, &HashMap::new()).unwrap();
        let got: Vec<(&str, &str, &str)> = tracks.iter().map(|t| (t.album.as_str(), t.title.as_str(), t.note.as_str())).collect();
        assert_eq!(got, vec![("Zero Hour", "Fight For Peace", "USA 1"), ("Zero Hour", "Resistance", "GLA 10"), ("Generals", "Fight For Peace", "USA 1"), ("Generals", "Credits", "")]);
        // a replaced track keeps both versions, each read from its own folder
        assert!(zh_audio(&dirs, &tracks[0].id).unwrap().starts_with(b"newer"));
        assert!(zh_audio(&dirs, &tracks[2].id).unwrap().starts_with(b"old"));
        assert!(zh_audio(&dirs, "z|data\\ini\\music.ini").is_err());
        assert!(zh_audio(&dirs, "data\\audio\\tracks\\usa_01.mp3").is_err());
        std::fs::remove_dir_all(&t).ok();
    }

    #[test]
    fn themes_skip_commented_and_soundless_entries() {
        let ini = "[Themes]\n1=INTRO\n2=;Grinder\n3=Power\n4=Ghost\n[INTRO]\nName=THEME:Intro\nSound=Drok\nNormal=no\n[Power]\nName=THEME:Power ; c\nSound=$Power\n";
        assert_eq!(parse_themes(ini), vec![("INTRO".into(), "THEME:Intro".into(), "Drok".into(), false), ("Power".into(), "THEME:Power".into(), "Power".into(), true)]);
    }

    /// One stereo block: headers (100, idx 0) and (-100, idx 0), then nibble 0x7 for left (+) and 0xF for right (-).
    #[test]
    fn ima_adpcm_decodes_a_block() {
        let mut wav = Vec::new();
        let mut fmt = vec![0x11, 0, 2, 0];
        fmt.extend_from_slice(&22050u32.to_le_bytes());
        fmt.extend_from_slice(&0u32.to_le_bytes());
        fmt.extend_from_slice(&[16, 0, 4, 0]); // block align 16, 4 bits
        let mut data = vec![100, 0, 0, 0, 0x9c, 0xff, 0, 0];
        data.extend_from_slice(&[0x77; 4]);
        data.extend_from_slice(&[0xff; 4]);
        for (tag, body) in [(b"fmt ", &fmt), (b"data", &data)] {
            wav.extend_from_slice(tag);
            wav.extend_from_slice(&(body.len() as u32).to_le_bytes());
            wav.extend_from_slice(body);
        }
        let riff = [b"RIFF".as_slice(), &(4 + wav.len() as u32).to_le_bytes(), b"WAVE", &wav].concat();
        let out = wav_to_pcm(&riff).unwrap();
        let s: Vec<i16> = out[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
        assert_eq!(s.len(), 9 * 2); // 1 header + 8 nibbles per channel
        assert_eq!(&s[..4], &[100, -100, 100 + 7 + 3 + 1, -100 - 7 - 3 - 1]); // step 7: 7/8 + 7/4 + 7/2 + 7 -> 0+1+3+7
        assert!(s.chunks(2).all(|p| p[0] == -p[1]));
    }

    /// Needs a real install: `ZH_MUSIC_DIRS=/path/Generals:/path/ZeroHour cargo test -p generals-core music -- --nocapture`.
    #[test]
    fn real_zh_music() {
        let Ok(dirs) = std::env::var("ZH_MUSIC_DIRS") else { return };
        let dirs: Vec<PathBuf> = dirs.split(':').map(PathBuf::from).collect();
        let tracks = zh_tracks(&dirs, &HashMap::new()).unwrap();
        for t in &tracks {
            println!("{:>10} {:<36} {:<28} {}", t.album, t.id, t.title, t.note);
        }
        let mp3 = zh_audio(&dirs, &tracks[0].id).unwrap();
        assert!(mp3.starts_with(b"ID3") || mp3[0] == 0xff);
    }

    /// Needs a real install: `RA2_INSTALL_DIR=/path/to/RA2 cargo test -p generals-core music -- --nocapture`.
    #[test]
    fn real_ra2_music() {
        let Ok(dir) = std::env::var("RA2_INSTALL_DIR") else { return };
        let dir = Path::new(&dir);
        let tracks = ra2_tracks(dir).unwrap();
        for t in &tracks {
            println!("{:>15} {:<16} {}", t.album, t.id, t.title);
        }
        assert!(tracks.iter().any(|t| t.title == "Hell March 2"));
        let wav = ra2_audio(dir, &tracks[0].id).unwrap();
        assert_eq!(u16::from_le_bytes([wav[20], wav[21]]), 1);
        assert!(wav.len() > 1_000_000);
    }
}
