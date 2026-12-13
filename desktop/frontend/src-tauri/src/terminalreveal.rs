// `lpm focus` brings the app forward on one terminal tab, as the phone's
// Show on <computer> does (remote/open_tab.rs):
//
//   reveal_terminal <project> <terminalId> [--no-raise]  → {ok}
//
// --no-raise switches the tab without showing or focusing the window, so a
// helper can keep the main window in step while the user types elsewhere.
//
// Local socket only: not in socketsrv's remote_allowed list.

use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

fn failure(error: impl Into<String>) -> String {
    json!({ "ok": false, "error": error.into() }).to_string()
}

fn plain_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn raises_window(options: &std::collections::HashMap<String, String>) -> bool {
    !options.contains_key("no-raise")
}

pub fn cmd_reveal_terminal(args: &[String], app: &AppHandle) -> String {
    let (positional, options) = crate::socketsrv::parse_options(args);
    let [project, id, ..] = positional.as_slice() else {
        return failure("usage: reveal_terminal <project> <terminalId> [--no-raise]");
    };
    if project.is_empty() || !plain_id(id) {
        return failure("usage: reveal_terminal <project> <terminalId> [--no-raise]");
    }
    if crate::sys::headless() || app.get_webview_window("main").is_none() {
        return failure("There's no app window on this machine to show it in.");
    }
    if raises_window(&options) {
        crate::lifecycle::show_main(app);
    }
    let _ = app.emit(
        "remote-reveal-terminal",
        json!({ "project": project, "id": id }),
    );
    json!({ "ok": true }).to_string()
}

#[cfg(test)]
mod tests {
    use super::{plain_id, raises_window};
    use crate::socketsrv::parse_options;

    #[test]
    fn no_raise_keeps_the_window_where_it_is() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let (pos, opts) = parse_options(&args(&["proj", "proj-1"]));
        assert_eq!(pos, ["proj", "proj-1"]);
        assert!(raises_window(&opts));
        let (pos, opts) = parse_options(&args(&["proj", "proj-1", "--no-raise"]));
        assert_eq!(pos, ["proj", "proj-1"]);
        assert!(!raises_window(&opts));
    }

    #[test]
    fn terminal_ids_are_plain_tokens() {
        assert!(plain_id("lpm-1"));
        assert!(plain_id("a1b2_c3.d"));
        assert!(!plain_id(""));
        assert!(!plain_id("lpm-1; rm -rf"));
        assert!(!plain_id("../x"));
        assert!(!plain_id(&"a".repeat(129)));
    }
}
