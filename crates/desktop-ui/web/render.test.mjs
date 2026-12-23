import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import {
  HISTORY_KEY,
  MAX_HISTORY,
  MAX_ROWS,
  MAX_SESSIONS,
  SESSIONS_KEY,
  initialModel,
  keyAction,
  loadHistory,
  loadSessions,
  parseMarkdown,
  reduce,
  sanitizeHistory,
  sanitizeSessions,
  saveHistory,
  saveSessions,
  sessionTitle,
  statusView,
  visualState,
} from "./render.js";

const STYLES = readFileSync(new URL("./styles.css", import.meta.url), "utf8");
const INDEX = readFileSync(new URL("./index.html", import.meta.url), "utf8");
const APP = readFileSync(new URL("./app.js", import.meta.url), "utf8");
const TAURI_CONF = JSON.parse(
  readFileSync(new URL("../tauri.conf.json", import.meta.url), "utf8"),
);
const CAPABILITIES = JSON.parse(
  readFileSync(new URL("../capabilities/default.json", import.meta.url), "utf8"),
);

function declarations(selector) {
  const match = STYLES.match(new RegExp(`${selector}\\s*\\{([^}]*)\\}`));
  assert.ok(match, `missing rule ${selector}`);
  return match[1];
}

test("ac13 the palette fills the window with the footer at the bottom", () => {
  assert.match(declarations("html,\\s*body"), /height:\s*100%/);
  assert.match(declarations("\\.workspace"), /flex:\s*1/);
});

test("ac13 the panel is opaque without a window blur", () => {
  const surface = declarations(":root").match(/--surface:\s*rgba\([^;]*?,\s*(0?\.\d+)\)/);
  assert.ok(surface, "missing --surface");
  assert.ok(Number(surface[1]) >= 0.9, `surface alpha ${surface[1]} is too transparent`);
  assert.doesNotMatch(STYLES, /backdrop-filter/);
});

test("ac14 chat start turns the palette blue and clears the old answer", () => {
  const idle = { ...initialModel(), state: "idle", label: "Idle", tone: "red", answer: "old" };
  const model = reduce(idle, { kind: "chat-start", payload: { provider: "OpenAI" } });
  assert.equal(model.state, "working");
  assert.equal(model.tone, "blue");
  assert.match(model.detail, /OpenAI/);
  assert.equal(model.answer, "");
});

test("ac14 chat complete restores the previous status and shows the reply", () => {
  const idle = { ...initialModel(), state: "idle", label: "Idle", tone: "red", connected: true };
  const working = reduce(idle, { kind: "chat-start", payload: { provider: "Anthropic" } });
  const done = reduce(working, {
    kind: "chat-complete",
    payload: { text: "hello from the model", status: statusView(idle) },
  });
  assert.equal(done.state, "idle");
  assert.equal(done.tone, "red");
  assert.equal(done.answer, "hello from the model");
  assert.equal(done.complete, true);
});

test("ac14 chat error restores the status and records the failure", () => {
  const idle = { ...initialModel(), state: "idle", label: "Idle", tone: "red", connected: true };
  const working = reduce(idle, { kind: "chat-start", payload: { provider: "OpenRouter" } });
  const failed = reduce(working, {
    kind: "chat-error",
    payload: { message: "invalid api key", status: statusView(idle) },
  });
  assert.equal(failed.state, "idle");
  assert.equal(failed.tone, "red");
  assert.equal(failed.rows.at(-1).kind, "error");
  assert.equal(failed.rows.at(-1).detail, "invalid api key");
});

test("ac1 every daemon state maps to one visual status", () => {
  assert.deepEqual(visualState("Idle"), { state: "idle", label: "Idle", tone: "red" });
  for (const state of ["Thinking", "Executing", "Listening"]) {
    assert.deepEqual(visualState(state), {
      state: "working",
      label: "Working",
      tone: "blue",
    });
  }
  assert.deepEqual(visualState("Terminated"), {
    state: "stopped",
    label: "Stopped",
    tone: "grey",
  });
});

