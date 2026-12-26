//! The games' own pictures for the page: a portrait or emblem for every side a player can choose, and the big screens
//! behind Play and Online. All of it is read from the player's files at run time; none of it ships with Rallypoint.
//!
//! Generals: `PlayerTemplate.ini` lists the sides, `ChallengeMode.ini` names the portrait of each general, and the
//! `MappedImages` files say where a named picture sits in a texture. Red Alert 2: the loading screen of each country in
//! `ra2md.mix/loadmd.mix` shows its special unit.
use crate::generals::{archives, list, read, strings, Entry};
use crate::mapview::{base64, crop_backdrop, decode_tga, to_bmp, Image};
use crate::ra2flags::{encode_png, nested_archive, MixFile};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const MAX_FILE: u32 = 20 << 20;

/// A side a player can choose: a general, a faction or a country.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Side {
    /// What the game is told (`FactionAmericaLaserGeneral`), or the country's number in Red Alert 2.
    pub id: String,
    /// The game's own sentence about it, when it has one.
    pub about: Option<String>,
    /// What it is good at, in the game's words.
    pub features: Vec<String>,
    /// `data:image/png;base64,...`
    pub picture: Option<String>,
}

/// Every file of the game with its mods laid over it, by lower-case name: the top layer that has a file wins.
struct Files(HashMap<String, (PathBuf, Entry)>);

impl Files {
    fn of(base: &Path, layers: &[PathBuf]) -> Files {
        let mut all = HashMap::new();
        for dir in layers.iter().rev().map(PathBuf::as_path).chain([base]) {
            for a in archives(dir) {
                for e in list(&a).unwrap_or_default() {
                    if e.name.starts_with("art\\textures\\") || e.name.starts_with("data\\") {
                        all.entry(e.name.clone()).or_insert_with(|| (a.clone(), e));
                    }
                }
            }
        }
        Files(all)
    }
    fn get(&self, name: &str) -> Option<Vec<u8>> {
        self.0.get(name).and_then(|(a, e)| read(a, e, MAX_FILE).ok())
    }
    fn text(&self, name: &str) -> String {
        String::from_utf8_lossy(&self.get(name).unwrap_or_default()).into_owned()
    }
    /// A texture by its file name; the translated one first, as in the game. `.dds` textures are not read.
    fn texture(&self, file: &str) -> Option<Image> {
        let f = file.to_ascii_lowercase();
        ["data\\english\\art\\textures\\", "art\\textures\\"].iter().find_map(|d| decode_tga(&self.get(&format!("{d}{f}"))?).ok())
    }
}

/// `Kind Name ... End` blocks of an INI file: each name with its `key = value` lines (keys in lower case).
fn blocks(ini: &str, kind: &str) -> Vec<(String, HashMap<String, String>)> {
    let mut out: Vec<(String, HashMap<String, String>)> = vec![];
    let mut open = false;
    for line in ini.lines() {
        let l = line.split(';').next().unwrap_or("").trim();
        if let Some((k, v)) = l.split_once('=') {
            if open {
                out.last_mut().unwrap().1.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
            }
        } else if l.eq_ignore_ascii_case("end") {
            open = false;
        } else if let Some((_, name)) = l.split_once(char::is_whitespace).filter(|(k, _)| k.eq_ignore_ascii_case(kind)) {
            out.push((name.trim().to_string(), HashMap::new()));
            open = true;
        }
    }
    out
}

/// The part of `img` from `x0, y0` to `x1, y1` (kept inside it), opaque.
fn crop(img: &Image, x0: u32, y0: u32, x1: u32, y1: u32) -> Option<Image> {
    let (x1, y1) = (x1.min(img.w), y1.min(img.h));
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let mut rgba = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 4) as usize);
    for y in y0..y1 {
        let row = |x: u32| ((y * img.w + x) * 4) as usize;
        rgba.extend(img.rgba[row(x0)..row(x1)].chunks_exact(4).flat_map(|p| [p[0], p[1], p[2], 255]));
    }
    Some(Image { w: x1 - x0, h: y1 - y0, rgba })
}

/// The square in the middle of a full screen picture, where the faction screens have their emblem.
fn middle(img: &Image) -> Option<Image> {
    let side = img.h.min(img.w) * 87 / 100;
    let (x, y) = ((img.w - side) / 2, (img.h - side) / 2);
    crop(img, x, y, x + side, y + side)
}

