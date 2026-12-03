//! "Reset Rallypoint": put the launcher back to how it was on first run.
//! Removes everything Rallypoint keeps in its app data folder (settings, saved sign-ins and passwords, mods, the map
//! library's caches, logs, downloaded tools and updates) and puts the game's `Options.ini` back from the copy taken
//! before Rallypoint first changed it. Never touched: the player's own game install, maps in their Documents folder,
//! and maps they switched off in the map organiser (`MapLibrary/disabled`). The game files Rallypoint downloaded
//! (`game/`) go only when asked, since they are several GB to fetch again.
use std::path::Path;

/// What stays unless the player asks otherwise (paths under the app data folder, `/`-separated).
const KEEP: &[&str] = &["MapLibrary/disabled"];
const GAME_FILES: &str = "game";

#[derive(Debug, Default, PartialEq)]
pub struct Report {
    pub options_restored: bool,
    /// Things that could not be removed (a file in use on Windows, a read-only folder): the reset went on without them.
    pub failed: Vec<String>,
}

fn wipe(dir: &Path, rel: &str, keep: &[&str], failed: &mut Vec<String>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = e.path();
        let name = format!("{rel}{}", e.file_name().to_string_lossy());
        if keep.contains(&name.as_str()) {
            continue;
        }
        let holds_kept = keep.iter().any(|k| k.starts_with(&format!("{name}/")));
        let is_dir = e.file_type().is_ok_and(|t| t.is_dir()); // a symlink is removed itself, never followed
        if is_dir && holds_kept {
            wipe(&path, &format!("{name}/"), keep, failed);
        } else if let Err(err) = if is_dir { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) } {
            failed.push(format!("{name}: {err}"));
        }
    }
}

/// `root` is `<app data>/GeneralsZH`, `game_data` the game's Documents folder (where `Options.ini` lives).
pub fn reset(root: &Path, game_data: Option<&Path>, delete_game_files: bool) -> Report {
    let mut r = Report::default();
    crate::assets::forget_saved_logins(root);
    let mut keep = KEEP.to_vec();
    if !delete_game_files {
        keep.push(GAME_FILES);
    }
    wipe(root, "", &keep, &mut r.failed);
    if let Some(dir) = game_data {
        let backup = dir.join("Options.ini.rallypoint-backup");
        if let Ok(old) = std::fs::read(&backup) {
            match std::fs::write(dir.join("Options.ini"), old).and_then(|_| std::fs::remove_file(&backup)) {
                Ok(()) => r.options_restored = true,
                Err(e) => r.failed.push(format!("Options.ini: {e}")),
            }
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(p: &Path, text: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    #[test]
    fn keeps_the_players_things_and_restores_options() {
        let t = std::env::temp_dir().join(format!("reset-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let (root, docs) = (t.join("GeneralsZH"), t.join("docs"));
        for f in ["config.json", "engine.log", "Mods/x/a.big", "MapLibrary/players.json", "MapLibrary/disabled/m/m.map", "game/ZeroHour/INIZH.big"] {
            put(&root.join(f), "x");
        }
        put(&docs.join("Options.ini"), "changed");
        put(&docs.join("Options.ini.rallypoint-backup"), "original");

        let r = reset(&root, Some(&docs), false);
        assert_eq!(r, Report { options_restored: true, failed: vec![] });
        for gone in ["config.json", "engine.log", "Mods", "MapLibrary/players.json"] {
            assert!(!root.join(gone).exists(), "{gone}");
        }
        for kept in ["MapLibrary/disabled/m/m.map", "game/ZeroHour/INIZH.big"] {
            assert!(root.join(kept).exists(), "{kept}");
        }
        assert_eq!(std::fs::read_to_string(docs.join("Options.ini")).unwrap(), "original");
        assert!(!docs.join("Options.ini.rallypoint-backup").exists());

        reset(&root, None, true);
        assert!(!root.join("game").exists() && root.join("MapLibrary/disabled/m/m.map").exists());
        let _ = std::fs::remove_dir_all(&t);
    }
}
