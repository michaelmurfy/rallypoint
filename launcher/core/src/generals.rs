//! The generals a game offers: read from the game's own data, so a mod that adds or renames generals shows its own.
//!
//! The data lives in `.big` archives (EA's simple archive format): `Data\INI\PlayerTemplate.ini` lists the factions, and
//! `Data\English\generals.csf` holds their names. A mod's archives take priority over the base game's, as in the game.
//! Mods often ship their text as `Data\Generals.str` instead (Shockwave, Chaos): the game prefers that file, so we do too.
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const MAX_ENTRIES: u32 = 400_000;
const MAX_INI: u32 = 8 << 20;
const MAX_CSF: u32 = 64 << 20;

/// One entry of a `.big` archive, found by lower-cased path with backslashes.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    /// The path as stored in the archive (original case, backslashes), for showing names.
    pub path: String,
    pub offset: u32,
    pub size: u32,
}

/// The entries of a `.big`/`.gib` archive. Header: `BIGF`, archive size (little endian), then big-endian entry count and
/// header size, then per entry a big-endian offset and size and a zero-terminated name.
pub fn list(path: &Path) -> std::io::Result<Vec<Entry>> {
    let mut f = std::fs::File::open(path)?;
    let mut head = [0u8; 16];
    f.read_exact(&mut head)?;
    if &head[..4] != b"BIGF" {
        return Err(std::io::Error::other("not a BIG archive"));
    }
    let count = u32::from_be_bytes(head[8..12].try_into().unwrap());
    let header_size = u32::from_be_bytes(head[12..16].try_into().unwrap());
    if count > MAX_ENTRIES || header_size < 16 || header_size > 64 << 20 {
        return Err(std::io::Error::other("unreasonable BIG header"));
    }
    let mut table = vec![0u8; (header_size - 16) as usize];
    f.read_exact(&mut table)?;
    let (mut pos, mut out) = (0usize, Vec::with_capacity(count as usize));
    for _ in 0..count {
        if pos + 9 > table.len() {
            break;
        }
        let offset = u32::from_be_bytes(table[pos..pos + 4].try_into().unwrap());
        let size = u32::from_be_bytes(table[pos + 4..pos + 8].try_into().unwrap());
        pos += 8;
        let Some(end) = table[pos..].iter().position(|&b| b == 0) else { break };
        let path = String::from_utf8_lossy(&table[pos..pos + end]).replace('/', "\\");
        out.push(Entry { name: path.to_ascii_lowercase(), path, offset, size });
        pos += end + 1;
    }
    Ok(out)
}

pub fn read(path: &Path, e: &Entry, max: u32) -> std::io::Result<Vec<u8>> {
    if e.size > max {
        return Err(std::io::Error::other("entry too large"));
    }
    let mut f = std::fs::File::open(path)?;
    f.seek(SeekFrom::Start(e.offset as u64))?;
    let mut buf = vec![0u8; e.size as usize];
    f.read_exact(&mut buf)?;
    Ok(buf)
}

pub(crate) fn archives(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("big") || x.eq_ignore_ascii_case("gib")))
        .collect();
    v.sort();
    v
}

/// A picture for the mod in `dir` from its archives: the best of its menu backdrop, title and logo screens (`.tga`, in
/// `Art\Textures`), as the bytes of the file. For mods that ship no loose loading picture (Chaos, Cold War Crisis).
pub fn menu_art(dir: &Path) -> Option<Vec<u8>> {
    best_texture(dir, |f| [("titlescreen", 0), ("mainmenubackdrop", 1), ("logoscreen", 2)].iter().find(|(k, _)| f.contains(k)).map(|(_, r)| *r))
}

/// The title painting a mod shows while it loads (`SWLoadPageUserInterface_002` in Shockwave, `RotrLoadPage...` in Rise of
/// the Reds). The exact ending matters: Chaos has one called `_0022`, upside down.
pub fn load_page(dir: &Path) -> Option<Vec<u8>> {
    best_texture(dir, |f| f.ends_with("loadpageuserinterface_002.tga").then_some(0))
}

