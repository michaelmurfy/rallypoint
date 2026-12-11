//! The map organiser. The game lists every folder in its `Maps` folder, so a pack with hundreds of maps buries the
//! few you want. Maps the player has switched off are moved to a library folder beside Rallypoint's settings and moved
//! back when switched on again: nothing is deleted and nothing is held twice. `library.json` remembers which pack each
//! map came from.
use crate::generals::{self, Entry};
use crate::mapview;
use crate::maps::{find_maps, is_map_file};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Packs shown for maps nothing is known about (added by hand, or before the organiser).
pub const OTHER: &str = "Other maps";
/// The tag on maps that ship inside the game's own archives.
pub const OFFICIAL: &str = "Official";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MapEntry {
    pub name: String,
    pub pack: String,
    pub enabled: bool,
    pub size_kb: u64,
}

fn disabled_dir(lib: &Path) -> PathBuf {
    lib.join("disabled")
}

fn meta_path(lib: &Path) -> PathBuf {
    lib.join("library.json")
}

fn load_meta(lib: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(meta_path(lib)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save_meta(lib: &Path, meta: &BTreeMap<String, String>) -> Result<(), String> {
    std::fs::create_dir_all(lib).map_err(|e| e.to_string())?;
    std::fs::write(meta_path(lib), serde_json::to_vec_pretty(meta).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

fn dir_size(p: &Path) -> u64 {
    std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.metadata().map(|m| if m.is_dir() { dir_size(&e.path()) } else { m.len() }).unwrap_or(0)).sum()
}

fn is_map_dir(d: &Path) -> bool {
    std::fs::read_dir(d).into_iter().flatten().flatten().any(|e| is_map_file(&e.path()))
}

fn map_dirs(root: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false) && !e.path().join(UNPACKED).exists() && is_map_dir(&e.path()))
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .collect();
    v.sort_by_key(|(n, _)| n.to_lowercase());
    v
}

/// Every map the player has: the ones the game sees (`maps_dir`) and the ones switched off (in the library).
pub fn list(maps_dir: &Path, lib: &Path) -> Vec<MapEntry> {
    let meta = load_meta(lib);
    let pack = |n: &str| meta.get(n).cloned().unwrap_or_else(|| OTHER.to_string());
    let mut out: Vec<MapEntry> = map_dirs(maps_dir).into_iter().map(|(n, p)| MapEntry { pack: pack(&n), size_kb: dir_size(&p) / 1024, name: n, enabled: true }).collect();
    for (n, p) in map_dirs(&disabled_dir(lib)) {
        if !out.iter().any(|e| e.name == n) {
            out.push(MapEntry { pack: pack(&n), size_kb: dir_size(&p) / 1024, name: n, enabled: false });
        }
    }
    out.sort_by_key(|e| e.name.to_lowercase());
    out
}

/// A skirmish map that ships with the game (or the mod being played). Players have not installed these: they sit in `.big` archives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OfficialMap {
    pub name: String,
    pub size_kb: u64,
    pub players: u8,
}

struct Found {
    name: String,
    big: PathBuf,
    map: Entry,
    /// The preview picture and its archive, which need not be the map's.
    tga: Option<(PathBuf, Entry)>,
}

/// Every `maps\<folder>\<folder>.map` in the archives of `dirs`, as the game sees them: a later folder (a mod) replaces an earlier one (the base game).
/// Each file is looked up on its own, as the game does: a mod that ships its own copy of a map and no picture keeps the game's picture.
fn found(dirs: &[PathBuf]) -> Vec<Found> {
    let mut by: BTreeMap<String, Found> = BTreeMap::new();
    let mut tgas: BTreeMap<String, (PathBuf, Entry)> = BTreeMap::new();
    for dir in dirs {
        for big in generals::archives(dir) {
            let Ok(entries) = generals::list(&big) else { continue };
            for e in &entries {
                let Some(rest) = e.name.strip_prefix("maps\\") else { continue };
                let parts: Vec<&str> = rest.split('\\').collect();
                let [folder, file] = parts[..] else { continue };
                if file == format!("{folder}.tga") {
                    tgas.insert(folder.to_string(), (big.clone(), e.clone()));
                    continue;
                }
                if file != format!("{folder}.map") {
                    continue;
                }
                let name = e.path.split('\\').nth(1).unwrap_or(folder).to_string();
                if !is_safe_name(&name) || name.starts_with('_') {
                    continue;
                }
                by.insert(folder.to_string(), Found { name, big: big.clone(), map: e.clone(), tga: None });
            }
        }
    }
    by.into_iter().map(|(folder, f)| Found { tga: tgas.remove(&folder), ..f }).collect()
}

