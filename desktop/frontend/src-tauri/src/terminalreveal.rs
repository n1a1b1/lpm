// `lpm focus` brings the app forward on one terminal tab, as the phone's
// Show on <computer> does (remote/open_tab.rs):
//
//   reveal_terminal <project> <terminalId>  → {ok}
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

pub fn cmd_reveal_terminal(args: &[String], app: &AppHandle) -> String {
    let (positional, _) = crate::socketsrv::parse_options(args);
    let [project, id, ..] = positional.as_slice() else {
        return failure("usage: reveal_terminal <project> <terminalId>");
    };
    if project.is_empty() || !plain_id(id) {
        return failure("usage: reveal_terminal <project> <terminalId>");
    }
    if crate::sys::headless() || app.get_webview_window("main").is_none() {
        return failure("There's no app window on this machine to show it in.");
    }
    crate::lifecycle::show_main(app);
    let _ = app.emit(
        "remote-reveal-terminal",
        json!({ "project": project, "id": id }),
    );
    json!({ "ok": true }).to_string()
}

#[cfg(test)]
mod tests {
    use super::plain_id;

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
