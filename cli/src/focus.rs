//! `lpm focus [project] [--pane ID] [--no-raise]` — bring the app forward on an
//! agent's tab, as the phone's Show on <computer> does. With no `--pane` it picks the tab that
//! most needs you: the longest-Waiting agent, else one in Error, else the most
//! recent status. With no project it looks across every project.
//! `--no-raise` switches the tab without showing or focusing the window.

use crate::config::{self, Ctx};
use crate::control;
use crate::error::{resolve_status_target, RunError};
use crate::job::{ensure_ok, request_value};
use crate::statussock::{self, quote_arg, StatusEntry};
use crate::util::print_json;
use serde_json::json;

pub fn run(
    ctx: &Ctx,
    project: Option<&str>,
    pane: Option<&str>,
    no_raise: bool,
    as_json: bool,
) -> Result<(), RunError> {
    control::require_app(ctx)?;
    let (project, pane) = match (project, pane) {
        (project, Some(pane)) => (resolve_status_target(ctx, project)?, pane.to_string()),
        (Some(_), None) => {
            let project = resolve_status_target(ctx, project)?;
            let entries = statussock::list_status(&ctx.socket_path(), &project).unwrap_or_default();
            let entry = pick(entries.iter().map(|e| (project.as_str(), e))).ok_or_else(|| {
                RunError::NotFound(format!(
                    "no agent with live status in {} — pass --pane <id>",
                    config::status_group_label(&project)
                ))
            })?;
            (project.clone(), entry.1.pane_id.clone())
        }
        (None, None) => {
            let mut names = config::project_names(ctx);
            names.push(config::GLOBAL_TERMINALS.to_string());
            let all: Vec<(String, Vec<StatusEntry>)> = names
                .into_iter()
                .map(|n| {
                    let e = statussock::list_status(&ctx.socket_path(), &n).unwrap_or_default();
                    (n, e)
                })
                .collect();
            let flat = all
                .iter()
                .flat_map(|(n, es)| es.iter().map(move |e| (n.as_str(), e)));
            let (name, entry) = pick(flat).ok_or_else(|| {
                RunError::NotFound("no agent with live status in any project".into())
            })?;
            (name.to_string(), entry.pane_id.clone())
        }
    };
    ensure_ok(request_value(
        ctx,
        &format!(
            "reveal_terminal {} {}{}",
            quote_arg(&project),
            quote_arg(&pane),
            if no_raise { " --no-raise" } else { "" }
        ),
    )?)?;
    let (action, verb) = if no_raise {
        ("switched", "switched to")
    } else {
        ("focused", "focused")
    };
    if as_json {
        print_json(&json!({ "ok": true, "project": project, "pane": pane, "action": action }));
    } else {
        println!(
            "{} {} [{}]",
            verb,
            config::status_group_label(&project),
            pane
        );
    }
    Ok(())
}

fn rank(e: &StatusEntry) -> u8 {
    match e.value.as_str() {
        "Waiting" => 0,
        "Error" => 1,
        _ => 2,
    }
}

/// The tab that most needs you: Waiting first (the one waiting longest), then
/// Error, then the most recent status. Entries without a tab are skipped.
fn pick<'a, I>(entries: I) -> Option<(&'a str, &'a StatusEntry)>
where
    I: Iterator<Item = (&'a str, &'a StatusEntry)>,
{
    entries
        .filter(|(_, e)| !e.pane_id.is_empty())
        .min_by(|(_, a), (_, b)| {
            rank(a).cmp(&rank(b)).then_with(|| {
                if rank(a) == 2 {
                    b.timestamp.cmp(&a.timestamp)
                } else {
                    a.timestamp.cmp(&b.timestamp)
                }
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(value: &str, pane: &str, ts: i64) -> StatusEntry {
        StatusEntry {
            key: format!("claude_code_{pane}"),
            value: value.into(),
            icon: String::new(),
            color: String::new(),
            priority: 0,
            timestamp: ts,
            agent_pid: 0,
            pane_id: pane.into(),
            paused_at: 0,
            shells: vec![],
        }
    }

    #[test]
    fn longest_waiting_wins() {
        let es = [
            entry("Running", "a", 50),
            entry("Waiting", "b", 30),
            entry("Waiting", "c", 10),
            entry("Error", "d", 1),
        ];
        let got = pick(es.iter().map(|e| ("p", e))).unwrap();
        assert_eq!(got.1.pane_id, "c");
    }

    #[test]
    fn error_before_running_then_newest() {
        let es = [entry("Running", "a", 50), entry("Error", "d", 1)];
        assert_eq!(pick(es.iter().map(|e| ("p", e))).unwrap().1.pane_id, "d");
        let es = [entry("Running", "a", 50), entry("Done", "b", 70)];
        assert_eq!(pick(es.iter().map(|e| ("p", e))).unwrap().1.pane_id, "b");
    }

    #[test]
    fn entries_without_a_tab_are_skipped() {
        let es = [entry("Waiting", "", 1)];
        assert!(pick(es.iter().map(|e| ("p", e))).is_none());
    }

    #[test]
    fn keeps_the_project_of_the_pick() {
        let a = [entry("Running", "x", 5)];
        let b = [entry("Waiting", "y", 9)];
        let flat = a
            .iter()
            .map(|e| ("one", e))
            .chain(b.iter().map(|e| ("two", e)));
        assert_eq!(pick(flat).unwrap().0, "two");
    }
}
