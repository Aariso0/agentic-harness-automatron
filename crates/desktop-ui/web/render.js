const MAX_ROWS = 200;
const MAX_HISTORY = 200;
const MAX_SESSIONS = 50;
const HISTORY_KEY = "automatron.chat-history.v1";
const SESSIONS_KEY = "automatron.sessions.v1";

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
  const session = { id: 1, title: "New chat", history: [] };
  return {
    state: "offline",
    label: "Harness offline",
    detail: "Waiting for the harness",
    tone: "grey",
    answer: "",
    rows: [],
    consents: [],
    history: [],
    sessions: [session],
    activeSessionId: 1,
    nextSession: 2,
    nextEntry: 1,
    stopped: false,
    connected: false,
    complete: false,
    nextRow: 1,
  };
}

export function sanitizeHistory(value) {
  if (!Array.isArray(value)) {
    return [];
  }
  const entries = [];
  for (const [index, entry] of value.entries()) {
    if (!entry || (entry.role !== "user" && entry.role !== "assistant")) {
      continue;
    }
    const text = typeof entry.text === "string" ? entry.text : "";
    if (text.trim().length === 0) {
      continue;
    }
    const id = Number.isInteger(entry.id) && entry.id > 0 ? entry.id : index + 1;
    entries.push({ id, role: entry.role, text });
  }
  return entries.slice(-MAX_HISTORY);
}

export function loadHistory(storage) {
  try {
    if (!storage) {
      return [];
    }
    return sanitizeHistory(JSON.parse(storage.getItem(HISTORY_KEY) ?? "[]"));
  } catch {
    return [];
  }
}

export function saveHistory(storage, history) {
  try {
    if (!storage) {
      return false;
    }
    storage.setItem(HISTORY_KEY, JSON.stringify(sanitizeHistory(history)));
    return true;
  } catch {
    return false;
  }
}

export function sessionTitle(session) {
  const history = Array.isArray(session?.history) ? session.history : [];
  const first = history.find(
    (entry) => entry?.role === "user" && typeof entry.text === "string",
  );
  const clean = String(first?.text ?? "")
    .replace(/\s+/g, " ")
    .trim();
  if (clean.length === 0) {
    return "New chat";
  }
  return clean.length > 48 ? `${clean.slice(0, 47).trimEnd()}…` : clean;
}

export function sanitizeSessions(value) {
  if (!Array.isArray(value)) {
    return [];
  }
  const seen = new Set();
  const sessions = [];
  for (const entry of value) {
    if (
      !entry ||
      !Number.isInteger(entry.id) ||
      entry.id <= 0 ||
      seen.has(entry.id)
    ) {
      continue;
    }
    seen.add(entry.id);
    const history = sanitizeHistory(entry.history);
    sessions.push({ id: entry.id, title: sessionTitle({ history }), history });
    if (sessions.length >= MAX_SESSIONS) {
      break;
    }
  }
  return sessions;
}

export function loadSessions(storage) {
  try {
    if (!storage) {
      return { activeSessionId: null, sessions: [] };
    }
    const raw = storage.getItem(SESSIONS_KEY);
    if (raw !== null) {
      const parsed = JSON.parse(raw);
      const sessions = sanitizeSessions(
        Array.isArray(parsed) ? parsed : parsed?.sessions,
      );
      if (sessions.length > 0) {
        const wanted = Number.isInteger(parsed?.activeSessionId)
          ? parsed.activeSessionId
          : sessions[0].id;
        const activeSessionId = sessions.some((entry) => entry.id === wanted)
          ? wanted
          : sessions[0].id;
        return { activeSessionId, sessions };
      }
    }
    const legacy = loadHistory(storage);
    if (legacy.length > 0) {
      return {
        activeSessionId: 1,
        sessions: [
          { id: 1, title: sessionTitle({ history: legacy }), history: legacy },
        ],
      };
    }
    return { activeSessionId: null, sessions: [] };
  } catch {
    return { activeSessionId: null, sessions: [] };
  }
}

export function saveSessions(storage, sessions, activeSessionId) {
  try {
    if (!storage) {
      return false;
    }
    const clean = sanitizeSessions(sessions);
    const active = clean.some((entry) => entry.id === activeSessionId)
      ? activeSessionId
      : (clean[0]?.id ?? null);
    storage.setItem(
      SESSIONS_KEY,
      JSON.stringify({ version: 1, activeSessionId: active, sessions: clean }),
    );
    return true;
  } catch {
    return false;
  }
}

