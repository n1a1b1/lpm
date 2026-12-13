// `lpm focus <tab>`: put a tab on screen, found by its id or by its name in the
// project asked about (terminalreveal.rs, the CLI's focus.rs).

import { AnswerTabRequest } from "../bridge/commands";
import { EventsOn } from "../bridge/runtime";
import { findWatched } from "./sendLater/whenDoneRequest";
import { revealTerminal } from "./revealTerminal";
import { useAppStore } from "./store/app";
import { useTerminalTargets } from "./store/terminalTargets";

export interface RevealTabRequest {
  project: string;
  /** A tab's id or its name. */
  tab: string;
  /** `tab` is the id of a live terminal in `project`. */
  live: boolean;
  raise: boolean;
}

interface NamedTab {
  tab: string;
  name: string;
}

export type RevealTabAnswer =
  | ({ ok: true; result: "shown"; window: "main" | "own" } & NamedTab)
  | { ok: false; result: "notFound" | "ambiguous"; tabs: NamedTab[] }
  | { ok: false; result: "notOpen" | "ownWindow" };

export async function answerReveal(
  request: RevealTabRequest,
): Promise<RevealTabAnswer> {
  const { project, tab, live, raise } = request;
  const listed = useTerminalTargets.getState().byProject[project];
  const tabs = (listed ?? []).map((t) => ({ ...t, project }));
  const found = findWatched(tabs, tab, project);
  const shown = async (id: string, name: string): Promise<RevealTabAnswer> => ({
    ok: true,
    result: "shown",
    tab: id,
    name,
    window: await revealTerminal(project, id, raise),
  });
  if (found.length === 1) return shown(found[0].id, found[0].label);
  if (found.length > 1) {
    return {
      ok: false,
      result: "ambiguous",
      tabs: found.map((t) => ({ tab: t.id, name: t.label })),
    };
  }
  // A detached project's tabs are listed in its own window, not here.
  if (live) return shown(tab, tab);
  if (useAppStore.getState().detached.has(project))
    return { ok: false, result: "ownWindow" };
  if (!listed) return { ok: false, result: "notOpen" };
  return {
    ok: false,
    result: "notFound",
    tabs: tabs.map((t) => ({ tab: t.id, name: t.label })),
  };
}

export function startRevealRequests(): () => void {
  return EventsOn(
    "reveal-tab-request",
    (asked: RevealTabRequest & { request: number }) => {
      answerReveal(asked)
        .then((answer) => AnswerTabRequest(asked.request, answer))
        .catch(() => {});
    },
  );
}
