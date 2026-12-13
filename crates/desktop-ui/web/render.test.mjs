import test from "node:test";
import assert from "node:assert/strict";

import {
  MAX_ROWS,
  initialModel,
  keyAction,
  reduce,
  statusView,
  visualState,
} from "./render.js";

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