const MAX_MAP: u32 = 64 << 20;

/// The skirmish maps in the archives of `dirs` (base game first, mods after): the ones with two or more start positions, which leaves out
/// the campaign, the challenge generals and the test maps. Reading a map means unpacking it, so the counts are kept in `cache` against the map's size.
pub fn official(dirs: &[PathBuf], cache: &Path) -> Vec<OfficialMap> {
    let mut known: BTreeMap<String, u8> = std::fs::read_to_string(cache).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mut changed = false;
    let mut out = vec![];
    for f in found(dirs) {
        let key = format!("{}|{}", f.map.name, f.map.size);
        let players = match known.get(&key) {
            Some(&n) => n,
            None => {
                let Some(n) = generals::read(&f.big, &f.map, MAX_MAP).ok().and_then(|b| mapview::parse_map(&b).ok()).map(|m| m.starts.len().min(255) as u8) else { continue };
                known.insert(key, n);
                changed = true;
                n
            }
        };
        if players >= 2 {
            out.push(OfficialMap { size_kb: (f.map.size as u64 + f.tga.as_ref().map_or(0, |(_, t)| t.size as u64)) / 1024, name: f.name, players });
        }
    }
    if changed {
        if let Some(d) = cache.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = serde_json::to_vec(&known).map(|b| std::fs::write(cache, b));
    }
    out.sort_by_key(|m| m.name.to_lowercase());
    out
}

/// An official map and every game that ships it (ids, in the order the games were given).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GameMap {
    pub name: String,
    pub size_kb: u64,
    pub players: u8,
    pub games: Vec<String>,
}

/// The official maps of several games at once. Each game is `(id, dirs)`, `dirs` being the archives that game adds on its own
/// (a mod's folder, not the base game under it), so a mod's maps are not credited to the games it is built on.
/// A map that two games ship appears once, tagged with both.
pub fn official_games(games: &[(String, Vec<PathBuf>)], cache: &Path) -> Vec<GameMap> {
    let mut out: BTreeMap<String, GameMap> = BTreeMap::new();
    for (id, dirs) in games {
        for m in official(dirs, cache) {
            let e = out.entry(m.name.to_lowercase()).or_insert_with(|| GameMap { name: m.name.clone(), size_kb: m.size_kb, players: m.players, games: vec![] });
            if !e.games.contains(id) {
                e.games.push(id.clone());
            }
        }
    }
    let mut v: Vec<GameMap> = out.into_values().collect();
    v.sort_by_key(|m| m.name.to_lowercase());
    v
}

/// Whether the archives of `dirs` hold a map with this folder name (names are not case sensitive, as in the game).
pub fn is_official(dirs: &[PathBuf], name: &str) -> bool {
    found(dirs).iter().any(|f| f.name.eq_ignore_ascii_case(name))
}

/// The preview picture and start positions of an official map.
pub fn official_view(dirs: &[PathBuf], name: &str) -> Result<mapview::MapView, String> {
    let f = found(dirs).into_iter().find(|f| f.name.eq_ignore_ascii_case(name)).ok_or("that map isn't part of this game")?;
    let map = generals::read(&f.big, &f.map, MAX_MAP).map_err(|e| e.to_string())?;
    let tga = f.tga.as_ref().and_then(|(big, t)| generals::read(big, t, 16 << 20).ok());
    Ok(mapview::render(&f.name, Some(&map), tga.as_deref(), (map.len() as u64 + f.tga.as_ref().map_or(0, |(_, t)| t.size as u64)) / 1024))
}

/// Marks a folder that `extract_official` made: a temporary copy, hidden from the map list and removed by `purge_unpacked`.
const UNPACKED: &str = ".rallypoint-unpacked";