/// The picture a `MappedImage` block names: a part of a texture, in the pixels of `TextureWidth` by `TextureHeight` (a
/// mod may ship the texture larger).
fn mapped(files: &Files, m: &HashMap<String, String>) -> Option<Image> {
    if m.get("status").is_some_and(|s| s.to_ascii_uppercase().contains("ROTATED")) {
        return None;
    }
    let img = files.texture(m.get("texture")?)?;
    let part = |k: &str| m.get("coords")?.split_whitespace().find_map(|t| t.strip_prefix(k)?.parse::<u64>().ok());
    let size = |k: &str, real: u32| m.get(k).and_then(|v| v.parse::<u64>().ok()).filter(|v| *v > 0).unwrap_or(real as u64);
    let (tw, th) = (size("texturewidth", img.w), size("textureheight", img.h));
    let (x, y) = (|v: u64| (v.min(tw) * img.w as u64 / tw) as u32, |v: u64| (v.min(th) * img.h as u64 / th) as u32);
    crop(&img, x(part("Left:")?), y(part("Top:")?), x(part("Right:")?), y(part("Bottom:")?))
}

fn png(img: &Image) -> String {
    format!("data:image/png;base64,{}", base64(&encode_png(img.w, img.h, &img.rgba)))
}

/// The sides of Generals or Zero Hour with the mods in `layers`: the ones `generals::generals` lists, in its order.
pub fn sides(base: &Path, layers: &[PathBuf]) -> Vec<Side> {
    let files = Files::of(base, layers);
    let mut images: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut names: Vec<&String> = files.0.keys().filter(|n| n.starts_with("data\\ini\\mappedimages\\") && n.ends_with(".ini")).collect();
    names.sort();
    for n in names {
        images.extend(blocks(&files.text(n), "MappedImage").into_iter().map(|(k, v)| (k.to_ascii_lowercase(), v)));
    }
    // the generals of the Challenge: a `PlayerTemplate` line, then the name of the portrait
    let (mut portraits, mut general) = (HashMap::new(), String::new());
    for line in files.text("data\\ini\\challengemode.ini").lines() {
        let Some((k, v)) = line.split(';').next().unwrap_or("").split_once('=') else { continue };
        match k.trim().to_ascii_lowercase().as_str() {
            "playertemplate" => general = v.trim().to_string(),
            "bioportraitlarge" => drop(portraits.insert(general.clone(), v.trim().to_ascii_lowercase())),
            _ => {}
        }
    }
    let texts = strings(base, layers);
    let text = |label: Option<&String>| label.and_then(|l| texts.get(l)).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let image = |name: &str| images.get(&name.to_ascii_lowercase()).and_then(|m| mapped(&files, m));
    let mut emblems: HashMap<String, Option<String>> = HashMap::new(); // several generals share a faction's screen
    blocks(&files.text("data\\ini\\playertemplate.ini"), "PlayerTemplate")
        .into_iter()
        .filter(|(_, t)| t.get("playableside").is_some_and(|v| v.eq_ignore_ascii_case("yes")) && !t.get("side").is_some_and(|v| v.eq_ignore_ascii_case("boss")))
        .map(|(id, t)| {
            let picture = portraits.get(&id).and_then(|p| image(p)).map(|i| png(&i)).or_else(|| {
                let screen = t.get("loadscreenimage")?;
                emblems.entry(screen.clone()).or_insert_with(|| image(screen).and_then(|i| middle(&i)).map(|i| png(&i))).clone()
            });
            let features = text(t.get("features")).unwrap_or_default().split(['\n', '\r']).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
            Side { about: text(t.get("armytooltip")), features, picture, id }
        })
        .collect()
}

/// Zero Hour's own loading picture (the title over the burning base), in the player's language where it is English.
pub fn title(game_dir: &Path) -> Option<Vec<u8>> {
    screen(game_dir, "loadpageuserinterface.tga").map(|i| to_bmp(&i))
}

/// The night battle the game shows after a multiplayer game, without its frame.
pub fn online(game_dir: &Path) -> Option<Vec<u8>> {
    let img = screen(game_dir, "mutiplayer_scorescreenuserinterface.tga")?; // the game's own spelling
    crop(&img, img.w / 16, img.h / 12, img.w * 15 / 16, img.h * 11 / 12).map(|i| to_bmp(&i))
}

fn screen(game_dir: &Path, file: &str) -> Option<Image> {
    Files::of(game_dir, &[]).texture(file).map(|i| crop_backdrop(&i))
}

// ---------------------------------------------------------------- Red Alert 2

/// Each country's loading screen and palette, in `ra2launch::SIDES` order, with the game's name for its special unit.
const COUNTRIES: [(&str, &str, &str); 10] = [
    ("ls800ustates.shp", "mplsu.pal", "Paratroopers"),
    ("ls800korea.shp", "mplsk.pal", "Black Eagle"),
    ("ls800france.shp", "mplsf.pal", "Grand Cannon"),
    ("ls800germany.shp", "mplsg.pal", "Tank Destroyer"),
    ("ls800ukingdom.shp", "mplsuk.pal", "Sniper"),
    ("ls800libya.shp", "mplsl.pal", "Demolition Truck"),
    ("ls800iraq.shp", "mplsi.pal", "Desolator"),
    ("ls800cuba.shp", "mplsc.pal", "Terrorist"),
    ("ls800russia.shp", "mplsr.pal", "Tesla Tank"),
    ("ls800yuri.shp", "mpyls.pal", ""),
];

