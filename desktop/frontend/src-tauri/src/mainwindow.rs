// Persist/restore the main window's bounds in settings.json, mirroring detached.rs.
// Hidden (not destroyed) on close, so we save on every Moved/Resized. Single writer
// of windowX/Y/Width/Height in logical px — the frontend resize-saver was removed to
// avoid two writers using different coordinate spaces for the same keys.
//
// Look the main window up with `get_window("main")`. `get_webview_window` finds a
// window only while it holds a single web view, and an open Browser page is a second
// one, so with a page open the main window would look closed.
use crate::bounds::{self, read_logical_bounds, valid_bounds};
use crate::config;
use crate::rt::{AppHandle, WebviewWindow, Window};
use crate::windowplace::{self, Frame};
use serde_json::Value;
use std::sync::Arc;
use tauri::{LogicalPosition, LogicalSize, Manager, PhysicalPosition, WindowEvent};

pub fn attach(win: &WebviewWindow) {
    let app = win.app_handle().clone();
    let bounds_tx = bounds::spawn_bounds_saver(app.clone(), {
        let app = app.clone();
        Arc::new(move || persist_now(&app))
    });
    win.on_window_event(move |event| {
        if matches!(
            event,
            WindowEvent::Moved(_)
                | WindowEvent::Resized(_)
                | WindowEvent::ScaleFactorChanged { .. }
        ) {
            let _ = bounds_tx.try_send(());
        }
    });
}

// Synchronous flush of the current main-window bounds. Called on the debounce
// worker's main-thread hop, and directly on window close + app exit so the last
// position is never lost between settle windows. No-op if the window is gone.
pub fn persist_now(app: &AppHandle) {
    if let Some(win) = app.get_window("main") {
        persist(&win);
    }
}

fn persist(win: &Window) {
    if win.is_fullscreen().unwrap_or(false) {
        return;
    }
    let Some((x, y, w, h)) = read_logical_bounds(win) else {
        return;
    };
    let mut s = config::load_settings();
    let changed = if cfg!(windows) {
        let now = Frame {
            x,
            y,
            w,
            h,
            scale: win.scale_factor().ok(),
        };
        let maximized = win.is_maximized().unwrap_or(false);
        let screen = win.current_monitor().ok().flatten();
        let frame = match (maximized, screen) {
            (true, Some(m)) => {
                windowplace::frame_under_maximized(saved_frame(&s).unwrap_or(now), (&m).into())
            }
            _ => now,
        };
        put_frame(&mut s, frame, true) | put(&mut s, "windowMaximized", maximized.into())
    } else {
        let frame = Frame {
            x,
            y,
            w,
            h,
            scale: None,
        };
        put_frame(&mut s, frame, bounds::positions_supported())
    };
    if changed {
        let _ = config::save_settings(&s);
    }
}

fn put(s: &mut Value, key: &str, value: Value) -> bool {
    let Some(obj) = s.as_object_mut() else {
        return false;
    };
    if obj.get(key) == Some(&value) {
        return false;
    }
    obj.insert(key.into(), value);
    true
}

fn put_frame(s: &mut Value, frame: Frame, keep_position: bool) -> bool {
    let whole = |v: f64| Value::from(v.round() as i64);
    let mut changed = put(s, "windowWidth", whole(frame.w));
    changed |= put(s, "windowHeight", whole(frame.h));
    if keep_position {
        changed |= put(s, "windowX", whole(frame.x));
        changed |= put(s, "windowY", whole(frame.y));
    }
    if let Some(scale) = frame.scale {
        changed |= put(s, "windowScale", scale.into());
    }
    changed
}

/// The saved size and position, when both are there and the size is a usable one.
fn saved_frame(s: &Value) -> Option<Frame> {
    let g = |k: &str| s.get(k).and_then(|v| v.as_i64()).map(|v| v as f64);
    let (w, h) = (g("windowWidth")?, g("windowHeight")?);
    valid_bounds(w, h).then_some(Frame {
        x: g("windowX")?,
        y: g("windowY")?,
        w,
        h,
        scale: s
            .get("windowScale")
            .and_then(|v| v.as_f64())
            .filter(|v| *v > 0.0),
    })
}

pub fn restore(win: &WebviewWindow) {
    let s = config::load_settings();
    if cfg!(windows) {
        restore_on_windows(win, &s);
    } else {
        restore_frame(win, &s);
    }
}

