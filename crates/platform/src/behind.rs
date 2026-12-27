//! What lies behind a strip at the top of a screen: an even surface, or words and pictures.
//! The windows themselves are asked for their picture, so what Smooth draws there is not in it.
//! Nothing of it is kept but how much room there is.
use crate::util::hwnd;
use crate::wins;
use std::ffi::c_void;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::UI::WindowsAndMessaging::*;

/// `left, top, right, bottom` on the desktop.
pub type Zone = (i32, i32, i32, i32);

/// For each row of pixels, how far it is from the middle to the first thing on either side.
/// Without rows there is no window at all.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Strip {
    half: Vec<i32>,
    /// The colour of the windows around the middle, as red, green and blue.
    pub color: Option<[u8; 3]>,
}

/// Neighbours that differ by more than this belong to a letter, an icon or a picture.
/// Gradients, shades of a title bar and the pale outlines of fields stay below it.
const INK: u8 = 26;

impl Strip {
    pub fn clear(&self) -> bool {
        self.half.is_empty()
    }
    /// Is the middle free, `w` wide and from the top down to `h`?
    pub fn fits(&self, w: f32, h: f32) -> bool {
        self.room(h).is_none_or(|room| room >= w)
    }
    /// How wide the free middle is, from the top down to `h`. None: as wide as anybody likes.
    pub fn room(&self, h: f32) -> Option<f32> {
        self.half.iter().take(h.ceil() as usize).min().map(|half| *half as f32 * 2.0)
    }
    /// `owner` says which window a pixel is from, 0 for the desktop. Where one window ends and
    /// the next begins there is an edge, but nothing to read.
    fn of(bgra: &[u8], owner: &[u8], w: usize) -> Strip {
        const STEP: usize = 2;
        let mid = w / 2;
        let rows = owner.chunks_exact(w).zip(bgra.chunks_exact(w * 4)).map(|(own, px)| {
            let ink = |x: usize| {
                let (a, b) = (x * 4, (x + STEP) * 4);
                own[x] != 0 && own[x] == own[x + STEP] && (0..3).any(|c| px[a + c].abs_diff(px[b + c]) > INK)
            };
            let right = (mid..w - STEP).find(|x| ink(*x)).map_or(mid, |x| x - mid);
            let left = (0..mid).rev().find(|x| ink(*x)).map_or(mid, |x| mid.saturating_sub(x + STEP));
            left.min(right) as i32
        });
        let half = rows.collect();
        // Most of a title bar is its background, so that is the value in the middle.
        let near = mid.min(120);
        let mut found: [Vec<u8>; 3] = Default::default();
        for (own, px) in owner.chunks_exact(w).zip(bgra.chunks_exact(w * 4)) {
            for x in (mid - near..mid + near).step_by(3).filter(|x| own[*x] != 0) {
                for (c, list) in found.iter_mut().enumerate() {
                    list.push(px[x * 4 + 2 - c]);
                }
            }
        }
        let color = (!found[0].is_empty()).then(|| {
            found.map(|mut v| {
                let n = v.len() / 2;
                *v.select_nth_unstable(n).1
            })
        });
        Strip { half, color }
    }
}

/// Look behind `zone` of a monitor. `windows` go from front to back. None: Windows does not tell.
pub fn look(windows: &[isize], monitor: isize, zone: Zone) -> Option<Strip> {
    let (w, h) = ((zone.2 - zone.0) as usize, (zone.3 - zone.1) as usize);
    let (mut bgra, mut owner) = (vec![0u8; w * h * 4], vec![0u8; w * h]);
    for (n, id) in windows.iter().take(250).enumerate() {
        if !wins::occupies(*id, monitor, zone) {
            continue;
        }
        let shot = picture(hwnd(*id), zone.3)?;
        let (l, r) = (zone.0.max(shot.frame.left), zone.2.min(shot.frame.right));
        let mut lit = false;
        for y in zone.1.max(shot.frame.top)..zone.3.min(shot.frame.bottom) {
            for x in l..r {
                let to = (y - zone.1) as usize * w + (x - zone.0) as usize;
                let (sx, sy) = (x - shot.at.x, y - shot.at.y);
                if owner[to] != 0 || sx < 0 || sy < 0 || sx >= shot.w || sy >= shot.h {
                    continue;
                }
                let from = (sy * shot.w + sx) as usize * 4;
                let px = &shot.bgra[from..from + 3];
                lit |= px.iter().any(|c| *c != 0);
                owner[to] = n as u8 + 1;
                bgra[to * 4..to * 4 + 3].copy_from_slice(px);
            }
        }
        // Protected and some accelerated windows give nothing but black.
        if !lit && owner.contains(&(n as u8 + 1)) {
            return None;
        }
        if !owner.contains(&0) {
            break;
        }
    }
    Some(if owner.iter().all(|o| *o == 0) { Strip::default() } else { Strip::of(&bgra, &owner, w) })
}

