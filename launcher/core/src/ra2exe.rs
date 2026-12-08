//! The native engine reads its data tables out of the player's own `gamemd.exe` (Yuri's Revenge), so it has to be a
//! build the port knows. The rule is the port's (`ra2/native/port/include/ra2port/game_builds.hpp`): the section table
//! is the known one and the code, read-only data, data and resource sections hash to the known values. The retail 1.001
//! build and the Steam one (The Ultimate Collection) are supported; the code of the retail one may carry the two-byte
//! no-CD change. Cheap: the size and PE header are looked at first, and a file is hashed once (the result is kept).
use crate::extract::hex;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

struct Sig {
    name: &'static str,
    va: u32,
    vsize: u32,
    raw: u32,
    rawsize: u32,
    sha256: &'static str,
}
const IMAGE_BASE: u32 = 0x400000;
/// Retail 1.001 and the Steam gamemd.exe.
const RETAIL: [Sig; 4] = [
    Sig { name: ".text", va: 0x1000, vsize: 0x3df38d, raw: 0x1000, rawsize: 0x3e0000, sha256: "9468a34ae8a46235cfadac32fa8c14aff8be97e89ed4a92cd17c1245c1c16199" },
    Sig { name: ".rdata", va: 0x3e1000, vsize: 0x30074, raw: 0x3e1000, rawsize: 0x31000, sha256: "efce5b84ebf6fbb2dce20c3a065b35c5681e41fdd5185b10fcde17d21974d2d7" },
    Sig { name: ".data", va: 0x412000, vsize: 0x367be4, raw: 0x412000, rawsize: 0x6c000, sha256: "c67eaa0fffa56fe7f2ef2eaaccfd1e1c7e0b5078cc36666a9c674323d7d5d465" },
    Sig { name: ".rsrc", va: 0x77a000, vsize: 0x18128, raw: 0x47e000, rawsize: 0x19000, sha256: "02259fd60cbdbd5b7526e51618f4f7058837bda1a4c8f3df1d93481d97a5a31b" },
];
const STEAM: [Sig; 4] = [
    Sig { name: ".text", va: 0x1000, vsize: 0x3df38d, raw: 0x1000, rawsize: 0x3e0000, sha256: "4cd5557a7490debc493ff965afc4483d8d2f1065f434f6b665cbb8fc4835b0cc" },
    Sig { name: ".rdata", va: 0x3e1000, vsize: 0x30074, raw: 0x3e1000, rawsize: 0x31000, sha256: "057ab12d49f7879e8707413511e0d2dc3c4326f4440d5164862a8ec9abdeab5d" },
    Sig { name: ".data", va: 0x412000, vsize: 0x367be4, raw: 0x412000, rawsize: 0x6c000, sha256: "50490286ee34220d562815ebc4ca3661e0e4d8c160b9aecd540d023e13f469af" },
    Sig { name: ".rsrc", va: 0x77a000, vsize: 0x89a9c, raw: 0x47e000, rawsize: 0x8a000, sha256: "a2377a82d5aa7c72562a657b2e294a24a4d69b2faa85cdd7287efc9caf52e380" },
];
/// The retail no-CD change (`jz` made two `nop`s at 0x0052F949), undone before the code is hashed.
const NOCD_VA: u32 = 0x0052F949;

const MAX_SIZE: u64 = 32 << 20;
const ADVICE: &str = "If it came from a Yuri's Revenge CD (version 1.000), install the official 1.001 patch on that installation first. The Steam version works as it is.";