test("ac1 unknown and offline states never render idle red", () => {
  assert.equal(visualState("Paused").tone, "grey");
  assert.equal(visualState("Paused").label, "Unknown");
  const model = initialModel();
  assert.equal(model.state, "offline");
  assert.equal(model.tone, "grey");
  assert.notEqual(model.label, "Idle");
});

test("ac9 chunks accumulate in order without duplication", () => {
  let model = initialModel();
  model = reduce(model, {
    kind: "daemon",
    event: { type: "response_chunk", chunk: "hello " },
  });
  model = reduce(model, {
    kind: "daemon",
    event: { type: "response_chunk", chunk: "world" },
  });
  assert.equal(model.answer, "hello world");
  model = reduce(model, { kind: "daemon", event: { type: "response_complete" } });
  assert.equal(model.answer, "hello world");
  assert.equal(model.complete, true);
});

test("ac9 tool events become rows in arrival order", () => {
  let model = initialModel();
  model = reduce(model, {
    kind: "daemon",
    event: { type: "tool_event", event_kind: "started", tool_name: "read_audit_log" },
  });
  model = reduce(model, {
    kind: "daemon",
    event: {
      type: "tool_event",
      event_kind: "finished",
      tool_name: "read_audit_log",
      output: "12 lines",
    },
  });
  assert.deepEqual(
    model.rows.map((row) => row.title),
    ["read_audit_log", "read_audit_log"],
  );
  assert.match(model.rows[1].detail, /^finished/);
});

test("ac9 activity rows are capped at 200", () => {
  let model = initialModel();
  for (let index = 0; index < MAX_ROWS + 25; index += 1) {
    model = reduce(model, {
      kind: "daemon",
      event: { type: "tool_event", event_kind: "step", tool_name: `tool-${index}` },
    });
  }
  assert.equal(model.rows.length, MAX_ROWS);
  assert.equal(model.rows.at(-1).title, `tool-${MAX_ROWS + 24}`);
  assert.equal(model.rows[0].title, "tool-25");
});

test("ac9 consent cards are unique per request", () => {
  const request = {
    type: "consent_request",
    id: "req-1",
    path: "/vault/keys.json",
    tier: 1,
  };
  let model = initialModel();
  model = reduce(model, { kind: "daemon", event: request });
  model = reduce(model, { kind: "daemon", event: request });
  assert.equal(model.consents.length, 1);
  const replaced = reduce(model, {
    kind: "consent",
    payload: { requests: [{ request, scope: "session", can_approve: true }] },
  });
  assert.deepEqual(replaced.consents, [{ request, scope: "session", can_approve: true }]);
});

test("ac8 session termination turns grey and blocks prompts", () => {
  let model = initialModel();
  model = reduce(model, {
    kind: "daemon",
    event: { type: "state_change", state: "Executing" },
  });
  assert.equal(model.tone, "blue");
  model = reduce(model, {
    kind: "daemon",
    event: { type: "session_terminated", reason: "kill_switch" },
  });
  assert.equal(model.state, "stopped");
  assert.equal(model.tone, "grey");
  assert.equal(model.stopped, true);
  assert.equal(model.detail, "kill_switch");
  assert.deepEqual(statusView(model).state, "stopped");
});

test("ac8 late events are ignored while stopped", () => {
  let model = initialModel();
  model = reduce(model, {
    kind: "daemon",
    event: { type: "session_terminated", reason: "kill_switch" },
  });
  model = reduce(model, {
    kind: "daemon",
    event: { type: "response_chunk", chunk: "late chunk" },
  });
  model = reduce(model, {
    kind: "daemon",
    event: { type: "tool_event", event_kind: "started", tool_name: "read_audit_log" },
  });
  model = reduce(model, {
    kind: "daemon",
    event: { type: "state_change", state: "Idle" },
  });
  assert.equal(model.answer, "");
  assert.equal(model.rows.length, 0);
  assert.equal(model.tone, "grey");
  assert.equal(model.label, "Stopped");
});

