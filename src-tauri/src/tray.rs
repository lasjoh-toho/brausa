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

/// Open over the whole screen, or put away when it is open that way already.
pub fn toggle<R: Runtime>(app: &AppHandle<R>) {
    let Some(w) = app.get_window("main") else { return };
    let visible = w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false);
    if visible && COVERING.load(Ordering::SeqCst) {
        hide(app);
    } else {
        show(app, true);
    }
}

fn show<R: Runtime>(app: &AppHandle<R>, cover: bool) {
    let Some(w) = app.get_window("main") else { return };
    let _ = w.unminimize();
    let _ = w.show();
    if cover {
        // macOS: without a separate space, the menu bar stays reachable (it slides in at the top).
        let _ = w.set_simple_fullscreen(true);
        COVERING.store(true, Ordering::SeqCst);
        let _ = app.emit("tray-cover", true);
    }
    let _ = w.set_focus();
}

/// Put brausa away (after a click on the icon, or while files are dragged out of it).
pub fn hide<R: Runtime>(app: &AppHandle<R>) {
    let Some(w) = app.get_window("main") else { return };
    if COVERING.swap(false, Ordering::SeqCst) {
        let _ = w.set_simple_fullscreen(false);
        let _ = app.emit("tray-cover", false);
    }
    #[cfg(target_os = "macos")]
    let _ = app.hide();
    #[cfg(not(target_os = "macos"))]
    let _ = w.hide();
}

pub fn covering() -> bool {
    COVERING.load(Ordering::SeqCst)
}