fn rd32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// Does `file` have `sigs`' section table and section hashes? `Err` says what differs.
fn matches(file: &[u8], sigs: &[Sig; 4], undo_nocd: bool) -> Result<(), String> {
    let pe = rd32(file, 0x3C).ok_or("not a Windows executable")? as usize;
    if file.get(..2) != Some(b"MZ") || file.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Err("not a Windows executable".into());
    }
    let nsec = file.get(pe + 6..pe + 8).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or("truncated header")?;
    let opt = file.get(pe + 20..pe + 22).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or("truncated header")? as usize;
    if rd32(file, pe + 24 + 28) != Some(IMAGE_BASE) || nsec != 4 {
        return Err("a different section layout".into());
    }
    let table = pe + 24 + opt;
    for (i, t) in sigs.iter().enumerate() {
        let s = table + 40 * i;
        let name = file.get(s..s + 8).ok_or("truncated header")?;
        let name = String::from_utf8_lossy(name);
        let same = name.trim_end_matches('\0') == t.name
            && [rd32(file, s + 8), rd32(file, s + 12), rd32(file, s + 16), rd32(file, s + 20)] == [Some(t.vsize), Some(t.va), Some(t.rawsize), Some(t.raw)].map(|v: Option<u32>| v);
        if !same {
            return Err("a different section layout".into());
        }
    }
    for t in sigs {
        let body = file.get(t.raw as usize..(t.raw + t.rawsize) as usize).ok_or("truncated sections")?;
        let ok = |b: &[u8]| hex(&generals_proto::sha256(&[b])) == t.sha256;
        if ok(body) {
            continue;
        }
        if undo_nocd && t.name == ".text" {
            let mut copy = body.to_vec();
            let at = (NOCD_VA - IMAGE_BASE - t.va) as usize;
            if copy[at..at + 2] == [0x90, 0x90] {
                copy[at..at + 2].copy_from_slice(&[0x74, 0x07]);
                if ok(&copy) {
                    continue;
                }
            }
        }
        return Err(format!("different {} in {}", if t.name == ".text" { "code" } else { "data" }, t.name));
    }
    Ok(())
}

fn is_supported(file: &[u8]) -> Result<(), String> {
    matches(file, &RETAIL, true).or_else(|retail| matches(file, &STEAM, false).map_err(|_| retail))
}