function activeSession(model) {
  return (
    model.sessions.find((entry) => entry.id === model.activeSessionId) ??
    model.sessions[0] ??
    null
  );
}

function defaultSession(id) {
  return { id, title: "New chat", history: [] };
}

function withActiveHistory(model, history) {
  const active = activeSession(model);
  if (!active) {
    return model;
  }
  const updated = { id: active.id, title: sessionTitle({ history }), history };
  const sessions = [
    updated,
    ...model.sessions.filter((entry) => entry.id !== active.id),
  ].slice(0, MAX_SESSIONS);
  return {
    ...model,
    sessions,
    activeSessionId: updated.id,
    history: updated.history,
  };
}

function appendHistory(model, role, text) {
  const trimmed = String(text ?? "").trim();
  const active = activeSession(model);
  if (trimmed.length === 0 || !active) {
    return model;
  }
  const entry = { id: model.nextEntry, role, text: trimmed };
  const history = [...active.history, entry].slice(-MAX_HISTORY);
  return withActiveHistory({ ...model, nextEntry: model.nextEntry + 1 }, history);
}

function recordAssistant(model, text) {
  const trimmed = String(text ?? "").trim();
  const last = activeSession(model)?.history.at(-1);
  if (
    trimmed.length === 0 ||
    (last?.role === "assistant" && last.text === trimmed)
  ) {
    return model;
  }
  return appendHistory(model, "assistant", trimmed);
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
    case "response_chunk": {
      const chunk = String(event.chunk ?? "");
      return {
        ...model,
        answer: model.complete ? chunk : model.answer + chunk,
        complete: false,
      };
    }
    case "response_complete":
      return recordAssistant({ ...model, complete: true }, model.answer);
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
        sessions: model.sessions,
        activeSessionId: model.activeSessionId,
        history: model.history,
        nextEntry: model.nextEntry,
        nextSession: model.nextSession,
      };
    }
    case "history": {
      const history = sanitizeHistory(action.payload);
      const active = activeSession(model);
      const id = active?.id ?? 1;
      const session = { id, title: sessionTitle({ history }), history };
      const sessions = active
        ? [session, ...model.sessions.filter((entry) => entry.id !== id)]
        : [session];
      const nextEntry =
        history.reduce((highest, entry) => Math.max(highest, entry.id), 0) + 1;
      return {
        ...model,
        sessions,
        activeSessionId: id,
        history,
        nextEntry,
        nextSession: Math.max(model.nextSession ?? 1, id + 1),
      };
    }
    case "sessions-restore": {
      const payload = action.payload ?? {};
      const sessions = sanitizeSessions(payload.sessions);
      if (sessions.length === 0) {
        const fresh = defaultSession(model.nextSession ?? 1);
        return {
          ...model,
          sessions: [fresh],
          activeSessionId: fresh.id,
          history: [],
          nextSession: fresh.id + 1,
          answer: "",
          rows: [],
          complete: false,
        };
      }
      const wanted = Number.isInteger(payload.activeSessionId)
        ? payload.activeSessionId
        : sessions[0].id;
      const active =
        sessions.find((entry) => entry.id === wanted) ?? sessions[0];
      const highestEntry = sessions.reduce(
        (highest, session) =>
          session.history.reduce(
            (inner, entry) => Math.max(inner, entry.id),
            highest,
          ),
        0,
      );
      const highestSession = sessions.reduce(
        (highest, session) => Math.max(highest, session.id),
        0,
      );
      return {
        ...model,
        sessions,
        activeSessionId: active.id,
        history: active.history,
        nextEntry: highestEntry + 1,
        nextSession: Math.max(highestSession + 1, model.nextSession ?? 1),
        answer: "",
        rows: [],
        complete: false,
      };
    }
    case "session-new": {
      const active = activeSession(model);
      if (active && active.history.length === 0) {
        return { ...model, answer: "", rows: [], complete: false };
      }
      const id = model.nextSession ?? 1;
      const session = defaultSession(id);
      const sessions = [session, ...model.sessions].slice(0, MAX_SESSIONS);
      return {
        ...model,
        sessions,
        activeSessionId: id,
        history: [],
        nextSession: id + 1,
        answer: "",
        rows: [],
        complete: false,
      };
    }
    case "session-select": {
      const target = model.sessions.find(
        (entry) => entry.id === action.payload?.id,
      );
      if (!target || target.id === model.activeSessionId) {
        return model;
      }
      return {
        ...model,
        activeSessionId: target.id,
        history: target.history,
        answer: "",
        rows: [],
        complete: false,
      };
    }
    case "session-delete": {
      const id = action.payload?.id;
      const remaining = model.sessions.filter((entry) => entry.id !== id);
      if (remaining.length === model.sessions.length) {
        return model;
      }
      let sessions = remaining;
      let nextSession = model.nextSession ?? 1;
      let active =
        sessions.find((entry) => entry.id === model.activeSessionId) ?? null;
      let switched = false;
      if (sessions.length === 0) {
        const fresh = defaultSession(nextSession);
        nextSession += 1;
        sessions = [fresh];
        active = fresh;
        switched = true;
      } else if (!active) {
        active = sessions[0];
        switched = true;
      }
      const next = {
        ...model,
        sessions,
        activeSessionId: active.id,
        nextSession,
        history: active.history,
      };
      if (!switched) {
        return next;
      }
      return { ...next, answer: "", rows: [], complete: false };
    }
    case "prompt-sent": {
      const withPrompt = appendHistory(model, "user", action.payload?.text);
      return { ...withPrompt, answer: "", complete: false };
    }
    case "prompt-cancelled": {
      const active = activeSession(model);
      const last = active?.history.at(-1);
      if (
        active &&
        last?.role === "user" &&
        last.text === String(action.payload?.text ?? "").trim()
      ) {
        return withActiveHistory(model, active.history.slice(0, -1));
      }
      return model;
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
      const withPrompt = appendHistory(model, "user", action.payload?.text);
      return {
        ...withPrompt,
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
      const text = String(action.payload?.text ?? "");
      const next = {
        ...model,
        ...status,
        answer: text,
        complete: true,
      };
      return recordAssistant(next, text);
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

function parseInline(source) {
  const text = String(source ?? "");
  const tokens = [];
  let plain = "";
  const flush = () => {
    if (plain.length > 0) {
      tokens.push({ type: "text", text: plain });
      plain = "";
    }
  };
  let index = 0;
  while (index < text.length) {
    const char = text[index];
    if (char === "`") {
      const end = text.indexOf("`", index + 1);
      if (end > index + 1) {
        flush();
        tokens.push({ type: "code", text: text.slice(index + 1, end) });
        index = end + 1;
        continue;
      }
    }
    if (char === "[") {
      const labelEnd = text.indexOf("](", index + 1);
      const urlEnd = labelEnd === -1 ? -1 : text.indexOf(")", labelEnd + 2);
      if (labelEnd > index + 1 && urlEnd > labelEnd + 2) {
        const label = text.slice(index + 1, labelEnd);
        const href = text.slice(labelEnd + 2, urlEnd).trim();
        if (/^https?:\/\/\S+$/i.test(href)) {
          flush();
          tokens.push({ type: "link", href, tokens: parseInline(label) });
          index = urlEnd + 1;
          continue;
        }
      }
    }
    const strong = text.startsWith("**", index)
      ? "**"
      : text.startsWith("__", index)
        ? "__"
        : null;
    if (strong) {
      const previous = index > 0 ? text[index - 1] : "";
      const next = text[index + 2] ?? "";
      const openingBoundary =
        strong === "**" || index === 0 || !/[A-Za-z0-9]/.test(previous);
      if (next && !/\s/.test(next) && openingBoundary) {
        const end = text.indexOf(strong, index + 2);
        if (end > index + 2 && !/\s/.test(text[end - 1])) {
          const after = text[end + 2] ?? "";
          const closingBoundary =
            strong === "**" || after.length === 0 || !/[A-Za-z0-9]/.test(after);
          if (closingBoundary) {
            flush();
            tokens.push({
              type: "strong",
              tokens: parseInline(text.slice(index + 2, end)),
            });
            index = end + 2;
            continue;
          }
        }
      }
    }
    if (char === "*" || char === "_") {
      const previous = index > 0 ? text[index - 1] : "";
      const next = text[index + 1] ?? "";
      const openingBoundary =
        char === "*" || index === 0 || !/[A-Za-z0-9]/.test(previous);
      if (next && !/\s/.test(next) && openingBoundary) {
        const end = text.indexOf(char, index + 1);
        if (end > index + 1 && !/\s/.test(text[end - 1])) {
          const after = text[end + 1] ?? "";
          const closingBoundary =
            char === "*" || after.length === 0 || !/[A-Za-z0-9]/.test(after);
          if (closingBoundary) {
            flush();
            tokens.push({ type: "em", tokens: parseInline(text.slice(index + 1, end)) });
            index = end + 1;
            continue;
          }
        }
      }
    }
    plain += char;
    index += 1;
  }
  flush();
  return tokens;
}

function startsBlock(line) {
  return (
    line.trim().startsWith("```") ||
    /^\s{0,3}#{1,6}\s+/.test(line) ||
    /^\s{0,3}([-*_])(?:\s*\1){2,}\s*$/.test(line) ||
    /^\s{0,3}([-*+]|\d+[.)])\s+/.test(line) ||
    /^\s{0,3}>\s?/.test(line)
  );
}

export function parseMarkdown(source) {
  const lines = String(source ?? "")
    .replace(/\r\n?/g, "\n")
    .split("\n");
  const blocks = [];
  let index = 0;
  while (index < lines.length) {
    const line = lines[index];
    if (line.trim().length === 0) {
      index += 1;
      continue;
    }
    const fence = line.trim().match(/^```(.*)$/);
    if (fence) {
      const language = fence[1].trim();
      const code = [];
      index += 1;
      while (index < lines.length && lines[index].trim() !== "```") {
        code.push(lines[index]);
        index += 1;
      }
      if (index < lines.length) {
        index += 1;
      }
      blocks.push({ type: "code", language, text: code.join("\n") });
      continue;
    }
    const heading = line.match(/^\s{0,3}(#{1,6})\s+(.*)$/);
    if (heading) {
      blocks.push({
        type: "heading",
        level: heading[1].length,
        tokens: parseInline(heading[2].trim()),
      });
      index += 1;
      continue;
    }
    if (/^\s{0,3}([-*_])(?:\s*\1){2,}\s*$/.test(line)) {
      blocks.push({ type: "hr" });
      index += 1;
      continue;
    }
    if (/^\s{0,3}>\s?/.test(line)) {
      const quote = [];
      while (index < lines.length && /^\s{0,3}>\s?/.test(lines[index])) {
        quote.push(lines[index].replace(/^\s{0,3}>\s?/, ""));
        index += 1;
      }
      blocks.push({ type: "quote", tokens: parseInline(quote.join("\n")) });
      continue;
    }
    if (/^\s{0,3}([-*+]|\d+[.)])\s+/.test(line)) {
      const ordered = /^\s{0,3}\d+[.)]\s+/.test(line);
      const items = [];
      while (index < lines.length) {
        const item = lines[index].match(/^\s{0,3}([-*+]|\d+[.)])\s+(.*)$/);
        if (!item) {
          break;
        }
        if (/^\d/.test(item[1]) !== ordered) {
          break;
        }
        let itemText = item[2];
        index += 1;
        while (
          index < lines.length &&
          /^\s{2,}\S/.test(lines[index]) &&
          !/^\s{0,3}([-*+]|\d+[.)])\s+/.test(lines[index])
        ) {
          itemText += `\n${lines[index].trim()}`;
          index += 1;
        }
        items.push(parseInline(itemText));
      }
      blocks.push({ type: "list", ordered, items });
      continue;
    }
    const paragraph = [line.trim()];
    index += 1;
    while (
      index < lines.length &&
      lines[index].trim().length > 0 &&
      !startsBlock(lines[index])
    ) {
      paragraph.push(lines[index].trim());
      index += 1;
    }
    blocks.push({ type: "paragraph", tokens: parseInline(paragraph.join("\n")) });
  }
  return blocks;
}

export { HISTORY_KEY, MAX_HISTORY, MAX_ROWS, MAX_SESSIONS, SESSIONS_KEY };
