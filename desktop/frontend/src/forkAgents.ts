import { parseAgentCommand } from "./agentSession";
import type { TerminalInstance } from "./paneTree";
import { tabAgent } from "./tabAgent";

// n1a1b1 fork only: agents lpm has no built-in support for. One takes a prompt
// typed into its tab, so `lpm send` treats its tab as an agent's tab: a tab
// whose shell says it runs one, whatever flags it was started with (`pi -c`,
// `hermes --resume`), or a tab opened by the action named after one, which a
// wrapper script may start (`bash hermes-lpm.sh`). The phone's queue and the
// other tabs' senders read the same name. pi reports its state through a hook
// (its lpm-status extension), so a prompt waits for its turn to end; Hermes
// and agy report none, so theirs goes in once the tab is quiet.
const FORK_AGENTS = ["pi", "hermes", "agy"];

const known = (name: string | undefined): string | null => {
  const agent = name?.trim().toLowerCase();
  return agent && FORK_AGENTS.includes(agent) ? agent : null;
};

/** The fork-only agent a tab runs, if any: the program its shell reports
 *  running, else the action that opened it. */
export function forkAgent(running: string | undefined | null, actionName?: string): string | null {
  return known(parseAgentCommand(running ?? undefined)?.program) ?? known(actionName);
}

/** The agent a tab runs, by name: lpm's own (tabAgent.ts), else a fork-only
 *  one. Empty for a plain shell. */
export function tabAgentName(t: TerminalInstance, running: string | undefined | null): string {
  return tabAgent(t) ?? forkAgent(running, t.actionName) ?? "";
}
