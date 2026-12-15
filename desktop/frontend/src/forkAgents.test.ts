import { describe, expect, it } from "vitest";
import { forkAgent, tabAgentName } from "./forkAgents";
import { makeTerminal } from "./paneTree";
import { remoteTabOf } from "./remoteTabs";

describe("a fork-only agent", () => {
  it("is the program the tab's shell says it runs", () => {
    expect(forkAgent("pi")).toBe("pi");
    expect(forkAgent("FOO=bar pi --model x")).toBe("pi");
    expect(forkAgent("/usr/local/bin/pi")).toBe("pi");
    expect(forkAgent("hermes")).toBe("hermes");
    expect(forkAgent("agy")).toBe("agy");
  });

  it("is the action that opened the tab, when a wrapper script starts it", () => {
    expect(forkAgent("bash ~/.lpm/scripts/hermes-lpm.sh", "hermes")).toBe("hermes");
    expect(forkAgent(undefined, "Pi")).toBe("pi");
    expect(forkAgent("npm run dev", "dev")).toBeNull();
  });

  it("is the same one with any flags after it", () => {
    expect(forkAgent("pi -c")).toBe("pi");
    expect(forkAgent("pi --continue --model deepseek")).toBe("pi");
    expect(forkAgent("hermes -c")).toBe("hermes");
    expect(forkAgent("hermes --resume last")).toBe("hermes");
  });

  it("is none for a shell, another program, or a word that only mentions it", () => {
    expect(forkAgent(undefined)).toBeNull();
    expect(forkAgent("")).toBeNull();
    expect(forkAgent("npm run dev")).toBeNull();
    expect(forkAgent("cat pi")).toBeNull();
    expect(forkAgent("pip install x")).toBeNull();
    expect(forkAgent("echo hermes")).toBeNull();
  });
});

describe("the name of the agent a tab runs", () => {
  it("is lpm's own agent first, then a fork-only one its shell runs, else empty", () => {
    expect(tabAgentName(makeTerminal("t1", "Claude", { startCmd: "claude" }), "pi")).toBe("claude");
    expect(tabAgentName(makeTerminal("t2", "pi", { actionName: "pi" }), "pi -c")).toBe("pi");
    expect(tabAgentName(makeTerminal("t3", "Hermes"), "hermes")).toBe("hermes");
    expect(tabAgentName(makeTerminal("t4", "Terminal 1"), "npm run dev")).toBe("");
    expect(tabAgentName(makeTerminal("t5", "pi", { actionName: "pi" }), undefined)).toBe("pi");
    expect(tabAgentName(makeTerminal("t7", "Hermes", { actionName: "hermes" }), "bash hermes-lpm.sh")).toBe("hermes");
    expect(tabAgentName(makeTerminal("t8", "agy", { actionName: "agy" }), "agy")).toBe("agy");
  });

  it("is what the phone is told the tab runs", () => {
    const tab = makeTerminal("t6", "pi", { actionName: "pi" });
    const opts = { localSessions: true, sessionsReachable: true };
    expect(remoteTabOf(tab, { ...opts, running: "pi -c" }).cli).toBe("pi");
    expect(remoteTabOf(makeTerminal("t9", "zsh"), { ...opts, running: "agy" }).cli).toBe("agy");
    expect(remoteTabOf(makeTerminal("t10", "zsh"), opts).cli).toBe("");
  });
});
