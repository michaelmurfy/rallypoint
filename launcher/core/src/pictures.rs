//! The games' own big screens, for the page behind Play and Online. They are read from the player's files at run time;
//! none of it ships with Rallypoint.
use crate::generals::find;
use crate::mapview::{crop_backdrop, decode_tga, to_bmp, Image};
use crate::ra2flags::{nested_archive, MixFile};
use std::path::{Path, PathBuf};

const MAX_FILE: u32 = 20 << 20;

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

/// Generals draws a thin frame just inside the edge of its full screens, and so do the mods: the picture within it.
pub(crate) fn inside_frame(img: &Image) -> Option<Image> {
    crop(img, img.w / 16, img.h / 12, img.w * 15 / 16, img.h * 9 / 10)
}

/// Zero Hour's own loading picture (the title over the burning base), in the player's language where it is English.
pub fn title(game_dir: &Path) -> Option<Vec<u8>> {
    screen(game_dir, &[], "loadpageuserinterface.tga").and_then(|i| inside_frame(&i)).map(|i| to_bmp(&i))
}

/// The game's own logo, cut out of its title picture, for the switch in the sidebar.
pub fn logo(game_dir: &Path) -> Option<Vec<u8>> {
    cut_logo(&screen(game_dir, &[], "loadpageuserinterface.tga")?, [136, 184, 666, 380])
}

/// `at` is the logo's box on an 800x600 screen; both games' boxes have the same shape.
fn cut_logo(img: &Image, at: [u32; 4]) -> Option<Vec<u8>> {
    let (x, y) = (|v: u32| v * img.w / 800, |v: u32| v * img.h / 600);
    crop(img, x(at[0]), y(at[1]), x(at[2]), y(at[3])).map(|i| to_bmp(&i))
}

/// The battle the game shows after a multiplayer game. Mods bring their own, under the same name; Cold War Crisis has none
/// and gets the tank at dusk from its credits.
pub fn online(game_dir: &Path, layers: &[PathBuf]) -> Option<Vec<u8>> {
    if let Some(img) = screen(game_dir, layers, "cwcgencreditscreen2.tga") {
        return Some(to_bmp(&img));
    }
    let img = screen(game_dir, layers, "mutiplayer_scorescreenuserinterface.tga")?; // the game's own spelling
    inside_frame(&img).map(|i| to_bmp(&i))
}

fn screen(game_dir: &Path, layers: &[PathBuf], file: &str) -> Option<Image> {
    let read = |d: &str| decode_tga(&find(&format!("{d}art\\textures\\{file}"), game_dir, layers, MAX_FILE)?).ok();
    ["data\\english\\", ""].into_iter().find_map(read).map(|i| crop_backdrop(&i))
}

// ---------------------------------------------------------------- Red Alert 2

fn ra2_title_screen(game_dir: &Path) -> Option<Image> {
    still(&mut nested_archive(game_dir, "ra2md.mix", "ntrlmd.mix").ok()?, "glslmd.shp", "glsmd.pal")
}

/// Yuri's Revenge's logo, from the same picture as `ra2_title`.
pub fn ra2_logo(game_dir: &Path) -> Option<Vec<u8>> {
    cut_logo(&ra2_title_screen(game_dir)?, [12, 4, 393, 145])
}

/// Yuri's Revenge's title picture, without the logo above and the publishers' names below the scene.
pub fn ra2_title(game_dir: &Path) -> Option<Vec<u8>> {
    let img = ra2_title_screen(game_dir)?;
    crop(&img, 0, img.h * 22 / 100, img.w, img.h * 78 / 100).map(|i| to_bmp(&i))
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
        if let Some(dir) = std::env::var_os("RALLYPOINT_ZH_DIR") {
            assert!(title(dir.as_ref()).is_some() && online(dir.as_ref(), &[]).is_some() && logo(dir.as_ref()).is_some());
        }
        if let Some(dir) = std::env::var_os("RA2_INSTALL_DIR") {
            assert!(ra2_title(dir.as_ref()).is_some() && ra2_online(dir.as_ref()).is_some() && ra2_logo(dir.as_ref()).is_some());
        }
    }
}
