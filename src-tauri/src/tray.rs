//! brausa's icon in the menu bar (macOS) or the tray (Windows, Linux).
//!
//! A click opens brausa over the whole screen; another click puts it away again.
//! While it covers the screen, dragging files out over the top edge (towards the
//! icon) hides brausa, so they can be dropped wherever they belong.
//!
//! Files dropped on brausa's Dock icon (macOS) land in the Ablage (the tray at the
//! bottom of the window); the menu-bar icon itself cannot take drops (the tray
//! library offers no drop target).

use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Runtime};

/// brausa was opened from the icon and covers the screen.
static COVERING: AtomicBool = AtomicBool::new(false);

pub fn setup<R: Runtime>(app: &tauri::App<R>) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "tray-open", crate::tr!("brausa öffnen", "Open brausa"), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "tray-quit", crate::tr!("brausa beenden", "Quit brausa"), true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    TrayIconBuilder::with_id("brausa")
        .icon(tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?)
        // Not a template: the light screen keeps the black cat the same in light and dark menu bars.
        .icon_as_template(false)
        .tooltip("brausa")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "tray-open" => show(app, false),
            "tray-quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                toggle(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Open over the whole screen, or put away when it is open that way or in full screen already.
pub fn toggle<R: Runtime>(app: &AppHandle<R>) {
    let Some(w) = app.get_webview_window("main") else { return };
    let visible = w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false);
    // Also in full screen (the green button, or a page's full-screen button) while brausa is in
    // front: the icon puts brausa away. In front of it is another app: brausa comes back.
    let full = COVERING.load(Ordering::SeqCst) || (mac::native_fullscreen(&w) && w.is_focused().unwrap_or(false));
    if visible && full {
        hide(app);
    } else {
        show(app, true);
    }
}

fn show<R: Runtime>(app: &AppHandle<R>, cover: bool) {
    let Some(w) = app.get_webview_window("main") else { return };
    // In full screen already: only brought to the front.
    let cover = cover && !mac::native_fullscreen(&w);
    let fade = cover && !COVERING.load(Ordering::SeqCst);
    if fade {
        // Comes in softly, as windows did in Aqua (the page zooms in from the icon, see App.svelte).
        mac::set_alpha(&w, 0.0);
    }
    if !COVERING.load(Ordering::SeqCst) {
        // Covers the screen whose menu bar was clicked.
        if let Some(win) = app.get_window("main") {
            crate::screen::to_pointer_screen(&win);
        }
    }
    let _ = w.unminimize();
    let _ = w.show();
    if cover {
        // macOS: without a separate space, the menu bar stays reachable (it slides in at the top).
        let _ = w.set_simple_fullscreen(true);
        COVERING.store(true, Ordering::SeqCst);
        let _ = app.emit("tray-cover", true);
    }
    let _ = w.set_focus();
    if fade {
        fade_to(app, 0.0, 1.0, || {});
    }
}

/// How long brausa takes to come and go when opened from the icon.
const FADE_MS: u64 = 200;

/// The window's opacity from `from` to `to` (macOS; elsewhere only the wait), then `done`,
/// all on the main thread.
fn fade_to<R: Runtime>(app: &AppHandle<R>, from: f64, to: f64, done: impl FnOnce() + Send + 'static) {
    let app = app.clone();
    std::thread::spawn(move || {
        const STEPS: u64 = 12;
        for i in 1..=STEPS {
            std::thread::sleep(std::time::Duration::from_millis(FADE_MS / STEPS));
            // Ease out: fast at first, gently at the end.
            let t = i as f64 / STEPS as f64;
            let a = from + (to - from) * (1.0 - (1.0 - t).powi(2));
            let h = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(w) = h.get_webview_window("main") {
                    mac::set_alpha(&w, a);
                }
            });
        }
        let _ = app.run_on_main_thread(done);
    });
}

