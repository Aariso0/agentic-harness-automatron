const MAX_ROWS = 200;

const VISUAL = {
  idle: { state: "idle", label: "Idle", tone: "red" },
  thinking: { state: "working", label: "Working", tone: "blue" },
  executing: { state: "working", label: "Working", tone: "blue" },
  listening: { state: "working", label: "Working", tone: "blue" },
  terminated: { state: "stopped", label: "Stopped", tone: "grey" },
};

export function visualState(state) {
  return VISUAL[String(state ?? "").toLowerCase()] ?? {
    state: "unknown",
    label: "Unknown",
    tone: "grey",
  };
}

export function initialModel() {
  return {
    state: "offline",
    label: "Harness offline",
    detail: "Waiting for the harness",
    tone: "grey",
    answer: "",
    rows: [],
    consents: [],
    stopped: false,
    connected: false,
    complete: false,
    nextRow: 1,
  };
}

function appendRow(model, row) {
  const rows = [...model.rows, { id: model.nextRow, ...row }];
  return {
    ...model,
    rows: rows.slice(-MAX_ROWS),
    nextRow: model.nextRow + 1,
  };
}

function pushConsent(model, request) {
  if (!request?.id || model.consents.some((entry) => entry.request?.id === request.id)) {
    return model;
  }
  return { ...model, consents: [...model.consents, { request, scope: "once", can_approve: true }] };
}

function applyDaemon(model, event) {
  if (model.stopped) {
    return model;
  }
  switch (event?.type) {
    case "state_change": {
      const visual = visualState(event.state);
      return {
        ...model,
        ...visual,
        detail: event.reason ?? visual.label,
      };
    }
    case "response_chunk":
      return { ...model, answer: model.answer + String(event.chunk ?? ""), complete: false };
    case "response_complete":
      return { ...model, complete: true };
    case "transcript":
      return appendRow(model, {
        kind: "transcript",
        title: String(event.sender ?? "Agent"),
        detail: String(event.text ?? ""),
      });
    case "tool_event": {
      const tool = String(event.tool_name ?? "tool");
      const kind = String(event.event_kind ?? "event");
      const summary = event.error ?? event.output ?? "";
      return appendRow(model, {
        kind: "tool",
        title: tool,
        detail: summary ? `${kind} · ${summary}` : kind,
      });
    }
    case "consent_request":
      return pushConsent(model, event);
    case "error":
      return appendRow(model, {
        kind: "error",
        title: "Error",
        detail: String(event.message ?? ""),
      });
    case "session_terminated": {
      const visual = visualState("terminated");
      return {
        ...model,
        ...visual,
        stopped: true,
        detail: String(event.reason ?? "Stopped by operator"),
      };
    }
    default:
      return model;
  }
}

export function reduce(model, action) {
  switch (action?.kind) {
    case "ready": {
      const payload = action.payload ?? {};
      return {
        ...initialModel(),
        ...(payload.status ?? {}),
        consents: payload.consents?.requests ?? [],
        stopped: Boolean(payload.stopped),
        connected: Boolean(payload.connected),
      };
    }
    case "status":
      return { ...model, ...action.payload };
    case "control":
      return {
        ...model,
        stopped: Boolean(action.payload?.stopped),
        connected: Boolean(action.payload?.connected),
      };
    case "consent":
      return { ...model, consents: action.payload?.requests ?? [] };
    case "daemon":
      return applyDaemon(model, action.event);
    case "chat-start": {
      const provider = String(action.payload?.provider ?? "the model");
      return {
        ...model,
        state: "working",
        label: "Working",
        tone: "blue",
        detail: `Talking to ${provider}`,
        answer: "",
        complete: false,
      };
    }
    case "chat-complete": {
      const status = action.payload?.status ?? {};
      return {
        ...model,
        ...status,
        answer: String(action.payload?.text ?? ""),
        complete: true,
      };
    }
    case "chat-error": {
      const status = action.payload?.status ?? {};
      return appendRow(
        { ...model, ...status },
        {
          kind: "error",
          title: "Error",
          detail: String(action.payload?.message ?? "the model request failed"),
        },
      );
    }
    default:
      return model;
  }
}

export function statusView(model) {
  return {
    state: model.state,
    label: model.label,
    detail: model.detail,
    tone: model.tone,
    stopped: model.stopped,
    connected: model.connected,
  };
}

export function keyAction(input, model, uiState = {}) {
  if (input.key === "Escape") {
    return { type: "hide" };
  }
  if (input.key === "Tab") {
    return { type: input.shiftKey ? "focus-prev" : "focus-next" };
  }
  if (input.key !== "Enter") {
    return { type: "none" };
  }
  if (input.shiftKey) {
    return { type: "newline" };
  }
  if (input.ctrlKey || input.metaKey) {
    return { type: "none" };
  }
  if (uiState.consentApprove && Number(uiState.tier) >= 2 && !uiState.password) {
    return { type: "none" };
  }
  if (uiState.consentApprove) {
    return { type: "approve" };
  }
  if (String(uiState.prompt ?? "").trim().length > 0) {
    return { type: "submit" };
  }
  return { type: "none" };
}

export { MAX_ROWS };