/// The `.tga` in `Art\Textures` whose name `rank` puts lowest, as the bytes of the file.
fn best_texture(dir: &Path, rank: impl Fn(&str) -> Option<u32>) -> Option<Vec<u8>> {
    let rank = |n: &str| n.strip_prefix("art\\textures\\").filter(|n| n.ends_with(".tga")).and_then(|n| rank(n.rsplit('\\').next().unwrap_or(n)));
    let mut best: Option<(u32, PathBuf, Entry)> = None;
    for a in archives(dir) {
        let Ok(entries) = list(&a) else { continue };
        for e in entries {
            if let Some(r) = rank(&e.name) {
                if e.size > 64 && e.size <= 8 << 20 && best.as_ref().is_none_or(|(br, _, _)| r < *br) {
                    best = Some((r, a.clone(), e));
                }
            }
        }
    }
    let (_, a, e) = best?;
    read(&a, &e, 8 << 20).ok()
}

/// The file `name` as the game would find it: the last layer (highest priority) that has it, the base game last.
pub(crate) fn find(name: &str, base: &Path, layers: &[PathBuf], max: u32) -> Option<Vec<u8>> {
    for dir in layers.iter().rev().chain(std::iter::once(&base.to_path_buf())) {
        for a in archives(dir) {
            if let Ok(entries) = list(&a) {
                if let Some(e) = entries.iter().find(|e| e.name == name) {
                    if let Ok(b) = read(&a, e, max) {
                        return Some(b);
                    }
                }
            }
        }
    }
    None
}