/// `dir`'s `gamemd.exe` (any case) is a build the engine reads. Results are kept by path, size and modification time.
pub fn check(dir: &Path) -> Result<(), String> {
    static SEEN: Mutex<Option<HashMap<(std::path::PathBuf, u64, Option<std::time::SystemTime>), Result<(), String>>>> = Mutex::new(None);
    let exe = crate::ra2::resolve_file(dir, "gamemd.exe").ok_or("That folder has no gamemd.exe, the Yuri's Revenge program the engine reads its game tables from")?;
    let meta = std::fs::metadata(&exe).map_err(|e| format!("Cannot read gamemd.exe: {e}"))?;
    if meta.len() > MAX_SIZE || meta.len() < 0x400 {
        return Err(format!("This gamemd.exe is not a supported build (its size is {} bytes). {ADVICE}", meta.len()));
    }
    let key = (exe.clone(), meta.len(), meta.modified().ok());
    if let Some(r) = SEEN.lock().unwrap().get_or_insert_with(HashMap::new).get(&key) {
        return r.clone();
    }
    let r = std::fs::read(&exe)
        .map_err(|e| format!("Cannot read gamemd.exe: {e}"))
        .and_then(|b| is_supported(&b).map_err(|why| format!("This gamemd.exe is not a build the engine can read ({why}). {ADVICE}")));
    SEEN.lock().unwrap().get_or_insert_with(HashMap::new).insert(key, r.clone());
    r
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A file with `RETAIL`'s section table, each section filled with `fill(section)`.
    fn pe(sigs: &[Sig; 4], fill: impl Fn(usize) -> u8) -> Vec<u8> {
        let end = sigs.iter().map(|t| (t.raw + t.rawsize) as usize).max().unwrap();
        let mut f = vec![0u8; end];
        f[..2].copy_from_slice(b"MZ");
        f[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        f[0x80..0x84].copy_from_slice(b"PE\0\0");
        f[0x86..0x88].copy_from_slice(&4u16.to_le_bytes());
        f[0x94..0x96].copy_from_slice(&0xE0u16.to_le_bytes());
        f[0x80 + 24 + 28..0x80 + 24 + 32].copy_from_slice(&IMAGE_BASE.to_le_bytes());
        for (i, t) in sigs.iter().enumerate() {
            let s = 0x80 + 24 + 0xE0 + 40 * i;
            f[s..s + t.name.len()].copy_from_slice(t.name.as_bytes());
            for (k, v) in [t.vsize, t.va, t.rawsize, t.raw].into_iter().enumerate() {
                f[s + 8 + 4 * k..s + 12 + 4 * k].copy_from_slice(&v.to_le_bytes());
            }
            f[t.raw as usize..(t.raw + t.rawsize) as usize].fill(fill(i));
        }
        f
    }

    #[test]
    fn refuses_what_is_not_a_known_build_and_says_why() {
        assert_eq!(is_supported(b"MZ").unwrap_err(), "not a Windows executable");
        assert_eq!(is_supported(&[0; 100]).unwrap_err(), "not a Windows executable");
        // the right section table with other bytes in it: a different build
        assert!(is_supported(&pe(&RETAIL, |_| 1)).unwrap_err().starts_with("different code"));
        // a different section table: another program
        let mut other = pe(&RETAIL, |_| 0);
        other[0x80 + 24 + 0xE0 + 8..0x80 + 24 + 0xE0 + 12].copy_from_slice(&1u32.to_le_bytes());
        assert_eq!(is_supported(&other).unwrap_err(), "a different section layout");
    }

    #[test]
    fn a_folder_without_the_exe_or_with_a_wrong_one_is_refused() {
        let d = std::env::temp_dir().join(format!("gen-ra2exe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        assert!(check(&d).unwrap_err().contains("no gamemd.exe"));
        std::fs::write(d.join("GameMD.EXE"), pe(&RETAIL, |_| 1)).unwrap();
        let e = check(&d).unwrap_err();
        assert!(e.contains("1.001 patch") && e.contains("different code"), "{e}");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_hash_rule_accepts_the_tables_it_was_built_from() {
        // The real builds cannot be made here, so check the rule against a table made from a file's own hashes.
        let file = pe(&RETAIL, |i| i as u8 + 7);
        let hashes: Vec<String> = RETAIL.iter().map(|t| hex(&generals_proto::sha256(&[&file[t.raw as usize..(t.raw + t.rawsize) as usize]]))).collect();
        let leak = |s: &String| -> &'static str { Box::leak(s.clone().into_boxed_str()) };
        let own = [0, 1, 2, 3].map(|i| Sig { sha256: leak(&hashes[i]), ..copy(&RETAIL[i]) });
        assert!(matches(&file, &own, true).is_ok());
        // retail code with the no-CD nops put back
        let mut nocd = file.clone();
        let at = RETAIL[0].raw as usize + (NOCD_VA - IMAGE_BASE - RETAIL[0].va) as usize;
        let mut orig = file.clone();
        orig[at..at + 2].copy_from_slice(&[0x74, 0x07]);
        let h0 = hex(&generals_proto::sha256(&[&orig[RETAIL[0].raw as usize..(RETAIL[0].raw + RETAIL[0].rawsize) as usize]]));
        let own = [0, 1, 2, 3].map(|i| Sig { sha256: if i == 0 { leak(&h0) } else { leak(&hashes[i]) }, ..copy(&RETAIL[i]) });
        nocd[at..at + 2].copy_from_slice(&[0x90, 0x90]);
        assert!(matches(&nocd, &own, true).is_ok());
        assert!(matches(&nocd, &own, false).is_err());
    }

    fn copy(s: &Sig) -> Sig {
        Sig { name: s.name, va: s.va, vsize: s.vsize, raw: s.raw, rawsize: s.rawsize, sha256: s.sha256 }
    }
}

#[cfg(test)]
mod real {
    /// `RA2_INSTALL_DIR` (a real install): its gamemd.exe is a supported build. Skipped (not a pass) without it.
    #[test]
    fn the_real_install_is_accepted() {
        let Some(d) = std::env::var_os("RA2_INSTALL_DIR") else { eprintln!("SKIPPED: no RA2_INSTALL_DIR"); return };
        super::check(std::path::Path::new(&d)).unwrap();
    }
}
