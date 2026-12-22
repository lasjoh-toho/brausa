//! brausa opens on the screen where it was asked for: the one with the mouse pointer.
//!
//! A click on the Dock / taskbar icon or on the menu-bar icon happens on the screen
//! the person is looking at, so the pointer marks it. On start, on a click on the Dock
//! icon while brausa runs (macOS), and before covering the screen from the menu-bar
//! icon, the main window moves there unless it is there already.
//!
//! Units: on macOS all screens share one space of points, but tao reports monitors in
//! pixels of their own scale and the pointer in pixels of the main screen's scale, so
//! everything is turned back into points. Windows and Linux use one pixel space.

use tauri::{Monitor, Runtime, Window};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

/// Where a window of size `w`×`h` goes when it moves onto a screen whose free area is
/// `area`: centred, and no bigger than the area. `None` when the window's middle is on
/// `screen` already.
pub fn placement(screen: Rect, area: Rect, win: Rect) -> Option<Rect> {
    if screen.contains(win.x + win.w / 2.0, win.y + win.h / 2.0) {
        return None;
    }
    let (w, h) = (win.w.min(area.w), win.h.min(area.h));
    Some(Rect { x: area.x + (area.w - w) / 2.0, y: area.y + (area.h - h) / 2.0, w, h })
}

fn unit(m: &Monitor) -> f64 {
    if cfg!(target_os = "macos") { m.scale_factor() } else { 1.0 }
}

fn screen_rect(m: &Monitor) -> Rect {
    let s = unit(m);
    let (p, z) = (m.position(), m.size());
    Rect { x: p.x as f64 / s, y: p.y as f64 / s, w: z.width as f64 / s, h: z.height as f64 / s }
}

fn area_rect(m: &Monitor) -> Rect {
    let s = unit(m);
    let a = m.work_area();
    Rect { x: a.position.x as f64 / s, y: a.position.y as f64 / s, w: a.size.width as f64 / s, h: a.size.height as f64 / s }
}

/// Moves the window onto the screen with the mouse pointer (not while it is in full screen).
pub fn to_pointer_screen<R: Runtime>(win: &Window<R>) {
    if win.is_fullscreen().unwrap_or(false) {
        return;
    }
    let Ok(c) = win.cursor_position() else { return };
    let cs = if cfg!(target_os = "macos") {
        win.primary_monitor().ok().flatten().map(|m| m.scale_factor()).unwrap_or(1.0)
    } else {
        1.0
    };
    let (cx, cy) = (c.x / cs, c.y / cs);
    let monitors = win.available_monitors().unwrap_or_default();
    let Some(target) = monitors.iter().find(|m| screen_rect(m).contains(cx, cy)) else { return };
    let (Ok(p), Ok(z)) = (win.outer_position(), win.outer_size()) else { return };
    let ws = if cfg!(target_os = "macos") { win.scale_factor().unwrap_or(1.0) } else { 1.0 };
    let now = Rect { x: p.x as f64 / ws, y: p.y as f64 / ws, w: z.width as f64 / ws, h: z.height as f64 / ws };
    let Some(to) = placement(screen_rect(target), area_rect(target), now) else { return };
    if win.is_maximized().unwrap_or(false) {
        let _ = win.unmaximize();
    }
    #[cfg(target_os = "macos")]
    {
        // On the main thread the frame is set right away, so that covering the screen
        // straight afterwards (tray.rs) finds the window on its new screen.
        let top = win.primary_monitor().ok().flatten().map(|m| screen_rect(&m)).map(|r| r.y + r.h);
        if let (Some(top), Some(_)) = (top, objc2::MainThreadMarker::new()) {
            if mac::set_frame(win, to, top) {
                return;
            }
        }
        let _ = win.set_size(tauri::LogicalSize::new(to.w, to.h));
        let _ = win.set_position(tauri::LogicalPosition::new(to.x, to.y));
    }
    #[cfg(not(target_os = "macos"))]
    {
        if to.w < now.w || to.h < now.h {
            let _ = win.set_size(tauri::PhysicalSize::new(to.w as u32, to.h as u32));
        }
        let _ = win.set_position(tauri::PhysicalPosition::new(to.x as i32, to.y as i32));
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use super::Rect;
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    use tauri::{Runtime, Window};

    /// Sets the window's frame (`to` in points from the top left of the main screen,
    /// whose height is `top`). Cocoa counts from the bottom left.
    pub fn set_frame<R: Runtime>(win: &Window<R>, to: Rect, top: f64) -> bool {
        let Ok(p) = win.ns_window() else { return false };
        // Safety: the window's live NSWindow, used on the main thread (checked by the caller).
        let Some(nw) = (unsafe { (p as *const AnyObject).as_ref() }) else { return false };
        let frame = NSRect::new(NSPoint::new(to.x, top - (to.y + to.h)), NSSize::new(to.w, to.h));
        unsafe {
            let _: () = msg_send![nw, setFrame: frame, display: true];
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: Rect = Rect { x: 0.0, y: 0.0, w: 1512.0, h: 982.0 };
    const RIGHT: Rect = Rect { x: 1512.0, y: -200.0, w: 2560.0, h: 1440.0 };

    #[test]
    fn stays_when_on_that_screen() {
        let win = Rect { x: 100.0, y: 60.0, w: 1360.0, h: 860.0 };
        assert_eq!(placement(LEFT, LEFT, win), None);
    }

    #[test]
    fn moves_centred_onto_the_other_screen() {
        let win = Rect { x: 100.0, y: 60.0, w: 1360.0, h: 860.0 };
        let area = Rect { x: 1512.0, y: -175.0, w: 2560.0, h: 1340.0 };
        let to = placement(RIGHT, area, win).unwrap();
        assert_eq!(to, Rect { x: 1512.0 + 600.0, y: -175.0 + 240.0, w: 1360.0, h: 860.0 });
    }

    #[test]
    fn shrinks_to_a_smaller_screen() {
        let win = Rect { x: 1600.0, y: 0.0, w: 2000.0, h: 1200.0 };
        let area = Rect { x: 0.0, y: 25.0, w: 1512.0, h: 900.0 };
        let to = placement(LEFT, area, win).unwrap();
        assert_eq!(to, Rect { x: 0.0, y: 25.0, w: 1512.0, h: 900.0 });
    }
}