/// Labels of a `.csf` string table (written as ` FSC`, then version, label and string counts and two more words, then ` LBL`
/// blocks of ` RTS`/`WRTS` strings stored as UTF-16 with every bit inverted: the four-letter tags are stored reversed). Only the first string of each label is kept.
pub fn parse_csf(b: &[u8]) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    let u32at = |p: usize| b.get(p..p + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    if b.get(..4) != Some(b" FSC") {
        return out;
    }
    let Some(labels) = u32at(8) else { return out };
    let mut p = 24;
    for _ in 0..labels {
        if b.get(p..p + 4) != Some(b" LBL") {
            break;
        }
        let (Some(n), Some(len)) = (u32at(p + 4), u32at(p + 8)) else { break };
        p += 12;
        let Some(name) = b.get(p..p + len as usize) else { break };
        let name = String::from_utf8_lossy(name).into_owned();
        p += len as usize;
        let mut first: Option<String> = None;
        for _ in 0..n {
            let kind = b.get(p..p + 4).map(|k| k.to_vec());
            let Some(chars) = u32at(p + 4) else { return out };
            p += 8;
            let Some(raw) = b.get(p..p + chars as usize * 2) else { return out };
            p += chars as usize * 2;
            if first.is_none() {
                let units: Vec<u16> = raw.chunks(2).map(|c| !u16::from_le_bytes([c[0], c[1]])).collect();
                first = Some(String::from_utf16_lossy(&units));
            }
            if kind.as_deref() == Some(b"WRTS") {
                let Some(extra) = u32at(p) else { return out };
                p += 4 + extra as usize;
            }
        }
        if let Some(s) = first {
            out.insert(name, s);
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct General {
    /// The game's internal name (`FactionAmericaLaserGeneral`), what the game is told.
    pub id: String,
    /// What the game calls it on screen (`Laser General Alexis Alexander`).
    pub name: String,
}

/// `PlayerTemplate` blocks that can be chosen in a skirmish (`PlayableSide = Yes`, and not the Boss General, which the
/// game keeps out of its own lists), with the label of their display name.
pub fn parse_templates(ini: &str) -> Vec<(String, Option<String>)> {
    let mut out = vec![];
    let mut current: Option<(String, bool, Option<String>, bool)> = None; // name, playable, label, is the Boss
    for line in ini.lines() {
        let l = line.split(';').next().unwrap_or("").trim();
        if let Some(rest) = l.strip_prefix("PlayerTemplate") {
            if rest.starts_with(char::is_whitespace) {
                current = Some((rest.trim().to_string(), false, None, false));
                continue;
            }
        }
        if l.eq_ignore_ascii_case("End") {
            if let Some((name, playable, label, boss)) = current.take() {
                if playable && !boss {
                    out.push((name, label));
                }
            }
            continue;
        }
        if let (Some(c), Some((k, v))) = (current.as_mut(), l.split_once('=')) {
            let (k, v) = (k.trim(), v.trim());
            if k.eq_ignore_ascii_case("PlayableSide") {
                c.1 = v.eq_ignore_ascii_case("yes");
            } else if k.eq_ignore_ascii_case("Side") {
                c.3 = v.eq_ignore_ascii_case("boss");
            } else if k.eq_ignore_ascii_case("DisplayName") {
                c.2 = Some(v.to_string());
            }
        }
    }
    out
}

/// `FactionAmericaLaserGeneral` -> `America Laser General`, for a general whose name the game's text does not have.
fn plain_name(id: &str) -> String {
    let s = id.strip_prefix("Faction").unwrap_or(id);
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && c.is_uppercase() && !s.chars().nth(i - 1).is_some_and(|p| p.is_uppercase()) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// Labels of a `Generals.str` text table: a label on its own line, the text in quotes on the next, then `END`.
/// `//` starts a comment. Only the first string of a label is kept, as in `parse_csf`.
pub fn parse_str(text: &str) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    let mut label: Option<&str> = None;
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        match label {
            None => label = Some(line),
            Some(_) if line.eq_ignore_ascii_case("END") => label = None,
            Some(l) => {
                if let Some(rest) = line.strip_prefix('"') {
                    let value = rest.rfind('"').map_or(rest, |end| &rest[..end]);
                    out.entry(l.to_string()).or_insert_with(|| value.replace("\\n", " "));
                }
            }
        }
    }
    out
}

/// The game's on-screen text with the mod folders laid over it: the string table, then a mod's `Generals.str` on top.
fn strings(base: &Path, layers: &[PathBuf]) -> std::collections::HashMap<String, String> {
    let mut strings = find("data\\english\\generals.csf", base, layers, MAX_CSF).map(|b| parse_csf(&b)).unwrap_or_default();
    if let Some(b) = find("data\\generals.str", base, layers, MAX_CSF) {
        // the file is in the Windows code page; Latin-1 keeps every byte and is right for the names we show
        strings.extend(parse_str(&b.iter().map(|&c| c as char).collect::<String>()));
    }
    strings
}

/// What the game calls its three computer levels (easy, medium, hard), which a mod may rename: Chaos has "Noob Army",
/// "Normie" and "Turbo Death Army".
pub fn ai_names(base: &Path, layers: &[PathBuf]) -> [String; 3] {
    let strings = strings(base, layers);
    [("GUI:EasyAI", "Easy Army"), ("GUI:MediumAI", "Medium Army"), ("GUI:HardAI", "Hard Army")]
        .map(|(label, plain)| strings.get(label).map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && s.chars().count() <= 40).unwrap_or_else(|| plain.to_string()))
}

/// The generals of the game in `base` with the mod folders `layers` laid over it (later folders win).
pub fn generals(base: &Path, layers: &[PathBuf]) -> Vec<General> {
    let Some(ini) = find("data\\ini\\playertemplate.ini", base, layers, MAX_INI) else { return vec![] };
    let strings = strings(base, layers);
    parse_templates(&String::from_utf8_lossy(&ini))
        .into_iter()
        .map(|(id, label)| {
            let name = label.and_then(|l| strings.get(&l).cloned()).filter(|s| !s.trim().is_empty()).unwrap_or_else(|| plain_name(&id));
            General { id, name }
        })
        .collect()
}

/// A player colour of the game's multiplayer lobby. Its place in the list is the number the game is told.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct PlayerColor {
    /// What the game calls it (`Gold`).
    pub name: String,
    pub rgb: [u8; 3],
}