struct Shot {
    /// Where its first pixel is on the desktop.
    at: POINT,
    /// The window without its invisible borders.
    frame: RECT,
    w: i32,
    h: i32,
    bgra: Vec<u8>,
}

/// The upper part of a window, down to `bottom` on the desktop.
fn picture(w: HWND, bottom: i32) -> Option<Shot> {
    unsafe {
        if IsHungAppWindow(w).as_bool() {
            return None;
        }
        let mut all = RECT::default();
        GetWindowRect(w, &mut all).ok()?;
        let mut frame = all;
        let _ = DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut frame as *mut _ as _, size_of::<RECT>() as u32);
        let (pw, ph) = (all.right - all.left, bottom.min(all.bottom) - all.top);
        if pw <= 0 || ph <= 0 || pw > 16384 || ph > 16384 {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: pw, biHeight: -ph, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let dc = CreateCompatibleDC(None);
        let mut bits: *mut c_void = std::ptr::null_mut();
        let made = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0);
        let bgra = made.ok().and_then(|b| {
            let old = SelectObject(dc, b.into());
            // 2: with what the graphics card has drawn, as in every browser.
            let done = PrintWindow(w, dc, PRINT_WINDOW_FLAGS(2)).as_bool();
            let _ = GdiFlush();
            let copy = (done && !bits.is_null()).then(|| std::slice::from_raw_parts(bits as *const u8, (pw * ph * 4) as usize).to_vec());
            SelectObject(dc, old);
            let _ = DeleteObject(b.into());
            copy
        });
        let _ = DeleteDC(dc);
        Some(Shot { at: POINT { x: all.left, y: all.top }, frame, w: pw, h: ph, bgra: bgra? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const W: usize = 200;

    fn strip(rows: usize, paint: impl Fn(usize, usize) -> (u8, u8)) -> Strip {
        let (mut px, mut own) = (vec![], vec![]);
        for y in 0..rows {
            for x in 0..W {
                let (v, o) = paint(x, y);
                px.extend([v, v, v, 255]);
                own.push(o);
            }
        }
        Strip::of(&px, &own, W)
    }

    #[test]
    fn an_even_surface_is_free() {
        assert!(strip(20, |_, _| (24, 1)).fits(200.0, 20.0));
        // A gradient across, and a line under a title bar.
        assert!(strip(20, |x, _| ((x / 2) as u8, 1)).fits(200.0, 20.0));
        assert!(strip(20, |_, y| (if y == 9 { 200 } else { 24 }, 1)).fits(200.0, 20.0));
        assert!(Strip::default().clear() && Strip::default().fits(5000.0, 50.0) && Strip::default().room(50.0).is_none());
    }
    #[test]
    fn words_leave_the_room_between_them() {
        // Letters 60 pixels to the right of the middle, from row 10 on.
        let s = strip(20, |x, y| (if y >= 10 && x >= 160 && x % 4 < 2 { 230 } else { 24 }, 1));
        assert!(s.fits(200.0, 10.0));
        assert!(s.fits(110.0, 20.0));
        assert!(!s.fits(130.0, 20.0));
        let s = strip(4, |x, _| (if x == 100 { 230 } else { 24 }, 1));
        assert!(!s.fits(8.0, 4.0));
        assert_eq!((s.color, s.room(4.0)), (Some([24; 3]), Some(0.0)));
    }
    #[test]
    fn where_windows_meet_is_no_content() {
        assert!(strip(4, |x, _| if x < 90 { (24, 1) } else { (240, 2) }).fits(200.0, 4.0));
        assert!(strip(4, |x, _| (if x % 4 < 2 { 0 } else { 255 }, 0)).fits(200.0, 4.0));
    }
}