/// Red Alert 2's countries, each with its special unit from its loading screen.
pub fn ra2_sides(game_dir: &Path) -> Vec<Side> {
    let mut mix = nested_archive(game_dir, "ra2md.mix", "loadmd.mix").ok();
    COUNTRIES
        .iter()
        .enumerate()
        .map(|(i, (shp, pal, unit))| {
            let picture = mix.as_mut().and_then(|m| still(m, shp, pal)).and_then(|s| crop(&s, 222, 20, 386, 184)).map(|i| png(&i));
            Side { id: i.to_string(), about: (!unit.is_empty()).then(|| format!("Special unit: {unit}")), features: vec![], picture }
        })
        .collect()
}

/// Yuri's Revenge's title picture.
pub fn ra2_title(game_dir: &Path) -> Option<Vec<u8>> {
    still(&mut nested_archive(game_dir, "ra2md.mix", "ntrlmd.mix").ok()?, "glslmd.shp", "glsmd.pal").map(|i| to_bmp(&i))
}

/// The three emblems over a battlefield, which the game shows to someone who only watches.
pub fn ra2_online(game_dir: &Path) -> Option<Vec<u8>> {
    let img = still(&mut nested_archive(game_dir, "ra2md.mix", "loadmd.mix").ok()?, "ls800obs.shp", "mplsobs.pal")?;
    crop(&img, 8, 8, img.w - 8, img.h - 8).map(|i| to_bmp(&i))
}

fn still(mix: &mut MixFile, shp: &str, pal: &str) -> Option<Image> {
    decode_shp(&mix.read(shp).ok()?, &mix.read(pal).ok()?)
}