/// `MultiplayerColor` blocks in file order, with their `RGBColor` and the label of their `TooltipName`.
pub fn parse_colors(ini: &str) -> Vec<(String, [u8; 3], Option<String>)> {
    let mut out = vec![];
    let mut current: Option<(String, Option<[u8; 3]>, Option<String>)> = None;
    for line in ini.lines() {
        let l = line.split(';').next().unwrap_or("").trim();
        if let Some(rest) = l.strip_prefix("MultiplayerColor") {
            if rest.starts_with(char::is_whitespace) {
                current = Some((rest.trim().to_string(), None, None));
                continue;
            }
        }
        if l.eq_ignore_ascii_case("End") {
            // every block keeps its place, since the place is the colour's number
            if let Some((name, rgb, label)) = current.take() {
                out.push((name, rgb.unwrap_or_default(), label));
            }
            continue;
        }
        if let (Some(c), Some((k, v))) = (current.as_mut(), l.split_once('=')) {
            let (k, v) = (k.trim(), v.trim());
            if k.eq_ignore_ascii_case("RGBColor") {
                // R:255 G:200 B:0
                let part = |p: &str| v.split_whitespace().find_map(|t| t.strip_prefix(p)?.parse::<u8>().ok());
                c.1 = part("R:").zip(part("G:")).zip(part("B:")).map(|((r, g), b)| [r, g, b]);
            } else if k.eq_ignore_ascii_case("TooltipName") {
                c.2 = Some(v.to_string());
            }
        }
    }
    out
}

/// The player colours of the game in `base` with the mod folders `layers` laid over it, in the game's order: the
/// defaults file first, then `Multiplayer.ini`, as the game loads them.
pub fn colors(base: &Path, layers: &[PathBuf]) -> Vec<PlayerColor> {
    // shortcut: a `Data\INI\Multiplayer\` folder of more files is not read; no known mod has one.
    let files = ["data\\ini\\default\\multiplayer.ini", "data\\ini\\multiplayer.ini"];
    let found: Vec<_> = files.iter().filter_map(|f| find(f, base, layers, MAX_INI)).flat_map(|b| parse_colors(&String::from_utf8_lossy(&b))).collect();
    if found.is_empty() {
        return vec![];
    }
    let strings = strings(base, layers);
    found
        .into_iter()
        .take(16)
        .map(|(id, rgb, label)| {
            let name = label.and_then(|l| strings.get(&l).cloned()).filter(|s| !s.trim().is_empty() && s.chars().count() <= 24).unwrap_or_else(|| id.strip_prefix("Color").filter(|s| !s.is_empty()).unwrap_or(&id).to_string());
            PlayerColor { name: name.trim().to_string(), rgb }
        })
        .collect()
}

