// Where a window goes on a desktop whose screens don't share one scale.
//
// Windows lays its screens out in physical pixels and has no logical desktop: a
// saved logical position only means something with the scale it was read at, and
// set_position(Logical) uses the scale of the screen the window is on, not of the
// one it is going to. macOS and Linux place windows in logical coordinates that
// span every screen, so only Windows needs this.
use crate::rt::WebviewWindow;
use tauri::Monitor;

const MARGIN: f64 = 48.0;

/// A screen's rectangle in physical pixels, and its scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub scale: f64,
}

/// A window's logical bounds, and the scale they were read at when known.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub scale: Option<f64>,
}

impl From<&Monitor> for Screen {
    fn from(m: &Monitor) -> Self {
        Screen {
            x: m.position().x as f64,
            y: m.position().y as f64,
            w: m.size().width as f64,
            h: m.size().height as f64,
            scale: m.scale_factor(),
        }
    }
}

impl Screen {
    fn shows(&self, x: f64, y: f64, w: f64) -> bool {
        let margin = MARGIN * self.scale;
        x + w - margin > self.x
            && x + margin < self.x + self.w
            && y + margin > self.y
            && y < self.y + self.h
    }

    fn holds(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

pub fn screens(win: &WebviewWindow) -> Vec<Screen> {
    win.available_monitors()
        .map(|all| all.iter().map(Screen::from).collect())
        .unwrap_or_default()
}

/// The physical position a frame was saved at, or None when no screen shows it.
/// A frame saved without its scale is tried at the window's own first, then at
/// that of each screen it could have been on.
pub fn physical_spot(frame: Frame, screens: &[Screen], own_scale: f64) -> Option<(f64, f64)> {
    let at = |scale: f64| (frame.x * scale, frame.y * scale, frame.w * scale);
    if let Some(scale) = frame.scale {
        let (x, y, w) = at(scale);
        return (screens.is_empty() || screens.iter().any(|s| s.shows(x, y, w))).then_some((x, y));
    }
    if screens.is_empty() {
        return Some((frame.x * own_scale, frame.y * own_scale));
    }
    std::iter::once(own_scale)
        .chain(screens.iter().map(|s| s.scale))
        .find_map(|scale| {
            let (x, y, w) = at(scale);
            screens
                .iter()
                .any(|s| s.scale == scale && s.shows(x, y, w))
                .then_some((x, y))
        })
}

/// The frame a window maximized on `screen` goes back to: the one it had, or, when
/// that is on another screen, the same size on this one, so that restoring it
/// first and maximizing it after always fills the right screen.
pub fn frame_under_maximized(had: Frame, screen: Screen) -> Frame {
    let scale = had.scale.unwrap_or(screen.scale);
    let middle = ((had.x + had.w / 2.0) * scale, (had.y + had.h / 2.0) * scale);
    if had.scale.is_some() && screen.holds(middle.0, middle.1) {
        return had;
    }
    let (left, top) = (screen.x / screen.scale, screen.y / screen.scale);
    let (across, down) = (screen.w / screen.scale, screen.h / screen.scale);
    Frame {
        x: left + ((across - had.w) / 2.0).max(0.0),
        y: top + ((down - had.h) / 2.0).max(0.0),
        w: had.w,
        h: had.h,
        scale: Some(screen.scale),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A 125% main screen, a 100% one above it and a 100% one to its right.
    const MAIN: Screen = Screen {
        x: 0.0,
        y: 0.0,
        w: 2560.0,
        h: 1440.0,
        scale: 1.25,
    };
    const ABOVE: Screen = Screen {
        x: 352.0,
        y: -1080.0,
        w: 1920.0,
        h: 1080.0,
        scale: 1.0,
    };
    const RIGHT: Screen = Screen {
        x: 2560.0,
        y: 0.0,
        w: 1920.0,
        h: 1080.0,
        scale: 1.0,
    };
    const DESK: [Screen; 3] = [MAIN, ABOVE, RIGHT];

    fn frame(x: f64, y: f64, w: f64, h: f64, scale: Option<f64>) -> Frame {
        Frame { x, y, w, h, scale }
    }

    #[test]
    fn a_window_goes_back_to_a_screen_scaled_unlike_the_main_one() {
        let saved = frame(382.0, -1060.0, 1200.0, 800.0, Some(1.0));
        assert_eq!(physical_spot(saved, &DESK, 1.25), Some((382.0, -1060.0)));
        let saved = frame(2700.0, 100.0, 1200.0, 800.0, Some(1.0));
        assert_eq!(physical_spot(saved, &DESK, 1.25), Some((2700.0, 100.0)));
    }

    #[test]
    fn a_window_goes_back_to_the_main_screen_at_its_own_scale() {
        let saved = frame(160.0, 80.0, 1200.0, 800.0, Some(1.25));
        assert_eq!(physical_spot(saved, &DESK, 1.25), Some((200.0, 100.0)));
    }

    #[test]
    fn a_position_saved_before_scales_were_is_read_at_the_screen_it_fits() {
        let above = frame(382.0, -1088.0, 1920.0, 1009.0, None);
        assert_eq!(
            physical_spot(above, &[MAIN, RIGHT, ABOVE], 1.25),
            Some((382.0, -1088.0))
        );
        let main = frame(160.0, 80.0, 1200.0, 800.0, None);
        assert_eq!(physical_spot(main, &DESK, 1.25), Some((200.0, 100.0)));
    }

    #[test]
    fn a_saved_scale_settles_which_of_two_screens_a_position_is_on() {
        let laptop = Screen {
            x: 0.0,
            y: 0.0,
            w: 1920.0,
            h: 1080.0,
            scale: 1.0,
        };
        let beside = Screen {
            x: 1920.0,
            y: 0.0,
            w: 3840.0,
            h: 2160.0,
            scale: 1.5,
        };
        let desk = [laptop, beside];
        let on_laptop = frame(1400.0, 60.0, 900.0, 700.0, Some(1.0));
        assert_eq!(physical_spot(on_laptop, &desk, 1.0), Some((1400.0, 60.0)));
        let on_beside = frame(1400.0, 60.0, 900.0, 700.0, Some(1.5));
        assert_eq!(physical_spot(on_beside, &desk, 1.0), Some((2100.0, 90.0)));
    }

    #[test]
    fn a_position_no_screen_shows_is_dropped() {
        let gone = frame(382.0, -1060.0, 1200.0, 800.0, Some(1.0));
        assert_eq!(physical_spot(gone, &[MAIN, RIGHT], 1.25), None);
        let gone = frame(382.0, -1060.0, 1200.0, 800.0, None);
        assert_eq!(physical_spot(gone, &[MAIN, RIGHT], 1.25), None);
    }

    #[test]
    fn a_position_is_kept_when_the_screens_cannot_be_listed() {
        let saved = frame(100.0, 40.0, 1200.0, 800.0, Some(1.5));
        assert_eq!(physical_spot(saved, &[], 1.0), Some((150.0, 60.0)));
        let saved = frame(100.0, 40.0, 1200.0, 800.0, None);
        assert_eq!(physical_spot(saved, &[], 1.25), Some((125.0, 50.0)));
    }

    #[test]
    fn a_maximized_window_keeps_the_frame_it_had_on_that_screen() {
        let had = frame(400.0, -1000.0, 1200.0, 800.0, Some(1.0));
        assert_eq!(frame_under_maximized(had, ABOVE), had);
    }

    #[test]
    fn a_window_maximized_on_another_screen_comes_back_on_that_one() {
        let had = frame(160.0, 80.0, 1200.0, 800.0, Some(1.25));
        let under = frame_under_maximized(had, ABOVE);
        assert_eq!(under, frame(712.0, -940.0, 1200.0, 800.0, Some(1.0)));
        assert!(ABOVE.holds(under.x, under.y));
    }

    #[test]
    fn a_window_bigger_than_the_screen_it_is_maximized_on_starts_at_its_corner() {
        let had = frame(0.0, 0.0, 2000.0, 1100.0, Some(1.25));
        let under = frame_under_maximized(had, ABOVE);
        assert_eq!((under.x, under.y), (352.0, -1080.0));
    }
}