test("ac8 ready restores the connected state", () => {
  const payload = {
    status: {
      state: "idle",
      label: "Idle",
      detail: "Ready for a task",
      tone: "red",
    },
    icons: { idle: "", working: "", stopped: "", offline: "" },
    consents: { requests: [] },
    stopped: false,
    connected: true,
  };
  const view = statusView(reduce(initialModel(), { kind: "ready", payload }));
  assert.equal(view.connected, true);
  assert.equal(view.label, "Idle");
});

test("ac10 enter submits a non-empty prompt", () => {
  assert.deepEqual(
    keyAction({ key: "Enter" }, initialModel(), { prompt: "read the audit log" }),
    { type: "submit" },
  );
  assert.deepEqual(keyAction({ key: "Enter" }, initialModel(), { prompt: "  " }), {
    type: "none",
  });
});

test("ac10 shift enter inserts a newline", () => {
  assert.deepEqual(
    keyAction({ key: "Enter", shiftKey: true }, initialModel(), { prompt: "line" }),
    { type: "newline" },
  );
});

test("ac10 escape hides and tab cycles focus", () => {
  assert.deepEqual(keyAction({ key: "Escape" }, initialModel()), { type: "hide" });
  assert.deepEqual(keyAction({ key: "Tab" }, initialModel()), { type: "focus-next" });
  assert.deepEqual(keyAction({ key: "Tab", shiftKey: true }, initialModel()), {
    type: "focus-prev",
  });
});

test("ac10 tier two approve with an empty password does nothing", () => {
  assert.deepEqual(
    keyAction({ key: "Enter" }, initialModel(), {
      consentApprove: true,
      tier: 2,
      password: "",
    }),
    { type: "none" },
  );
  assert.deepEqual(
    keyAction({ key: "Enter" }, initialModel(), {
      consentApprove: true,
      tier: 2,
      password: "secret",
    }),
    { type: "approve" },
  );
});

test("ui the palette window is resizable with a minimum size and resize handles", () => {
  const window = TAURI_CONF.app.windows.find((entry) => entry.label === "palette");
  assert.equal(window.resizable, true);
  assert.equal(window.minWidth, 420);
  assert.equal(window.minHeight, 320);
  assert.equal(window.decorations, false);
  for (const direction of [
    "North",
    "South",
    "East",
    "West",
    "NorthEast",
    "NorthWest",
    "SouthEast",
    "SouthWest",
  ]) {
    assert.match(INDEX, new RegExp(`data-resize="${direction}"`));
  }
  assert.ok(CAPABILITIES.permissions.includes("core:window:allow-start-resize-dragging"));
  assert.match(APP, /startResizeDragging/);
  assert.match(declarations("\\.palette"), /width:\s*100%/);
  assert.match(declarations("\\.palette"), /height:\s*100%/);
  assert.match(declarations("\\.workspace"), /flex:\s*1/);
  assert.match(declarations("\\.workspace"), /min-height:\s*0/);
  assert.match(declarations("\\.workspace"), /overflow-y:\s*auto/);
  assert.match(declarations("\\.workspace"), /overscroll-behavior:\s*contain/);
});