// Position first: arriving on a screen with another scale resizes the window, so
// its size is only right once it is there. Windows may shift a window it rescales,
// hence the second set_position.
fn restore_on_windows(win: &WebviewWindow, s: &Value) {
    let own_scale = win.scale_factor().unwrap_or(1.0);
    let spot = saved_frame(s).and_then(|frame| {
        let spot = windowplace::physical_spot(frame, &windowplace::screens(win), own_scale)?;
        Some((frame, spot))
    });
    if let Some((frame, (x, y))) = spot {
        let spot = PhysicalPosition::new(x.round() as i32, y.round() as i32);
        let _ = win.set_position(spot);
        let _ = win.set_size(LogicalSize::new(frame.w, frame.h));
        let _ = win.set_position(spot);
    } else {
        restore_size_centered(win, s);
    }
    if s.get("windowMaximized").and_then(|v| v.as_bool()) == Some(true) {
        let _ = win.maximize();
    }
}

fn restore_frame(win: &WebviewWindow, s: &Value) {
    match saved_frame(s) {
        Some(f) if position_on_screen(win, f.x, f.y, f.w) => {
            // set_size grows the window from the default frame's top-left corner, so
            // without an explicit position it ends up off-center (or off-screen).
            let _ = win.set_size(LogicalSize::new(f.w, f.h));
            let _ = win.set_position(LogicalPosition::new(f.x, f.y));
        }
        _ => restore_size_centered(win, s),
    }
}

/// For when there is no usable saved position: legacy size-only settings, or a
/// saved spot that's off-screen after a display change.
fn restore_size_centered(win: &WebviewWindow, s: &Value) {
    let g = |k: &str| s.get(k).and_then(|v| v.as_i64());
    let (Some(w), Some(h)) = (g("windowWidth"), g("windowHeight")) else {
        return;
    };
    let (w, h) = (w as f64, h as f64);
    if !valid_bounds(w, h) {
        return;
    }
    let _ = win.set_size(LogicalSize::new(w, h));
    let _ = win.center();
}

/// Guards against restoring a window fully off-screen after a display change.
fn position_on_screen(win: &WebviewWindow, x: f64, y: f64, w: f64) -> bool {
    let Ok(monitors) = win.available_monitors() else {
        return true;
    };
    if monitors.is_empty() {
        return true;
    }
    const MARGIN: f64 = 48.0;
    monitors.iter().any(|m| {
        let scale = m.scale_factor();
        let mp = m.position();
        let ms = m.size();
        let mx0 = mp.x as f64 / scale;
        let my0 = mp.y as f64 / scale;
        let mx1 = mx0 + ms.width as f64 / scale;
        let my1 = my0 + ms.height as f64 / scale;
        x + w - MARGIN > mx0 && x + MARGIN < mx1 && y + MARGIN > my0 && y < my1
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_frame_is_read_back_as_it_was_saved() {
        let mut s = json!({ "theme": "dark" });
        let frame = Frame {
            x: 382.0,
            y: -1060.0,
            w: 1200.0,
            h: 800.0,
            scale: Some(1.25),
        };
        assert!(put_frame(&mut s, frame, true));
        assert_eq!(saved_frame(&s), Some(frame));
        assert_eq!(s["theme"], "dark");
        assert!(!put_frame(&mut s, frame, true));
    }

    #[test]
    fn a_frame_without_a_scale_leaves_the_settings_as_they_always_were() {
        let mut s = json!({});
        let frame = Frame {
            x: 10.4,
            y: 20.6,
            w: 1200.0,
            h: 800.0,
            scale: None,
        };
        put_frame(&mut s, frame, true);
        assert_eq!(
            s,
            json!({ "windowWidth": 1200, "windowHeight": 800, "windowX": 10, "windowY": 21 })
        );
    }

    #[test]
    fn a_size_alone_or_an_unusable_one_is_no_frame() {
        assert_eq!(
            saved_frame(&json!({ "windowWidth": 1200, "windowHeight": 800 })),
            None
        );
        let tiny = json!({ "windowWidth": 10, "windowHeight": 8, "windowX": 0, "windowY": 0 });
        assert_eq!(saved_frame(&tiny), None);
    }

    fn rust_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                rust_files(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }

    #[test]
    fn the_main_window_is_never_looked_up_in_a_way_a_browser_page_hides() {
        let mut files = Vec::new();
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        rust_files(&src, &mut files);
        let lookup = concat!("app.get_webview_", "window(\"main\")");
        let found: Vec<_> = files
            .iter()
            .filter(|f| std::fs::read_to_string(f).unwrap().contains(lookup))
            .collect();
        assert!(files.len() > 100);
        assert!(found.is_empty(), "use get_window(\"main\") in {found:?}");
    }
}