/// A `.big` archive of `files`, for tests here and in other modules.
#[cfg(test)]
pub(crate) fn test_big(files: &[(&str, &[u8])]) -> Vec<u8> {
    tests::big(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn big(files: &[(&str, &[u8])]) -> Vec<u8> {
        let table: usize = files.iter().map(|(n, _)| 8 + n.len() + 1).sum();
        let header = 16 + table;
        let mut out = b"BIGF".to_vec();
        out.extend(0u32.to_le_bytes());
        out.extend((files.len() as u32).to_be_bytes());
        out.extend((header as u32).to_be_bytes());
        let mut offset = header as u32;
        for (n, d) in files {
            out.extend(offset.to_be_bytes());
            out.extend((d.len() as u32).to_be_bytes());
            out.extend(n.as_bytes());
            out.push(0);
            offset += d.len() as u32;
        }
        for (_, d) in files {
            out.extend(*d);
        }
        out
    }

    fn csf(labels: &[(&str, &str)]) -> Vec<u8> {
        let mut out = b" FSC".to_vec();
        for w in [3u32, labels.len() as u32, labels.len() as u32, 0, 0] {
            out.extend(w.to_le_bytes());
        }
        for (l, s) in labels {
            out.extend(b" LBL");
            out.extend(1u32.to_le_bytes());
            out.extend((l.len() as u32).to_le_bytes());
            out.extend(l.as_bytes());
            out.extend(b" RTS");
            let units: Vec<u16> = s.encode_utf16().collect();
            out.extend((units.len() as u32).to_le_bytes());
            for u in units {
                out.extend((!u).to_le_bytes());
            }
        }
        out
    }

    const INI: &str = "PlayerTemplate FactionCivilian\n  Side = Civilian\n  PlayableSide = No\n  DisplayName = INI:FactionCivilian\nEnd\n\nPlayerTemplate FactionAmerica ; the USA\n  PlayableSide = Yes\n  DisplayName = INI:FactionAmerica\nEnd\nPlayerTemplate FactionChinaTankGeneral\n  PlayableSide = Yes\n  DisplayName = INI:FactionChinaTankGeneral\nEnd\nPlayerTemplate FactionBossGeneral\n  Side = Boss\n  PlayableSide = Yes\n  DisplayName = INI:FactionBossGeneral\nEnd\n";

    #[test]
    fn reads_templates_and_names_from_archives_with_a_mod_on_top() {
        let t = std::env::temp_dir().join(format!("gen-generals-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let (base, modd) = (t.join("base"), t.join("mod"));
        std::fs::create_dir_all(&base).unwrap();
        std::fs::create_dir_all(&modd).unwrap();
        std::fs::write(base.join("INIZH.big"), big(&[("Data\\INI\\PlayerTemplate.ini", INI.as_bytes()), ("Data\\INI\\Other.ini", b"x")])).unwrap();
        std::fs::write(base.join("EnglishZH.big"), big(&[("Data\\English\\generals.csf", &csf(&[("INI:FactionAmerica", "USA"), ("INI:FactionChinaTankGeneral", "Tank General Kwai")]))])).unwrap();
        let g = generals(&base, &[]);
        assert_eq!(g.iter().map(|g| (g.id.as_str(), g.name.as_str())).collect::<Vec<_>>(), [("FactionAmerica", "USA"), ("FactionChinaTankGeneral", "Tank General Kwai")]);
        // a mod with its own list (and no text for one of them) replaces the base game's
        let mod_ini = "PlayerTemplate FactionAmerica\n PlayableSide = Yes\n DisplayName = INI:FactionAmerica\nEnd\nPlayerTemplate FactionBlueTeam\n PlayableSide = Yes\n DisplayName = INI:FactionBlueTeam\nEnd\n";
        std::fs::write(modd.join("Mod.big"), big(&[("Data/INI/PlayerTemplate.ini", mod_ini.as_bytes())])).unwrap();
        let g = generals(&base, std::slice::from_ref(&modd));
        assert_eq!(g.iter().map(|g| (g.id.as_str(), g.name.as_str())).collect::<Vec<_>>(), [("FactionAmerica", "USA"), ("FactionBlueTeam", "Blue Team")]);
        let _ = std::fs::remove_dir_all(t);
    }

    #[test]
    fn a_mods_text_file_renames_generals_and_computer_levels() {
        let dir = std::env::temp_dir().join(format!("gen-str-{}", std::process::id()));
        let (base, chaos) = (dir.join("game"), dir.join("Chaos"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&base).unwrap();
        std::fs::create_dir_all(&chaos).unwrap();
        std::fs::write(base.join("INIZH.big"), big(&[("Data\\INI\\PlayerTemplate.ini", b"PlayerTemplate FactionGLAToxinGeneral\n  PlayableSide = Yes\n  DisplayName = INI:FactionGLAToxinGeneral\nEnd\n")])).unwrap();
        std::fs::write(base.join("EnglishZH.big"), big(&[("Data\\English\\generals.csf", &csf(&[("INI:FactionGLAToxinGeneral", "GLA Toxin General"), ("GUI:EasyAI", "Easy Army"), ("GUI:HardAI", "Hard Army")]))])).unwrap();
        // the game alone: its own names, and the plain name for a level the table lacks
        assert_eq!(generals(&base, &[])[0].name, "GLA Toxin General");
        assert_eq!(ai_names(&base, &[]), ["Easy Army", "Medium Army", "Hard Army"].map(String::from));
        let text = "// Chaos\r\nINI:FactionGLAToxinGeneral\r\n\"Dr. Thrax\"\r\nEND\r\n\r\nGUI:EasyAI\r\n  \"Noob Army\"\r\nEND\r\nGUI:HardAI\r\n\"Turbo Death Army\"\r\nEnd\r\n";
        std::fs::write(chaos.join("!Shw_ini.gib"), big(&[("Data\\Generals.str", text.as_bytes())])).unwrap();
        assert_eq!(generals(&base, &[chaos.clone()])[0].name, "Dr. Thrax");
        assert_eq!(ai_names(&base, &[chaos]), ["Noob Army", "Medium Army", "Turbo Death Army"].map(String::from));
        assert!(parse_str("no end\n\"x").get("no end").is_some_and(|v| v == "x"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn player_colours_in_the_games_order_with_its_names() {
        let dir = std::env::temp_dir().join(format!("gen-colours-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ini = "MultiplayerSettings\n  StartCountdownTimer = 5\nEnd\n; a comment\nMultiplayerColor ColorGold\n  RGBColor = R:221 G:226 B:13 ; gold\n  RGBNightColor = R:1 G:2 B:3\n  TooltipName = Color:Gold\nEnd\nMultiplayerColor ColorBroken\n  RGBColor = R:300 G:0 B:0\nEnd\nMultiplayerColor ColorSkyBlue\n  RGBColor = R:50 G:215 B:230\nEnd\n";
        std::fs::write(dir.join("INIZH.big"), big(&[("Data\\INI\\Multiplayer.ini", ini.as_bytes())])).unwrap();
        std::fs::write(dir.join("EnglishZH.big"), big(&[("Data\\English\\generals.csf", &csf(&[("Color:Gold", "Gold")]))])).unwrap();
        assert_eq!(
            colors(&dir, &[]),
            vec![
                PlayerColor { name: "Gold".into(), rgb: [221, 226, 13] },
                PlayerColor { name: "Broken".into(), rgb: [0, 0, 0] },
                PlayerColor { name: "SkyBlue".into(), rgb: [50, 215, 230] }
            ],
            "every colour keeps its number; one without text gets its own name"
        );
        assert!(colors(&dir.join("nothing"), &[]).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn plain_names_and_bad_files_do_not_break_it() {
        assert_eq!(plain_name("FactionAmericaLaserGeneral"), "America Laser General");
        assert_eq!(plain_name("FactionGLA"), "GLA");
        assert!(parse_csf(b"nope").is_empty());
        assert!(parse_csf(b" FSC\x03\0\0\0\xff\xff\xff\xff").is_empty());
        let t = std::env::temp_dir().join(format!("gen-generals-bad-{}", std::process::id()));
        std::fs::create_dir_all(&t).unwrap();
        std::fs::write(t.join("A.big"), b"BIGF not really").unwrap();
        assert!(generals(&t, &[]).is_empty());
        let _ = std::fs::remove_dir_all(t);
    }

    /// The real game on this machine, if it is there: twelve choices, with names.
    #[test]
    fn reads_the_real_game_if_present() {
        let Some(home) = std::env::var_os("HOME") else { return };
        let dir = PathBuf::from(home).join("Library/Application Support/GeneralsZH/game/ZeroHour");
        if !dir.join("INIZH.big").is_file() {
            return;
        }
        let g = generals(&dir, &[]);
        assert!(g.len() >= 12, "{g:?}");
        assert!(g.iter().any(|g| g.id == "FactionAmerica"));
        assert!(g.iter().all(|g| !g.name.is_empty() && !g.name.starts_with("INI:")), "{g:?}");
    }

    #[test]
    fn menu_art_picks_the_title_screen_and_ignores_other_pictures() {
        let t = std::env::temp_dir().join(format!("gen-menuart-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(&t).unwrap();
        let tga = |b: u8| vec![b; 200];
        std::fs::write(t.join("a.big"), big(&[("Art\\Textures\\XLogoScreen.tga", &tga(1)), ("Art\\Textures\\Other.tga", &tga(9)), ("Data\\TitleScreen.tga", &tga(8))])).unwrap();
        assert_eq!(menu_art(&t).unwrap()[0], 1, "the logo screen: the only matching name in Art\\Textures");
        std::fs::write(t.join("b.big"), big(&[("Art\\Textures\\XMainMenuBackdropuserinterface.tga", &tga(2)), ("Art\\Textures\\XTitleScreen.tga", &tga(3))])).unwrap();
        assert_eq!(menu_art(&t).unwrap()[0], 3, "title screen beats backdrop beats logo");
        assert_eq!(load_page(&t), None);
        std::fs::write(t.join("c.big"), big(&[("Art\\Textures\\SWLoadPageUserInterface_0022.tga", &tga(4)), ("Art\\Textures\\SWLoadPageUserInterface_002.tga", &tga(5))])).unwrap();
        assert_eq!(load_page(&t).unwrap()[0], 5, "not the upside-down one");
        let _ = std::fs::remove_dir_all(t);
    }
}