/// Put brausa away (after a click on the icon or the cat, or while files are dragged out of it):
/// it shrinks and fades towards the icon first, as in Aqua.
pub fn hide<R: Runtime>(app: &AppHandle<R>) {
    let Some(w) = app.get_webview_window("main") else { return };
    if !COVERING.swap(false, Ordering::SeqCst) {
        return put_away(app, &w);
    }
    let _ = app.emit("tray-cover", false);
    let h = app.clone();
    fade_to(app, 1.0, 0.0, move || {
        if let Some(w) = h.get_webview_window("main") {
            let _ = w.set_simple_fullscreen(false);
            put_away(&h, &w);
            mac::set_alpha(&w, 1.0);
        }
    });
}

fn put_away<R: Runtime>(app: &AppHandle<R>, w: &tauri::WebviewWindow<R>) {
    #[cfg(target_os = "macos")]
    {
        let _ = w;
        let _ = app.hide();
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        let _ = w.hide();
    }
}

/// The height the screen keeps free at its top (the camera notch of newer MacBooks), in points:
/// brausa covering the screen keeps its bar below it. 0 elsewhere.
pub fn top_inset<R: Runtime>(app: &AppHandle<R>) -> f64 {
    app.get_webview_window("main").map(|w| mac::top_inset(&w)).unwrap_or(0.0)
}

#[cfg(target_os = "macos")]
mod mac {
    use objc2::encode::{Encode, Encoding};
    use objc2::msg_send;
    use objc2::runtime::{AnyObject, Bool};
    use tauri::Runtime;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Insets {
        top: f64,
        left: f64,
        bottom: f64,
        right: f64,
    }
    unsafe impl Encode for Insets {
        const ENCODING: Encoding = Encoding::Struct("NSEdgeInsets", &[f64::ENCODING, f64::ENCODING, f64::ENCODING, f64::ENCODING]);
    }

    fn ns_window<R: Runtime>(w: &tauri::WebviewWindow<R>) -> Option<&AnyObject> {
        let p = w.ns_window().ok()? as *const AnyObject;
        // Safety: the pointer is the window's live NSWindow (called on the main thread).
        unsafe { p.as_ref() }
    }

    /// The window is in macOS full screen right now (its own space). Asked of the window itself:
    /// the state tao keeps can lag behind after leaving full screen.
    pub fn native_fullscreen<R: Runtime>(w: &tauri::WebviewWindow<R>) -> bool {
        const FULL_SCREEN: usize = 1 << 14;
        let Some(nw) = ns_window(w) else { return w.is_fullscreen().unwrap_or(false) };
        let mask: usize = unsafe { msg_send![nw, styleMask] };
        mask & FULL_SCREEN != 0
    }

    pub fn set_alpha<R: Runtime>(w: &tauri::WebviewWindow<R>, a: f64) {
        if let Some(nw) = ns_window(w) {
            unsafe {
                let _: () = msg_send![nw, setAlphaValue: a];
            }
        }
    }

    pub fn top_inset<R: Runtime>(w: &tauri::WebviewWindow<R>) -> f64 {
        let Some(nw) = ns_window(w) else { return 0.0 };
        unsafe {
            let screen: *const AnyObject = msg_send![nw, screen];
            let Some(screen) = screen.as_ref() else { return 0.0 };
            // macOS 12 and later.
            let has: Bool = msg_send![screen, respondsToSelector: objc2::sel!(safeAreaInsets)];
            if !has.as_bool() {
                return 0.0;
            }
            let i: Insets = msg_send![screen, safeAreaInsets];
            i.top
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod mac {
    use tauri::Runtime;
    pub fn set_alpha<R: Runtime>(_: &tauri::WebviewWindow<R>, _: f64) {}
    pub fn native_fullscreen<R: Runtime>(w: &tauri::WebviewWindow<R>) -> bool {
        w.is_fullscreen().unwrap_or(false)
    }
    pub fn top_inset<R: Runtime>(_: &tauri::WebviewWindow<R>) -> f64 {
        0.0
    }
}

pub fn covering() -> bool {
    COVERING.load(Ordering::SeqCst)
}
