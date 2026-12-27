//! The frames of other programs' windows: what their title bars are made of, how dark these are and how round the
//! corners. Windows paints all of it; it only has to be asked, once for each window.
//!
//! Which attributes to ask for, and in what way, was learnt from Mica For Everyone (MIT licence).
//! <https://github.com/MicaForEveryone/MicaForEveryone>
use crate::util::{hwnd, reg_u32};
use std::collections::HashMap;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::WindowsAndMessaging::IsWindow;

/// What a frame should be like. `None` leaves that part to the program.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dress {
    /// A `DWM_SYSTEMBACKDROP_TYPE`.
    pub material: Option<i32>,
    /// A `DWM_WINDOW_CORNER_PREFERENCE`.
    pub corners: Option<i32>,
    pub dark: bool,
}
impl Dress {
    fn parts(self) -> [(DWMWINDOWATTRIBUTE, Option<i32>); 3] {
        [(DWMWA_SYSTEMBACKDROP_TYPE, self.material), (DWMWA_WINDOW_CORNER_PREFERENCE, self.corners), (DWMWA_USE_IMMERSIVE_DARK_MODE, self.dark.then_some(1))]
    }
}

struct Frame {
    dress: Dress,
    /// How it was before the first change, in the order of `parts`.
    was: [i32; 3],
}
/// The windows that look different because of us.
#[derive(Default)]
pub struct Frames(HashMap<isize, Frame>);

impl Frames {
    /// Give these windows their look. Whatever was changed before and should not be any more goes back.
    pub fn dress(&mut self, windows: impl Iterator<Item = (isize, Dress)>) {
        self.0.retain(|h, _| unsafe { IsWindow(Some(hwnd(*h))) }.as_bool());
        for (h, dress) in windows {
            let known = self.0.get(&h).map(|f| f.dress).unwrap_or_default();
            if dress == known {
                continue;
            }
            let was = self.0.get(&h).map_or_else(|| Dress::default().parts().map(|(a, _)| get(hwnd(h), a)), |f| f.was);
            for (((attribute, new), (_, old)), was) in dress.parts().into_iter().zip(known.parts()).zip(was) {
                if new != old {
                    set(hwnd(h), attribute, new.unwrap_or(was));
                }
            }
            if dress == Dress::default() {
                self.0.remove(&h);
            } else {
                self.0.insert(h, Frame { dress, was });
            }
        }
    }
    /// Every window as it was.
    pub fn give_back(&mut self) {
        let all: Vec<isize> = self.0.keys().copied().collect();
        self.dress(all.into_iter().map(|h| (h, Dress::default())));
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
/// Whether programs should be dark, which is a different choice in Windows than that of the taskbar.
pub fn dark_programs() -> bool {
    reg_u32(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme") == Some(0)
}

/// 0 stands for the default in each of them, also when Windows does not tell.
fn get(h: HWND, a: DWMWINDOWATTRIBUTE) -> i32 {
    let mut v = 0i32;
    match unsafe { DwmGetWindowAttribute(h, a, &mut v as *mut _ as _, 4) } {
        Ok(()) => v,
        Err(_) => 0,
    }
}
/// A window of an administrator refuses, and stays as it is.
fn set(h: HWND, a: DWMWINDOWATTRIBUTE, v: i32) {
    let _ = unsafe { DwmSetWindowAttribute(h, a, &v as *const _ as _, 4) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::*;

    /// A window gets its look, may change it, and is in the end as it was.
    #[test]
    fn there_and_back() {
        unsafe {
            let h = CreateWindowExW(Default::default(), w!("STATIC"), w!("frame"), WS_OVERLAPPEDWINDOW, 0, 0, 200, 100, None, None, None, None).unwrap();
            let id = h.0 as isize;
            let now = || Dress::default().parts().map(|(a, _)| get(h, a));
            set(h, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUNDSMALL.0);
            let before = now();
            let mut f = Frames::default();
            let mica = Dress { material: Some(DWMSBT_MAINWINDOW.0), corners: Some(DWMWCP_DONOTROUND.0), dark: true };
            f.dress([(id, mica)].into_iter());
            assert_eq!(f.0[&id].was, before);
            let dressed = now();
            f.dress([(id, Dress { corners: None, ..mica })].into_iter());
            assert_eq!(now()[1], before[1]);
            println!("{before:?} {dressed:?}");
            f.give_back();
            assert_eq!(now(), before);
            assert!(f.is_empty());
            DestroyWindow(h).unwrap();
            // One that is gone is nobody's any more.
            f.dress([(id, mica)].into_iter());
            f.dress(std::iter::empty());
            assert!(f.is_empty());
        }
    }
}