/// The first frame of a Tiberian Sun style SHP, with a 256-colour palette of 6-bit values. Frame flags: 2 means every row
/// starts with its length in bytes, and with 1 as well a zero in it is followed by how many times it repeats.
fn decode_shp(d: &[u8], pal: &[u8]) -> Option<Image> {
    let u16at = |p: usize| Some(u16::from_le_bytes(d.get(p..p + 2)?.try_into().unwrap()) as usize);
    let (w, h, flags) = (u16at(12)?, u16at(14)?, *d.get(16)?);
    if u16at(0)? != 0 || u16at(6)? == 0 || w == 0 || h == 0 || w > 2048 || h > 2048 || pal.len() < 768 {
        return None;
    }
    let mut p = u32::from_le_bytes(d.get(28..32)?.try_into().unwrap()) as usize;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for _ in 0..h {
        let len = if flags & 2 != 0 { u16at(p)? } else { w };
        let row = d.get(p..p.checked_add(len)?)?;
        p += len;
        let mut line: Vec<u8> = Vec::with_capacity(w);
        let mut bytes = row.iter().skip(if flags & 2 != 0 { 2 } else { 0 });
        while let Some(&b) = bytes.next() {
            if b == 0 && flags & 3 == 3 {
                line.resize(line.len() + *bytes.next()? as usize, 0);
            } else {
                line.push(b);
            }
        }
        line.resize(w, 0);
        rgba.extend(line.iter().flat_map(|&c| {
            let c = c as usize * 3;
            [pal[c].min(63) * 4, pal[c + 1].min(63) * 4, pal[c + 2].min(63) * 4, 255]
        }));
    }
    Some(Image { w: w as u32, h: h as u32, rgba })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 32-bit TGA, top row first, whose red is the column and green the row.
    fn tga(w: u16, h: u16) -> Vec<u8> {
        let mut d = vec![0u8; 18];
        d[2] = 2;
        d[12..14].copy_from_slice(&w.to_le_bytes());
        d[14..16].copy_from_slice(&h.to_le_bytes());
        (d[16], d[17]) = (32, 0x20);
        for y in 0..h {
            for x in 0..w {
                d.extend([0, y as u8, x as u8, 0]);
            }
        }
        d
    }

    #[test]
    fn a_general_gets_the_portrait_and_a_faction_its_emblem() {
        let dir = std::env::temp_dir().join(format!("gen-pictures-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let templates = "PlayerTemplate FactionLaser\n  PlayableSide = Yes\nEnd\nPlayerTemplate FactionUsa ; plain\n  PlayableSide = Yes\n  LoadScreenImage = Logo_US\nEnd\nPlayerTemplate FactionBoss\n  Side = Boss\n  PlayableSide = Yes\nEnd\nPlayerTemplate FactionCivilian\n  PlayableSide = No\nEnd\nPlayerTemplate FactionNew\n  PlayableSide = Yes\nEnd\n";
        let images = "MappedImage PALaserGen\n  Texture = Faces.tga\n  TextureWidth = 8\n  TextureHeight = 8\n  Coords = Left:4 Top:2 Right:8 Bottom:4\n  Status = NONE\nEnd\nMappedImage Logo_US\n  Texture = Logo.tga\n  Coords = Left:0 Top:0 Right:40 Bottom:20\nEnd\n";
        std::fs::write(
            dir.join("A.big"),
            crate::generals::test_big(&[
                ("Data\\INI\\PlayerTemplate.ini", templates.as_bytes()),
                ("Data\\INI\\ChallengeMode.ini", b"ChallengeGenerals\n GeneralPersona0\n  PlayerTemplate = FactionLaser\n  BioPortraitLarge = PALaserGen\n END\nEND\n"),
                ("Data\\INI\\MappedImages\\TextureSize_512\\X.INI", images.as_bytes()),
                ("Data\\English\\Art\\Textures\\Faces.tga", &tga(16, 16)), // twice the size the file says
                ("Art\\Textures\\Logo.tga", &tga(40, 20)),
            ]),
        )
        .unwrap();
        let s = sides(&dir, &[]);
        assert_eq!(s.iter().map(|s| (s.id.as_str(), s.picture.is_some())).collect::<Vec<_>>(), [("FactionLaser", true), ("FactionUsa", true), ("FactionNew", false)]);
        let files = Files::of(&dir, &[]);
        let block = |n: &str| blocks(images, "MappedImage").into_iter().find(|(k, _)| k == n).unwrap().1;
        let face = mapped(&files, &block("PALaserGen")).unwrap();
        assert_eq!((face.w, face.h, &face.rgba[..4]), (8, 4, &[8, 4, 0, 255][..]), "scaled to the texture's real size, and opaque");
        let logo = middle(&mapped(&files, &block("Logo_US")).unwrap()).unwrap();
        assert_eq!((logo.w, logo.h, logo.rgba[0]), (17, 17, 11), "the middle of the screen");
        assert!(sides(&dir.join("nothing"), &[]).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn shp_rows_plain_with_lengths_and_with_runs_of_zero() {
        let mut pal = vec![0u8; 768];
        pal[3..6].copy_from_slice(&[63, 10, 0]);
        let shp = |flags: u8, body: &[u8]| {
            let mut d = vec![0u8; 32];
            (d[2], d[4], d[6], d[12], d[14], d[16], d[28]) = (3, 2, 1, 3, 2, flags, 32);
            d.extend(body);
            d
        };
        let reds = |d: Vec<u8>| decode_shp(&d, &pal).map(|i| i.rgba.chunks(4).map(|p| p[0]).collect::<Vec<_>>());
        let want = Some(vec![252, 0, 0, 0, 0, 252]);
        assert_eq!(reds(shp(0, &[1, 0, 0, 0, 0, 1])), want);
        assert_eq!(reds(shp(2, &[5, 0, 1, 0, 0, 5, 0, 0, 0, 1])), want);
        assert_eq!(reds(shp(3, &[5, 0, 1, 0, 2, 5, 0, 0, 2, 1])), want);
        assert_eq!(reds(shp(2, &[5, 0, 1])), None, "cut short");
        assert_eq!(reds(shp(2, &[0, 0, 0, 0])), Some(vec![0; 6]), "a length that lies does not break it");
        assert_eq!(decode_shp(&[], &pal), None);
    }

    /// The real games on this machine, if they are there (RALLYPOINT_ZH_DIR, RA2_INSTALL_DIR).
    #[test]
    fn reads_the_real_games_if_present() {
        if let Some(dir) = std::env::var_os("RALLYPOINT_ZH_DIR").map(PathBuf::from) {
            let s = sides(&dir, &[]);
            assert_eq!(s.iter().map(|s| s.id.clone()).collect::<Vec<_>>(), crate::generals::generals(&dir, &[]).into_iter().map(|g| g.id).collect::<Vec<_>>());
            assert!(s.len() == 12 && s.iter().all(|s| s.picture.is_some() && s.about.is_some() && !s.features.is_empty()));
            assert!(title(&dir).is_some() && online(&dir).is_some());
        }
        if let Some(dir) = std::env::var_os("RA2_INSTALL_DIR").map(PathBuf::from) {
            assert!(ra2_sides(&dir).iter().all(|s| s.picture.is_some()));
            assert!(ra2_title(&dir).is_some() && ra2_online(&dir).is_some());
        }
    }
}
