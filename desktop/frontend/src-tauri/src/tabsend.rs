//! `lpm send`: hands a prompt to an open agent tab, as the phone's queuePrompt
//! does (remote/queued.rs). The window that owns the tabs finds it by id or by
//! its name in the strip (sendRequest.ts); the prompt then waits in Send later
//! and goes out at once, or when the agent's turn ends.
//!
//!   send_prompt --request-hex=JSON  → {ok, result, tab, name, project, id | tabs}
//!
//! Local socket only: not in socketsrv's remote_allowed list.
use crate::pty::PtyState;
use crate::send_later::{self, SendLaterStore};
use crate::send_later_model::{NewPrompt, KIND_DONE};
use crate::status::StatusStore;
use crate::sys::MACHINE;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;
use tauri::{AppHandle, Manager};

const EVENT: &str = "send-tab-request";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Ask {
    /// A tab's id or its name.
    tab: String,
    project: String,
    /// `project` was asked for, rather than inferred.
    named: bool,
    text: String,
}

pub fn cmd_send_prompt(args: &[String], store: &StatusStore, app: &AppHandle) -> String {
    let (_, options) = crate::socketsrv::parse_options(args);
    let Some(ask) = options
        .get("request")
        .and_then(|r| serde_json::from_str::<Ask>(r).ok())
    else {
        return "ERROR: usage: send_prompt --request-hex=<JSON>".into();
    };
    if ask.text.trim().is_empty() {
        return json!({ "ok": false, "result": "blank" }).to_string();
    }
    if crate::sys::headless() || app.get_webview_window("main").is_none() {
        return format!("ERROR: open the lpm app on your {MACHINE} to send to a tab");
    }
    let wanted = ask.tab.trim();
    let ptys = app.state::<PtyState>();
    let Some((project, tab, live)) = crate::tab_requests::tab_target(
        wanted,
        store.current_pane(wanted),
        &ask.project,
        ask.named,
        |id| crate::pty::project_of(&ptys, id),
    ) else {
        return json!({ "ok": false, "result": "noProject" }).to_string();
    };
    let request = json!({ "project": project, "tab": tab, "live": live });
    let Some(mut answer) = crate::tab_requests::ask(app, EVENT, request).filter(Value::is_object)
    else {
        return "ERROR: lpm's window didn't answer".into();
    };
    answer["project"] = json!(project);
    if answer["result"] == json!("found") {
        let queued = send_later::send_later_add(
            app.clone(),
            app.state::<Arc<SendLaterStore>>(),
            prompt(&project, &answer, &ask.text),
        );
        answer = sent(answer, queued.map(|item| item.id));
    }
    answer.to_string()
}

/// The prompt for the tab the window found: Send later's "done" kind, which
/// goes out as soon as the agent isn't mid-turn.
fn prompt(project: &str, found: &Value, text: &str) -> NewPrompt {
    let field = |k: &str| found[k].as_str().unwrap_or_default().to_string();
    NewPrompt {
        project_name: project.to_string(),
        history_key: field("key"),
        terminal_label: field("name"),
        agent: field("agent"),
        text: text.to_string(),
        images: Default::default(),
        due_at: chrono::Utc::now().timestamp_millis(),
        kind: KIND_DONE.into(),
        repeat_ms: 0,
        after: None,
    }
}

fn sent(mut answer: Value, queued: Result<String, String>) -> Value {
    if let Some(map) = answer.as_object_mut() {
        map.remove("key");
        map.remove("agent");
    }
    match queued {
        Ok(id) => {
            answer["result"] = json!("queued");
            answer["id"] = json!(id);
        }
        Err(error) => {
            answer["ok"] = json!(false);
            answer["result"] = json!("refused");
            answer["error"] = json!(error);
        }
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found() -> Value {
        json!({ "ok": true, "result": "found", "tab": "t2", "name": "Builder",
            "key": "k-2", "agent": "claude", "project": "api" })
    }

    #[test]
    fn the_prompt_goes_to_the_tabs_lasting_key_as_a_done_prompt() {
        let p = prompt("api", &found(), "run the tests");
        assert_eq!(
            (
                p.project_name.as_str(),
                p.history_key.as_str(),
                p.terminal_label.as_str()
            ),
            ("api", "k-2", "Builder")
        );
        assert_eq!((p.agent.as_str(), p.kind.as_str()), ("claude", KIND_DONE));
        assert_eq!(p.text, "run the tests");
    }

    #[test]
    fn says_whether_the_prompt_was_queued() {
        let ok = sent(found(), Ok("p-1".into()));
        assert_eq!(
            (ok["result"].as_str(), ok["id"].as_str()),
            (Some("queued"), Some("p-1"))
        );
        assert!(ok.get("key").is_none() && ok.get("agent").is_none());
        let no = sent(found(), Err("another lpm sends".into()));
        assert_eq!(no["ok"], json!(false));
        assert_eq!(no["result"], json!("refused"));
        assert_eq!(no["error"], json!("another lpm sends"));
    }
}
