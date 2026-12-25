//! Locating the game engine binary. Release builds bundle it in the app's resources.
use std::path::{Path, PathBuf};

pub const EXE: &str = if cfg!(windows) { "generalszh.exe" } else { "generalszh" };

/// First existing of: explicit override, the bundled 64-bit engine `<resources>/engine/x64/` (Windows only, unless
/// `x86` asks for the 32-bit one), bundled `<resources>/engine/`, and the engine launcher's install at
/// `<data>/GeneralsZH/runtime/`.
pub fn find(override_path: Option<&str>, resources: Option<&Path>, data: &Path, x86: bool) -> Option<PathBuf> {
    find_with(override_path, resources, data, cfg!(windows) && !x86)
}

/// The map editor (WorldBuilder, patch 0116). On Linux the native Qt build is bundled as `engine/editor/worldbuilderzh`
/// (Qt libraries in `engine/editor/lib/`, see `editor_lib`); when it is missing, the 32-bit Windows build in
/// `engine/editor/` (with its MFC and C++ runtime DLLs) runs under Wine instead. macOS has none yet.
pub const EDITOR: &str = "WorldBuilderZH.exe";
/// The native editor's file name (Linux).
pub const NATIVE_EDITOR: &str = "worldbuilderzh";

pub fn editor(resources: Option<&Path>) -> Option<PathBuf> {
    editor_with(resources, cfg!(windows), cfg!(target_os = "linux"), || wine().is_some())
}

fn editor_with(resources: Option<&Path>, windows: bool, linux: bool, has_wine: impl Fn() -> bool) -> Option<PathBuf> {
    let dir = resources?.join("engine");
    if windows {
        Some(dir.join(EDITOR))
    } else if linux {
        let native = dir.join("editor").join(NATIVE_EDITOR);
        if native.is_file() {
            Some(native)
        } else if has_wine() {
            Some(dir.join("editor").join(EDITOR))
        } else {
            None
        }
    } else {
        None
    }
    .filter(|p| p.is_file())
}

/// Whether `editor` (as returned by `editor`) is the native build, which needs no Wine.
pub fn is_native_editor(editor: &Path) -> bool {
    !cfg!(windows) && editor.file_name().is_some_and(|n| n == NATIVE_EDITOR)
}

/// The bundled Qt libraries beside a native editor (`engine/editor/lib`), when the bundle has them.
pub fn editor_lib(editor: &Path) -> Option<PathBuf> {
    editor.parent().map(|d| d.join("lib")).filter(|d| d.is_dir())
}

/// The `wine` program on the PATH (Linux), which the editor needs.
pub fn wine() -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join("wine")).find(|p| p.is_file())
}

/// Both engines are bundled, so the Settings switch means something.
pub fn both_bundled(resources: Option<&Path>) -> bool {
    resources.is_some_and(|r| r.join("engine").join("x64").join(EXE).is_file() && r.join("engine").join(EXE).is_file())
}

fn find_with(override_path: Option<&str>, resources: Option<&Path>, data: &Path, prefer_x64: bool) -> Option<PathBuf> {
    override_path
        .map(PathBuf::from)
        .into_iter()
        .chain(resources.filter(|_| prefer_x64).map(|r| r.join("engine").join("x64").join(EXE)))
        .chain(resources.map(|r| r.join("engine").join(EXE)))
        .chain([data.join("GeneralsZH/runtime").join(EXE)])
        .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_override_then_bundled_then_installed() {
        let t = std::env::temp_dir().join(format!("gen-eng-{}", std::process::id()));
        let (res, data) = (t.join("res"), t.join("data"));
        std::fs::create_dir_all(res.join("engine")).unwrap();
        std::fs::create_dir_all(data.join("GeneralsZH/runtime")).unwrap();
        assert_eq!(find(None, Some(&res), &data, false), None);
        std::fs::write(data.join("GeneralsZH/runtime").join(EXE), "").unwrap();
        assert_eq!(find(None, Some(&res), &data, false), Some(data.join("GeneralsZH/runtime").join(EXE)));
        std::fs::write(res.join("engine").join(EXE), "").unwrap();
        assert_eq!(find(None, Some(&res), &data, false), Some(res.join("engine").join(EXE)));
        let custom = t.join("custom");
        std::fs::write(&custom, "").unwrap();
        assert_eq!(find(custom.to_str(), Some(&res), &data, false), Some(custom));
        assert_eq!(find(Some("/nonexistent/x"), Some(&res), &data, false), Some(res.join("engine").join(EXE)));
        std::fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn prefers_the_bundled_64_bit_engine_when_asked() {
        let t = std::env::temp_dir().join(format!("gen-eng64-{}", std::process::id()));
        let (res, data) = (t.join("res"), t.join("data"));
        std::fs::create_dir_all(res.join("engine/x64")).unwrap();
        std::fs::write(res.join("engine").join(EXE), "").unwrap();
        assert_eq!(find_with(None, Some(&res), &data, true), Some(res.join("engine").join(EXE)));
        std::fs::write(res.join("engine/x64").join(EXE), "").unwrap();
        assert_eq!(find_with(None, Some(&res), &data, true), Some(res.join("engine/x64").join(EXE)));
        assert_eq!(find_with(None, Some(&res), &data, false), Some(res.join("engine").join(EXE)));
        assert!(both_bundled(Some(&res)));
        std::fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn the_native_editor_is_preferred_and_wine_is_the_fallback() {
        let t = std::env::temp_dir().join(format!("gen-ed-{}", std::process::id()));
        let res = t.join("res");
        let ed = res.join("engine/editor");
        std::fs::create_dir_all(&ed).unwrap();
        assert_eq!(editor_with(Some(&res), false, true, || true), None, "nothing bundled");
        std::fs::write(ed.join(EDITOR), "").unwrap();
        assert_eq!(editor_with(Some(&res), false, true, || true), Some(ed.join(EDITOR)), "wine fallback");
        assert_eq!(editor_with(Some(&res), false, true, || false), None, "windows build, no wine");
        std::fs::write(ed.join(NATIVE_EDITOR), "").unwrap();
        assert_eq!(editor_with(Some(&res), false, true, || false), Some(ed.join(NATIVE_EDITOR)), "native needs no wine");
        assert_eq!(editor_with(Some(&res), false, true, || true), Some(ed.join(NATIVE_EDITOR)), "native wins over wine");
        assert_eq!(editor_with(Some(&res), false, false, || true), None, "other platforms");
        assert_eq!(editor_with(None, false, true, || true), None);
        assert!(is_native_editor(&ed.join(NATIVE_EDITOR)) == !cfg!(windows) && !is_native_editor(&ed.join(EDITOR)));
        assert_eq!(editor_lib(&ed.join(NATIVE_EDITOR)), None);
        std::fs::create_dir_all(ed.join("lib")).unwrap();
        assert_eq!(editor_lib(&ed.join(NATIVE_EDITOR)), Some(ed.join("lib")));
        std::fs::remove_dir_all(t).unwrap();
    }
}