test("ui conversation history renders above the answer and styles markdown", () => {
  assert.match(INDEX, /<section class="workspace" id="workspace">/);
  assert.match(INDEX, /<section id="history"[^>]*hidden/);
  assert.match(INDEX, /<div id="answer"[^>]*hidden/);
  assert.match(STYLES, /\[hidden\]\s*\{[^}]*display:\s*none/);
  assert.match(STYLES, /\.history\s*\{[^}]*flex-direction:\s*column/);
  assert.match(STYLES, /\.message-user\s*\{/);
  assert.match(STYLES, /\.message-assistant\s*\{/);
  assert.match(STYLES, /\.markdown pre\s*\{/);
  assert.match(STYLES, /\.markdown blockquote\s*\{/);
  assert.match(STYLES, /\.markdown a\s*\{/);
});

test("ui chat history records the prompt and the provider reply", () => {
  const idle = { ...initialModel(), state: "idle", label: "Idle", tone: "red", connected: true };
  const started = reduce(idle, {
    kind: "chat-start",
    payload: { provider: "OpenAI", text: "  hello  " },
  });
  assert.deepEqual(
    started.history.map((entry) => [entry.role, entry.text]),
    [["user", "hello"]],
  );
  const done = reduce(started, {
    kind: "chat-complete",
    payload: { text: "**hi**", status: statusView(idle) },
  });
  assert.deepEqual(
    done.history.map((entry) => [entry.role, entry.text]),
    [
      ["user", "hello"],
      ["assistant", "**hi**"],
    ],
  );
  const repeated = reduce(done, {
    kind: "chat-complete",
    payload: { text: "**hi**", status: statusView(idle) },
  });
  assert.equal(repeated.history.length, 2);
});

test("ui daemon responses enter history once complete", () => {
  let model = reduce(initialModel(), { kind: "prompt-sent", payload: { text: "read the log" } });
  assert.equal(model.history.length, 1);
  model = reduce(model, {
    kind: "daemon",
    event: { type: "response_chunk", chunk: "Here is " },
  });
  model = reduce(model, {
    kind: "daemon",
    event: { type: "response_chunk", chunk: "the log." },
  });
  assert.equal(model.history.length, 1);
  model = reduce(model, { kind: "daemon", event: { type: "response_complete" } });
  assert.equal(model.history.length, 2);
  assert.deepEqual(model.history.at(-1), {
    id: 2,
    role: "assistant",
    text: "Here is the log.",
  });
  model = reduce(model, {
    kind: "daemon",
    event: { type: "response_chunk", chunk: "Next answer" },
  });
  assert.equal(model.answer, "Next answer");
  assert.equal(model.complete, false);
});

test("ui a prompt that never reached the daemon is removed from history", () => {
  const model = reduce(initialModel(), { kind: "prompt-sent", payload: { text: "hello" } });
  const restored = reduce(model, { kind: "prompt-cancelled", payload: { text: "hello" } });
  assert.equal(restored.history.length, 0);
  const kept = reduce(model, { kind: "prompt-cancelled", payload: { text: "other" } });
  assert.equal(kept.history.length, 1);
});

test("ui history is sanitized, capped, and persisted through storage", () => {
  assert.deepEqual(
    sanitizeHistory([
      null,
      { role: "system", text: "ignore" },
      { role: "user", text: "   " },
      { id: 4, role: "user", text: "hello" },
      { role: "assistant", text: "world" },
    ]),
    [
      { id: 4, role: "user", text: "hello" },
      { id: 5, role: "assistant", text: "world" },
    ],
  );
  assert.deepEqual(sanitizeHistory("not-an-array"), []);

  const many = Array.from({ length: MAX_HISTORY + 5 }, (_, index) => ({
    id: index + 1,
    role: "user",
    text: `p${index + 1}`,
  }));
  const restored = reduce(initialModel(), { kind: "history", payload: many });
  assert.equal(restored.history.length, MAX_HISTORY);
  assert.equal(restored.history[0].text, "p6");
  assert.equal(restored.nextEntry, MAX_HISTORY + 6);

  const map = new Map();
  const storage = {
    getItem: (key) => (map.has(key) ? map.get(key) : null),
    setItem: (key, value) => map.set(key, value),
  };
  const entries = [
    { id: 1, role: "user", text: "first" },
    { id: 2, role: "assistant", text: "reply" },
  ];
  assert.equal(saveHistory(storage, entries), true);
  assert.ok(map.has(HISTORY_KEY));
  assert.deepEqual(loadHistory(storage), entries);
  map.set(HISTORY_KEY, "{broken json");
  assert.deepEqual(loadHistory(storage), []);
  assert.deepEqual(loadHistory(null), []);

  const blocked = {
    getItem() {
      throw new Error("blocked");
    },
    setItem() {
      throw new Error("blocked");
    },
  };
  assert.deepEqual(loadHistory(blocked), []);
  assert.equal(saveHistory(blocked, entries), false);
});

test("ui history appends are capped at two hundred entries", () => {
  let model = initialModel();
  for (let index = 0; index < MAX_HISTORY + 3; index += 1) {
    model = reduce(model, {
      kind: "chat-start",
      payload: { provider: "OpenAI", text: `prompt ${index}` },
    });
    model = reduce(model, {
      kind: "chat-complete",
      payload: { text: `reply ${index}`, status: {} },
    });
  }
  assert.equal(model.history.length, MAX_HISTORY);
  assert.equal(model.history[0].text, "prompt 103");
  assert.equal(model.history.at(-1).text, `reply ${MAX_HISTORY + 2}`);
});

test("ui markdown parses headings, inline styles, lists, code, quotes, and rules", () => {
  const blocks = parseMarkdown(
    [
      "# Title",
      "",
      "Hello **bold** and *italic* with `code` and [docs](https://example.com/a).",
      "",
      "- one",
      "- two",
      "",
      "1. first",
      "2. second",
      "",
      "```js",
      "const x = 1;",
      "```",
      "",
      "> quoted **text**",
      "",
      "---",
    ].join("\n"),
  );
  assert.deepEqual(
    blocks.map((block) => block.type),
    ["heading", "paragraph", "list", "list", "code", "quote", "hr"],
  );
  assert.equal(blocks[0].level, 1);
  assert.deepEqual(
    blocks[0].tokens,
    [{ type: "text", text: "Title" }],
  );
  const inline = blocks[1].tokens;
  assert.deepEqual(
    inline.map((token) => token.type),
    ["text", "strong", "text", "em", "text", "code", "text", "link", "text"],
  );
  assert.deepEqual(inline[1].tokens, [{ type: "text", text: "bold" }]);
  assert.deepEqual(inline[3].tokens, [{ type: "text", text: "italic" }]);
  assert.equal(inline[5].text, "code");
  assert.deepEqual(inline[7], {
    type: "link",
    href: "https://example.com/a",
    tokens: [{ type: "text", text: "docs" }],
  });
  assert.deepEqual(blocks[2], {
    type: "list",
    ordered: false,
    items: [
      [{ type: "text", text: "one" }],
      [{ type: "text", text: "two" }],
    ],
  });
  assert.equal(blocks[3].ordered, true);
  assert.deepEqual(blocks[4], { type: "code", language: "js", text: "const x = 1;" });
  assert.deepEqual(blocks[5], {
    type: "quote",
    tokens: [
      { type: "text", text: "quoted " },
      { type: "strong", tokens: [{ type: "text", text: "text" }] },
    ],
  });
  assert.deepEqual(blocks[6], { type: "hr" });
});

test("ui sessions start empty and new chat creates and switches to a fresh session", () => {
  let model = initialModel();
  assert.equal(model.sessions.length, 1);
  assert.equal(model.activeSessionId, model.sessions[0].id);
  assert.equal(sessionTitle(model.sessions[0]), "New chat");

  model = reduce(model, {
    kind: "chat-start",
    payload: { provider: "OpenAI", text: "First question" },
  });
  model = reduce(model, {
    kind: "chat-complete",
    payload: { text: "First reply", status: {} },
  });
  const firstId = model.activeSessionId;
  assert.equal(model.sessions.length, 1);
  assert.equal(model.sessions[0].history.length, 2);
  assert.equal(sessionTitle(model.sessions[0]), "First question");

  model = reduce(model, { kind: "session-new" });
  assert.equal(model.sessions.length, 2);
  assert.notEqual(model.activeSessionId, firstId);
  assert.deepEqual(model.history, []);
  assert.equal(model.answer, "");
  assert.equal(model.sessions[0].id, model.activeSessionId);
  assert.equal(sessionTitle(model.sessions[0]), "New chat");

  model = reduce(model, {
    kind: "chat-start",
    payload: { provider: "OpenAI", text: "Second question" },
  });
  model = reduce(model, {
    kind: "chat-complete",
    payload: { text: "Second reply", status: {} },
  });
  const secondId = model.activeSessionId;
  assert.equal(model.sessions[0].history.length, 2);
  assert.equal(sessionTitle(model.sessions[0]), "Second question");
  assert.equal(model.sessions[1].history.length, 2);
  assert.equal(sessionTitle(model.sessions[1]), "First question");
  assert.equal(model.history, model.sessions[0].history);

  const selected = reduce(model, { kind: "session-select", payload: { id: firstId } });
  assert.equal(selected.activeSessionId, firstId);
  assert.equal(selected.history.length, 2);
  assert.equal(selected.history[0].text, "First question");
  assert.equal(selected.answer, "");
  assert.equal(reduce(selected, { kind: "session-select", payload: { id: 999 } }), selected);

  const stillSecond = reduce(selected, { kind: "session-select", payload: { id: secondId } });
  assert.equal(stillSecond.activeSessionId, secondId);
  assert.equal(stillSecond.history[0].text, "Second question");
});

test("ui new chat reuses an already empty active chat", () => {
  const model = reduce(initialModel(), { kind: "session-new" });
  assert.equal(model.sessions.length, 1);
  assert.equal(model.activeSessionId, model.sessions[0].id);
});

test("ui deleting the active session selects another and deleting the last starts fresh", () => {
  let model = reduce(initialModel(), {
    kind: "chat-start",
    payload: { provider: "OpenAI", text: "alpha" },
  });
  model = reduce(model, { kind: "chat-complete", payload: { text: "a", status: {} } });
  const firstId = model.activeSessionId;
  model = reduce(model, { kind: "session-new" });
  model = reduce(model, {
    kind: "chat-start",
    payload: { provider: "OpenAI", text: "beta" },
  });
  const secondId = model.activeSessionId;

  const afterDelete = reduce(model, { kind: "session-delete", payload: { id: secondId } });
  assert.equal(afterDelete.sessions.length, 1);
  assert.equal(afterDelete.activeSessionId, firstId);
  assert.equal(afterDelete.history[0].text, "alpha");
  assert.equal(afterDelete.sessions.find((entry) => entry.id === secondId), undefined);

  const lastGone = reduce(afterDelete, { kind: "session-delete", payload: { id: firstId } });
  assert.equal(lastGone.sessions.length, 1);
  assert.notEqual(lastGone.activeSessionId, firstId);
  assert.deepEqual(lastGone.history, []);

  const unchanged = reduce(lastGone, { kind: "session-delete", payload: { id: 999 } });
  assert.equal(unchanged, lastGone);
});

test("ui sessions are sanitized, capped, and persisted with the active id", () => {
  assert.deepEqual(
    sanitizeSessions([
      null,
      { id: 0, history: [] },
      { id: 2, history: [{ role: "user", text: "hello" }] },
      { id: 2, history: [{ role: "user", text: "duplicate" }] },
      { id: 3, history: [{ role: "system", text: "ignored" }] },
    ]),
    [
      { id: 2, title: "hello", history: [{ id: 1, role: "user", text: "hello" }] },
      { id: 3, title: "New chat", history: [] },
    ],
  );
  assert.deepEqual(sanitizeSessions("broken"), []);

  const many = Array.from({ length: MAX_SESSIONS + 4 }, (_, index) => ({
    id: index + 1,
    history: [{ role: "user", text: `chat ${index + 1}` }],
  }));
  const capped = sanitizeSessions(many);
  assert.equal(capped.length, MAX_SESSIONS);
  assert.equal(capped[0].id, 1);
  assert.equal(capped.at(-1).id, MAX_SESSIONS);

  const map = new Map();
  const storage = {
    getItem: (key) => (map.has(key) ? map.get(key) : null),
    setItem: (key, value) => map.set(key, value),
  };
  let model = reduce(initialModel(), {
    kind: "chat-start",
    payload: { provider: "OpenAI", text: "saved prompt" },
  });
  model = reduce(model, {
    kind: "chat-complete",
    payload: { text: "saved reply", status: {} },
  });
  model = reduce(model, { kind: "session-new" });
  model = reduce(model, {
    kind: "chat-start",
    payload: { provider: "OpenAI", text: "other chat" },
  });
  assert.equal(saveSessions(storage, model.sessions, model.activeSessionId), true);
  assert.ok(map.has(SESSIONS_KEY));
  const loaded = loadSessions(storage);
  assert.equal(loaded.activeSessionId, model.activeSessionId);
  assert.deepEqual(loaded.sessions, sanitizeSessions(model.sessions));

  const missingActive = loadSessions({
    getItem: (key) =>
      key === SESSIONS_KEY
        ? JSON.stringify({
            version: 1,
            activeSessionId: 999,
            sessions: [{ id: 4, history: [{ role: "user", text: "only" }] }],
          })
        : null,
    setItem() {},
  });
  assert.equal(missingActive.activeSessionId, 4);
  assert.equal(missingActive.sessions.length, 1);

  map.set(SESSIONS_KEY, "{broken json");
  assert.deepEqual(loadSessions(storage), { activeSessionId: null, sessions: [] });
  assert.deepEqual(loadSessions(null), { activeSessionId: null, sessions: [] });
  const blocked = {
    getItem() {
      throw new Error("blocked");
    },
    setItem() {
      throw new Error("blocked");
    },
  };
  assert.deepEqual(loadSessions(blocked), { activeSessionId: null, sessions: [] });
  assert.equal(saveSessions(blocked, model.sessions, model.activeSessionId), false);
  assert.equal(saveSessions(null, model.sessions, model.activeSessionId), false);
});

test("ui sessions migrate the legacy single-history store into one chat", () => {
  const map = new Map();
  const storage = {
    getItem: (key) => (map.has(key) ? map.get(key) : null),
    setItem: (key, value) => map.set(key, value),
  };
  const legacy = [
    { id: 1, role: "user", text: "legacy prompt" },
    { id: 2, role: "assistant", text: "legacy reply" },
  ];
  assert.equal(saveHistory(storage, legacy), true);
  const migrated = loadSessions(storage);
  assert.equal(migrated.activeSessionId, 1);
  assert.equal(migrated.sessions.length, 1);
  assert.equal(migrated.sessions[0].id, 1);
  assert.equal(migrated.sessions[0].title, "legacy prompt");
  assert.deepEqual(migrated.sessions[0].history, legacy);

  let model = reduce(initialModel(), { kind: "ready", payload: { status: {}, connected: true } });
  model = reduce(model, { kind: "sessions-restore", payload: migrated });
  assert.equal(model.activeSessionId, 1);
  assert.deepEqual(model.history, legacy);
  assert.equal(model.nextEntry, 3);
  assert.equal(model.nextSession, 2);

  assert.deepEqual(
    reduce(model, { kind: "sessions-restore", payload: { sessions: [] } }).history,
    [],
  );
});

test("ui session titles derive from the first prompt and truncate long ones", () => {
  assert.equal(sessionTitle(null), "New chat");
  assert.equal(sessionTitle({ history: [] }), "New chat");
  assert.equal(
    sessionTitle({ history: [{ role: "assistant", text: "only reply" }] }),
    "New chat",
  );
  assert.equal(
    sessionTitle({
      history: [
        { role: "user", text: "  Fix   the\nbuild  " },
        { role: "user", text: "later" },
      ],
    }),
    "Fix the build",
  );
  const long = sessionTitle({ history: [{ role: "user", text: "x".repeat(80) }] });
  assert.ok(long.endsWith("…"));
  assert.ok(long.length <= 48);
});

test("ui ready keeps restored sessions and the active chat", () => {
  const restored = reduce(initialModel(), {
    kind: "sessions-restore",
    payload: {
      activeSessionId: 2,
      sessions: [{ id: 2, history: [{ role: "user", text: "keep me" }] }],
    },
  });
  const ready = reduce(restored, {
    kind: "ready",
    payload: {
      status: { state: "idle", label: "Idle", detail: "Ready", tone: "red" },
      consents: { requests: [] },
      stopped: false,
      connected: true,
    },
  });
  assert.equal(ready.sessions.length, 1);
  assert.equal(ready.activeSessionId, 2);
  assert.equal(ready.history[0].text, "keep me");
  assert.equal(ready.nextEntry, 2);
  assert.equal(ready.nextSession, 3);
});

test("ui the layout adds a sessions sidebar and a bottom composer", () => {
  assert.match(INDEX, /<aside[^>]*class="sidebar"[^>]*id="sidebar"/);
  assert.match(INDEX, /id="new-session"/);
  assert.match(INDEX, /id="sessions"/);
  assert.match(INDEX, /id="sidebar-toggle"/);
  assert.match(INDEX, /id="sidebar-collapse"/);
  assert.match(INDEX, /id="conversation-title"/);
  assert.match(INDEX, /id="send"/);
  assert.match(INDEX, /<footer class="composer-area"/);
  assert.ok(INDEX.indexOf('id="workspace"') < INDEX.indexOf('class="composer-area"'));
  assert.match(STYLES, /\.sidebar\s*\{[^}]*flex-direction:\s*column/);
  assert.match(STYLES, /\.session-item\s*\{/);
  assert.match(STYLES, /\.composer-area\s*\{/);
  assert.match(STYLES, /\.palette \.sidebar-toggle\s*\{[^}]*display:\s*none/);
  assert.match(STYLES, /\.palette\.sidebar-collapsed\s+\.sidebar\s*\{[^}]*display:\s*none/);
  assert.match(APP, /elements\.logo\.hidden = !icon/);
  assert.match(APP, /loadSessions/);
  assert.match(APP, /saveSessions/);
  assert.match(APP, /session-new/);
  assert.match(APP, /session-select/);
  assert.match(APP, /session-delete/);
  assert.match(APP, /data-delete-session/);
  assert.match(APP, /#new-session/);
  assert.match(APP, /#send/);
  assert.doesNotMatch(APP, /setNotice\(ui\.notice\)/);
  assert.match(APP, /window\.setTimeout\([^,]+, 500\)/);
  assert.match(STYLES, /\.notice\.is-visible\s*\{/);
});

test("ui markdown keeps raw HTML as text and refuses non-http links", () => {
  const blocks = parseMarkdown(
    '<script>alert("x")</script> [x](javascript:alert(1)) [ok](https://example.com)',
  );
  assert.equal(blocks.length, 1);
  const tokens = blocks[0].tokens;
  assert.equal(tokens[0].text, '<script>alert("x")</script> [x](javascript:alert(1)) ');
  const links = tokens.filter((token) => token.type === "link");
  assert.equal(links.length, 1);
  assert.equal(links[0].href, "https://example.com");
  const code = parseMarkdown("```\n<img src=x onerror=alert(1)>\n```");
  assert.deepEqual(code, [
    { type: "code", language: "", text: "<img src=x onerror=alert(1)>" },
  ]);
  assert.doesNotMatch(APP, /innerHTML/);
  assert.match(APP, /textContent/);
  assert.match(APP, /createTextNode/);
  assert.match(APP, /open_external_url/);
});
