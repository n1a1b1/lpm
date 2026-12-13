import { beforeEach, describe, expect, it, vi } from "vitest";

const revealed = vi.hoisted(() => [] as unknown[][]);

vi.mock("./revealTerminal", () => ({
  revealTerminal: vi.fn(async (project: string, id: string, raise: boolean) => {
    revealed.push([project, id, raise]);
    return project === "side" ? "own" : "main";
  }),
}));

import { useAppStore } from "./store/app";
import { useTerminalTargets } from "./store/terminalTargets";
import { answerReveal, type RevealTabRequest } from "./revealRequest";

const ask = (over: Partial<RevealTabRequest>): RevealTabRequest => ({
  project: "lpm",
  tab: "t2",
  live: false,
  raise: true,
  ...over,
});

describe("lpm focus in the window", () => {
  beforeEach(() => {
    revealed.length = 0;
    useAppStore.setState({ detached: new Set(["side"]) });
    useTerminalTargets.setState({ byProject: {} });
    useTerminalTargets.getState().setProjectTargets("lpm", [
      { id: "t1", label: "Docs", emoji: "", historyKey: "k1", agent: "claude" },
      {
        id: "t2",
        label: "Builder",
        emoji: "",
        historyKey: "k2",
        agent: "claude",
      },
      {
        id: "t3",
        label: "builder",
        emoji: "",
        historyKey: "k3",
        agent: "codex",
      },
    ]);
  });

  it("shows a tab by its id or its name", async () => {
    expect(await answerReveal(ask({ tab: "t1" }))).toEqual({
      ok: true,
      result: "shown",
      tab: "t1",
      name: "Docs",
      window: "main",
    });
    expect(
      await answerReveal(ask({ tab: "docs", raise: false })),
    ).toMatchObject({ ok: true, tab: "t1" });
    expect(revealed).toEqual([
      ["lpm", "t1", true],
      ["lpm", "t1", false],
    ]);
  });

  it("lists the tabs a name could be", async () => {
    const answer = await answerReveal(ask({ tab: "Builder" }));
    expect(answer).toEqual({
      ok: false,
      result: "ambiguous",
      tabs: [
        { tab: "t2", name: "Builder" },
        { tab: "t3", name: "builder" },
      ],
    });
    expect(revealed).toEqual([]);
  });

  it("says why nothing was shown", async () => {
    expect(await answerReveal(ask({ tab: "nope" }))).toMatchObject({
      ok: false,
      result: "notFound",
    });
    expect(await answerReveal(ask({ project: "api", tab: "Docs" }))).toEqual({
      ok: false,
      result: "notOpen",
    });
    expect(await answerReveal(ask({ project: "side", tab: "Docs" }))).toEqual({
      ok: false,
      result: "ownWindow",
    });
  });

  it("shows a live tab its window doesn't list here by its id", async () => {
    expect(
      await answerReveal(ask({ project: "side", tab: "s-1", live: true })),
    ).toMatchObject({
      ok: true,
      tab: "s-1",
      window: "own",
    });
  });
});
