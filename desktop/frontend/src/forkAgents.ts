import { parseAgentCommand } from "./agentSession";
import type { TerminalInstance } from "./paneTree";
import { tabAgent } from "./tabAgent";

// n1a1b1 fork only: agents lpm has no built-in support for. One takes a prompt
// typed into its tab and reports its state through a hook (pi's lpm-status
// extension), so `lpm send` treats a tab whose shell says it runs one as an
// agent's tab, whatever flags it was started with (`pi -c`, `hermes --resume`).
// The phone's queue and the other tabs' senders read the same name.
const FORK_AGENTS = ["pi", "hermes"];

/** The fork-only agent the command a tab's shell reports running is, if any. */
export function forkAgent(running: string | undefined | null): string | null {
  const program = parseAgentCommand(running ?? undefined)?.program.toLowerCase();
  return program && FORK_AGENTS.includes(program) ? program : null;
}

/** The agent a tab runs, by name: lpm's own (tabAgent.ts), else a fork-only one
 *  the tab's shell reports running. Empty for a plain shell. */
export function tabAgentName(t: TerminalInstance, running: string | undefined | null): string {
  return tabAgent(t) ?? forkAgent(running) ?? "";
}