/// Remove the temporary copies of official maps (the game that used them has ended or is about to be replaced by the next launch).
pub fn purge_unpacked(maps_dir: &Path) {
    for e in std::fs::read_dir(maps_dir).into_iter().flatten().flatten() {
        if e.path().join(UNPACKED).exists() {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Put an official map's files (`maps\<folder>\*` of whichever of `dirs` ships it) into `maps_dir/<folder>`, so the game finds it
/// as an ordinary map whatever mod is loaded. Returns false when none of `dirs` has it.
pub fn extract_official(dirs: &[PathBuf], name: &str, maps_dir: &Path) -> Result<bool, String> {
    let Some(f) = found(dirs).into_iter().find(|f| f.name.eq_ignore_ascii_case(name)) else { return Ok(false) };
    let prefix = format!("maps\\{}\\", f.map.name.split('\\').nth(1).unwrap_or("").to_lowercase());
    let out = maps_dir.join(&f.name);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    std::fs::write(out.join(UNPACKED), b"").map_err(|e| e.to_string())?;
    for e in generals::list(&f.big).map_err(|e| e.to_string())? {
        let Some(file) = e.name.strip_prefix(&prefix) else { continue };
        let file = e.path.rsplit('\\').next().filter(|_| !file.contains('\\')).filter(|n| is_safe_name(n));
        let Some(file) = file else { continue };
        std::fs::write(out.join(file), generals::read(&f.big, &e, MAX_MAP).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    }
    Ok(true)
}

fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let ty = e.file_type()?;
        let to = dst.join(e.file_name());
        if ty.is_dir() {
            copy_tree(&e.path(), &to)?;
        } else if ty.is_file() {
            std::fs::copy(e.path(), to)?;
        }
    }
    Ok(())
}

/// Move a folder; across disks (where a rename fails) it is copied and then removed.
fn move_dir(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::remove_dir_all(to);
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    copy_tree(from, to).map_err(|e| format!("couldn't move {}: {e}", from.display()))?;
    std::fs::remove_dir_all(from).map_err(|e| e.to_string())
}

/// A folder name that is one plain path component on every system. Maps are named by their authors (`! 1v1 ! no money`,
/// `Black Hell (v3)`), so unlike a mod folder these may start with punctuation and contain spaces and brackets; what is
/// refused is anything that could leave the folder or that Windows cannot hold.
pub fn is_safe_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 120
        && name != "."
        && name != ".."
        && !name.ends_with(['.', ' '])
        && !name.chars().any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
}

fn safe(name: &str) -> Result<&str, String> {
    if is_safe_name(name) { Ok(name) } else { Err(format!("{name:?} isn't a map folder name")) }
}

/// Switch maps on (move into the game's folder) or off (move into the library). Returns how many were moved.
pub fn set_enabled(maps_dir: &Path, lib: &Path, names: &[String], enabled: bool) -> Result<usize, String> {
    let (from, to) = if enabled { (disabled_dir(lib), maps_dir.to_path_buf()) } else { (maps_dir.to_path_buf(), disabled_dir(lib)) };
    let mut moved = 0;
    for n in names {
        let n = safe(n)?;
        let src = from.join(n);
        if src.is_dir() && is_map_dir(&src) {
            move_dir(&src, &to.join(n))?;
            moved += 1;
        }
    }
    Ok(moved)
}

/// Remove maps for good, switched on or off.
pub fn delete(maps_dir: &Path, lib: &Path, names: &[String]) -> Result<usize, String> {
    let mut meta = load_meta(lib);
    let mut gone = 0;
    for n in names {
        let n = safe(n)?;
        for root in [maps_dir.to_path_buf(), disabled_dir(lib)] {
            let d = root.join(n);
            if d.is_dir() && is_map_dir(&d) {
                std::fs::remove_dir_all(&d).map_err(|e| e.to_string())?;
                gone += 1;
            }
        }
        meta.remove(n);
    }
    save_meta(lib, &meta)?;
    Ok(gone)
}

/// Put freshly unpacked maps in place and note their pack. A map the player already has is replaced where it is (on or
/// off); a new one starts switched on or off as `start_enabled` says. Returns (added, skipped for an unusable name).
pub fn add(found: &[(String, PathBuf)], maps_dir: &Path, lib: &Path, pack: &str, start_enabled: bool) -> Result<(usize, usize), String> {
    let mut meta = load_meta(lib);
    let (mut done, mut skipped) = (0, 0);
    for (name, dir) in found {
        if !is_safe_name(name) {
            skipped += 1;
            continue;
        }
        let n = name.clone();
        let on_now = maps_dir.join(&n).is_dir();
        let off_now = disabled_dir(lib).join(&n).is_dir();
        let enabled = if on_now || off_now { on_now } else { start_enabled };
        let dest = if enabled { maps_dir.join(&n) } else { disabled_dir(lib).join(&n) };
        for stale in [maps_dir.join(&n), disabled_dir(lib).join(&n)] {
            let _ = std::fs::remove_dir_all(stale);
        }
        std::fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
        copy_tree(dir, &dest).map_err(|e| format!("couldn't copy {n}: {e}"))?;
        meta.insert(n, pack.to_string());
        done += 1;
    }
    save_meta(lib, &meta)?;
    Ok((done, skipped))
}

/// Map folders somewhere under `root`, for callers that already unpacked an archive.
pub fn found_in(root: &Path) -> Vec<(String, PathBuf)> {
    find_maps(root, 6)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn big(files: &[(&str, &[u8])]) -> Vec<u8> {
        let header = 16 + files.iter().map(|(n, _)| 8 + n.len() + 1).sum::<usize>();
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
        files.iter().for_each(|(_, d)| out.extend(*d));
        out
    }

    #[test]
    fn official_maps_come_from_the_archives_and_only_the_skirmish_ones_are_listed() {
        let dir = temp("official");
        let map = crate::mapview::tests::tiny_map(); // two start positions
        std::fs::write(
            dir.join("MapsZH.big"),
            big(&[
                ("Maps\\Alpine Assault\\Alpine Assault.map", &map),
                ("Maps\\Alpine Assault\\Alpine Assault.tga", b"x"),
                ("Maps\\MD_USA01\\MD_USA01.map", b"not a map"),
                ("Maps\\_Art Review\\_Art Review.map", &map),
                ("Maps\\MapCache.ini", b"x"),
            ]),
        )
        .unwrap();
        let cache = dir.join("cache.json");
        let got = official(&[dir.clone()], &cache);
        assert_eq!(got.iter().map(|m| (m.name.as_str(), m.players)).collect::<Vec<_>>(), [("Alpine Assault", 2)]);
        assert!(cache.is_file());
        assert!(is_official(&[dir.clone()], "alpine assault"));
        assert!(!is_official(&[dir.clone()], "MD_USA01x"));
        assert!(official_view(&[dir.clone()], "Alpine Assault").unwrap().info.is_some());
        assert!(official_view(&[dir], "Nowhere").is_err());
    }

    #[test]
    fn a_mods_copy_of_a_map_keeps_the_games_picture() {
        let dir = temp("picture");
        let map = crate::mapview::tests::tiny_map();
        let (zh, sw) = (dir.join("zh"), dir.join("sw"));
        std::fs::create_dir_all(&zh).unwrap();
        std::fs::create_dir_all(&sw).unwrap();
        // a 1x1 uncompressed 24-bit picture
        let tga = [&[0u8, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 24, 0][..], &[10, 20, 30]].concat();
        std::fs::write(zh.join("MapsZH.big"), big(&[("Maps\\Alpine Assault\\Alpine Assault.map", &map), ("Maps\\Alpine Assault\\Alpine Assault.tga", &tga)])).unwrap();
        std::fs::write(sw.join("Maps.big"), big(&[("Maps\\Alpine Assault\\Alpine Assault.map", &map)])).unwrap();
        assert!(!official_view(&[zh.clone()], "Alpine Assault").unwrap().rgba.is_empty());
        assert!(!official_view(&[zh, sw], "Alpine Assault").unwrap().rgba.is_empty(), "the mod's map, the game's picture");
    }

    #[test]
    fn an_official_map_is_unpacked_as_a_plain_map_folder() {
        let dir = temp("extract");
        let map = crate::mapview::tests::tiny_map();
        std::fs::write(dir.join("Maps.big"), big(&[("Maps\\Iron Dragon\\Iron Dragon.map", &map), ("Maps\\Iron Dragon\\map.ini", b"i"), ("Maps\\Other\\Other.map", &map)])).unwrap();
        let out = dir.join("out");
        assert!(extract_official(&[dir.clone()], "iron dragon", &out).unwrap());
        assert_eq!(std::fs::read(out.join("Iron Dragon").join("map.ini")).unwrap(), b"i");
        assert!(out.join("Iron Dragon").join("Iron Dragon.map").is_file() && !out.join("Other").exists());
        assert!(!extract_official(&[dir.clone()], "Nowhere", &out).unwrap());
        assert!(list(&out, &dir.join("lib")).is_empty()); // not listed as the player's own map
        purge_unpacked(&out);
        assert!(!out.join("Iron Dragon").exists());
    }

    #[test]
    fn a_map_is_tagged_with_every_game_that_ships_it() {
        let dir = temp("games");
        let map = crate::mapview::tests::tiny_map();
        let (zh, sw) = (dir.join("zh"), dir.join("sw"));
        std::fs::create_dir_all(&zh).unwrap();
        std::fs::create_dir_all(&sw).unwrap();
        std::fs::write(zh.join("MapsZH.big"), big(&[("Maps\\Alpine Assault\\Alpine Assault.map", &map), ("Maps\\Shared\\Shared.map", &map)])).unwrap();
        std::fs::write(sw.join("Maps.big"), big(&[("Maps\\Shockwave Only\\Shockwave Only.map", &map), ("Maps\\shared\\shared.map", &map)])).unwrap();
        let got = official_games(&[("zh".into(), vec![zh]), ("shockwave".into(), vec![sw])], &dir.join("cache.json"));
        assert_eq!(
            got.iter().map(|m| (m.name.as_str(), m.games.iter().map(String::as_str).collect::<Vec<_>>())).collect::<Vec<_>>(),
            [("Alpine Assault", vec!["zh"]), ("Shared", vec!["zh", "shockwave"]), ("Shockwave Only", vec!["shockwave"])]
        );
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gen-maporg-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn map(root: &Path, name: &str) {
        let d = root.join(name);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(format!("{name}.map")), "m").unwrap();
        std::fs::write(d.join(format!("{name}.tga")), "t").unwrap();
    }

    #[test]
    fn switching_a_map_off_and_on_moves_the_folder_and_keeps_everything() {
        let t = temp("toggle");
        let (maps, lib) = (t.join("Maps"), t.join("lib"));
        map(&maps, "Alpha");
        map(&maps, "Beta");
        assert_eq!(list(&maps, &lib).iter().map(|e| (e.name.as_str(), e.enabled, e.pack.as_str())).collect::<Vec<_>>(), [("Alpha", true, OTHER), ("Beta", true, OTHER)]);
        assert_eq!(set_enabled(&maps, &lib, &["Alpha".into(), "Missing".into()], false).unwrap(), 1);
        assert!(!maps.join("Alpha").exists() && lib.join("disabled/Alpha/Alpha.tga").is_file());
        let l = list(&maps, &lib);
        assert_eq!((l[0].name.as_str(), l[0].enabled, l[1].enabled), ("Alpha", false, true));
        assert_eq!(set_enabled(&maps, &lib, &["Alpha".into()], true).unwrap(), 1);
        assert!(maps.join("Alpha/Alpha.map").is_file() && !lib.join("disabled/Alpha").exists());
        std::fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn a_pack_can_start_switched_off_and_remembers_where_it_came_from() {
        let t = temp("add");
        let (maps, lib, src) = (t.join("Maps"), t.join("lib"), t.join("src"));
        map(&src, "One");
        map(&src, "Two");
        map(&maps, "Two"); // already playing this one: it stays on
        let found = vec![("One".to_string(), src.join("One")), ("Two".to_string(), src.join("Two")), ("../evil".to_string(), src.join("One"))];
        assert_eq!(add(&found, &maps, &lib, "Showdown", false).unwrap(), (2, 1));
        let l = list(&maps, &lib);
        assert_eq!(l.iter().map(|e| (e.name.as_str(), e.enabled, e.pack.as_str())).collect::<Vec<_>>(), [("One", false, "Showdown"), ("Two", true, "Showdown")]);
        assert!(!t.join("evil").exists());
        // a pack that starts on
        add(&[("One".to_string(), src.join("One"))], &maps, &lib, "Showdown", true).unwrap();
        assert!(!maps.join("One").exists(), "an existing map keeps its state");
        std::fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn map_names_may_have_punctuation_but_never_leave_the_folder() {
        for ok in ["! 1v1 ! super no money map v2", "!!!survival 6 players (3 min)pfp edit by e-3v7", "Black Hell (v3)", "A & B", "map.v2"] {
            assert!(is_safe_name(ok), "{ok}");
        }
        for bad in ["", ".", "..", "../x", "a/b", "a\\b", "C:x", "trailing.", "trailing ", "star*", "q?", "pipe|", "tab\there"] {
            assert!(!is_safe_name(bad), "{bad:?}");
        }
    }

    #[test]
    fn refuses_names_that_could_leave_the_folder_and_deletes_in_both_places() {
        let t = temp("delete");
        let (maps, lib) = (t.join("Maps"), t.join("lib"));
        map(&maps, "Keep");
        map(&maps, "Drop");
        set_enabled(&maps, &lib, &["Drop".into()], false).unwrap();
        assert!(set_enabled(&maps, &lib, &["../Keep".into()], false).is_err());
        assert!(delete(&maps, &lib, &["..".into()]).is_err());
        assert_eq!(delete(&maps, &lib, &["Drop".into()]).unwrap(), 1);
        assert_eq!(list(&maps, &lib).len(), 1);
        assert!(maps.join("Keep").is_dir());
        std::fs::remove_dir_all(t).unwrap();
    }
}
