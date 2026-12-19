import {
  initialModel,
  keyAction,
  loadSessions,
  parseMarkdown,
  reduce,
  saveSessions,
  sessionTitle,
  statusView,
} from "./render.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const SIDEBAR_KEY = "automatron.sidebar-collapsed.v1";

const elements = {
  root: document.querySelector("#palette"),
  sidebar: document.querySelector("#sidebar"),
  sessions: document.querySelector("#sessions"),
  newSession: document.querySelector("#new-session"),
  sidebarToggle: document.querySelector("#sidebar-toggle"),
  sidebarCollapse: document.querySelector("#sidebar-collapse"),
  conversationTitle: document.querySelector("#conversation-title"),
  emptyState: document.querySelector("#empty-state"),
  composerModel: document.querySelector("#composer-model"),
  send: document.querySelector("#send"),
  workspace: document.querySelector("#workspace"),
  history: document.querySelector("#history"),
  logo: document.querySelector("#brand-logo"),
  statusLabel: document.querySelector("#status-label"),
  statusDetail: document.querySelector("#status-detail"),
  answer: document.querySelector("#answer"),
  rows: document.querySelector("#rows"),
  consents: document.querySelector("#consents"),
  prompt: document.querySelector("#prompt"),
  notice: document.querySelector("#notice"),
  stop: document.querySelector("#stop"),
  resume: document.querySelector("#resume"),
  settings: document.querySelector("#settings"),
  settingsToggle: document.querySelector("#settings-toggle"),
  settingsClose: document.querySelector("#settings-close"),
  settingsProvider: document.querySelector("#settings-provider"),
  settingsBaseUrlField: document.querySelector("#settings-base-url-field"),
  settingsBaseUrl: document.querySelector("#settings-base-url"),
  settingsModel: document.querySelector("#settings-model"),
  settingsKey: document.querySelector("#settings-key"),
  settingsKeyLabel: document.querySelector("#settings-key-label"),
  settingsStatus: document.querySelector("#settings-status"),
  settingsSave: document.querySelector("#settings-save"),
  settingsClear: document.querySelector("#settings-clear"),
};

const ui = {
  prompt: "",
  passwords: {},
  scopes: {},
  chatting: false,
};

let model = initialModel();
let icons = { idle: "", working: "", stopped: "", offline: "" };
let llm = {
  provider: "openai",
  provider_label: "OpenAI",
  model: "gpt-6.3-astra",
  default_model: "gpt-6.3-astra",
  base_url: "",
  has_key: false,
  configured: false,
  persisted: false,
};

let seenHistory = null;
let seenAnswer = "";

function iconFor(state) {
  return icons[state] || icons.offline;
}

function loadStoredSessions() {
  try {
    return loadSessions(window.localStorage);
  } catch {
    return { activeSessionId: null, sessions: [] };
  }
}

function storeSessions() {
  try {
    saveSessions(window.localStorage, model.sessions, model.activeSessionId);
  } catch {
    return;
  }
}

function loadSidebarCollapsed() {
  try {
    return window.localStorage.getItem(SIDEBAR_KEY) === "1";
  } catch {
    return false;
  }
}

function storeSidebarCollapsed(collapsed) {
  try {
    window.localStorage.setItem(SIDEBAR_KEY, collapsed ? "1" : "0");
  } catch {
    return;
  }
}

function renderInline(tokens, parent) {
  for (const token of tokens ?? []) {
    if (token.type === "strong" || token.type === "em") {
      const element = document.createElement(token.type === "strong" ? "strong" : "em");
      renderInline(token.tokens, element);
      parent.append(element);
    } else if (token.type === "code") {
      const code = document.createElement("code");
      code.textContent = token.text;
      parent.append(code);
    } else if (token.type === "link" && /^https?:\/\/\S+$/i.test(token.href)) {
      const link = document.createElement("a");
      link.href = token.href;
      link.dataset.external = token.href;
      link.rel = "noopener noreferrer";
      renderInline(token.tokens, link);
      parent.append(link);
    } else {
      parent.append(document.createTextNode(token.text ?? ""));
    }
  }
}

function renderMarkdown(text, className = "markdown") {
  const container = document.createElement("div");
  container.className = className;
  for (const block of parseMarkdown(text)) {
    if (block.type === "heading") {
      const heading = document.createElement(`h${block.level}`);
      renderInline(block.tokens, heading);
      container.append(heading);
    } else if (block.type === "paragraph") {
      const paragraph = document.createElement("p");
      renderInline(block.tokens, paragraph);
      container.append(paragraph);
    } else if (block.type === "code") {
      const pre = document.createElement("pre");
      const code = document.createElement("code");
      if (block.language) {
        code.dataset.language = block.language;
      }
      code.textContent = block.text;
      pre.append(code);
      container.append(pre);
    } else if (block.type === "list") {
      const list = document.createElement(block.ordered ? "ol" : "ul");
      for (const item of block.items) {
        const entry = document.createElement("li");
        renderInline(item, entry);
        list.append(entry);
      }
      container.append(list);
    } else if (block.type === "quote") {
      const quote = document.createElement("blockquote");
      renderInline(block.tokens, quote);
      container.append(quote);
    } else if (block.type === "hr") {
      container.append(document.createElement("hr"));
    }
  }
  return container;
}

function renderHistoryEntry(entry) {
  const card = document.createElement("article");
  card.className = `message message-${entry.role}`;
  card.dataset.role = entry.role;
  const role = document.createElement("span");
  role.className = "message-role";
  role.textContent = entry.role === "user" ? "You" : "Automatron";
  const body =
    entry.role === "assistant"
      ? renderMarkdown(entry.text, "message-text markdown")
      : document.createElement("p");
  if (entry.role !== "assistant") {
    body.className = "message-text";
    body.textContent = entry.text;
  }
  card.append(role, body);
  return card;
}

function tierOf(request) {
  if (request.tier) {
    return Number(request.tier);
  }
  return request.requires_password || request.is_high_risk ? 2 : 1;
}

function targetOf(request) {
  if (request.path) {
    return request.path;
  }
  if (request.consent?.target) {
    return request.consent.target;
  }
  return request.operation || request.id;
}

let noticeTimer = 0;

function setNotice(message) {
  const text = String(message ?? "");
  window.clearTimeout(noticeTimer);
  elements.notice.classList.remove("is-visible");
  if (text.length === 0) {
    elements.notice.hidden = true;
    elements.notice.textContent = "";
    return;
  }
  elements.notice.textContent = text;
  elements.notice.hidden = false;
  void elements.notice.offsetWidth;
  elements.notice.classList.add("is-visible");
  noticeTimer = window.setTimeout(() => {
    elements.notice.classList.remove("is-visible");
    elements.notice.hidden = true;
    elements.notice.textContent = "";
  }, 500);
}

function setSettingsStatus(message, tone = "") {
  elements.settingsStatus.textContent = message;
  if (tone) {
    elements.settingsStatus.dataset.tone = tone;
  } else {
    delete elements.settingsStatus.dataset.tone;
  }
}

function settingsSummary() {
  if (!llm.configured) {
    return "No model configured yet. Prompts run the built-in harness demo.";
  }
  if (llm.provider === "openai_compatible") {
    return llm.persisted
      ? `Saved on this computer for ${llm.provider_label}.`
      : `Held for this session only for ${llm.provider_label}.`;
  }
  return llm.persisted
    ? `Saved on this computer for ${llm.provider_label}.`
    : `Held for this session only for ${llm.provider_label}.`;
}

function syncProviderFields() {
  const provider = elements.settingsProvider.value;
  const compatible = provider === "openai_compatible";
  elements.settingsBaseUrlField.hidden = !compatible;
  elements.settingsKeyLabel.textContent = compatible ? "API key (optional)" : "API key";
  elements.settingsKey.placeholder = compatible
    ? "Optional for local endpoints"
    : (llm.has_key ? "Paste a new key to replace the saved one" : "Paste the provider key");
  elements.settingsModel.placeholder = compatible ? "model-name (required)" : llm.default_model;
}

function applySettings(view) {
  if (!view) {
    return;
  }
  llm = { ...llm, ...view };
  elements.settingsProvider.value = llm.provider;
  elements.settingsBaseUrl.value = llm.base_url || "";
  elements.settingsModel.value = llm.model;
  syncProviderFields();
  elements.settingsKey.value = "";
  setSettingsStatus(settingsSummary());
}

function settingsOpen() {
  return !elements.settings.hidden;
}

function openSettings() {
  applySettings(llm);
  elements.settings.hidden = false;
  elements.settingsToggle.setAttribute("aria-expanded", "true");
  if (llm.configured) {
    elements.settingsProvider.focus();
  } else if (elements.settingsProvider.value === "openai_compatible") {
    elements.settingsBaseUrl.focus();
  } else {
    elements.settingsKey.focus();
  }
}

function closeSettings() {
  elements.settings.hidden = true;
  elements.settingsToggle.setAttribute("aria-expanded", "false");
  elements.prompt.focus();
}

function toggleSettings() {
  if (settingsOpen()) {
    closeSettings();
  } else {
    openSettings();
  }
}

async function saveSettings() {
  const provider = elements.settingsProvider.value;
  const model = elements.settingsModel.value.trim();
  const apiKey = elements.settingsKey.value.trim();
  const baseUrl = elements.settingsBaseUrl.value.trim();
  if (provider === "openai_compatible" && baseUrl.length === 0) {
    setSettingsStatus("Enter a base URL for the OpenAI-compatible provider.", "error");
    elements.settingsBaseUrl.focus();
    return;
  }
  if (provider === "openai_compatible" && model.length === 0) {
    setSettingsStatus("Enter a model name for the OpenAI-compatible provider.", "error");
    elements.settingsModel.focus();
    return;
  }
  const keepExistingKey = provider !== "openai_compatible" && apiKey.length === 0 && llm.has_key && provider === llm.provider;
  if (provider !== "openai_compatible" && apiKey.length === 0 && !keepExistingKey) {
    setSettingsStatus("Paste an API key first.", "error");
    elements.settingsKey.focus();
    return;
  }
  try {
    const view = await invoke("save_llm_settings", {
      provider,
      model: model.length > 0 ? model : null,
      apiKey,
      baseUrl: baseUrl.length > 0 ? baseUrl : null,
    });
    applySettings(view);
    setSettingsStatus(
      view.persisted
        ? "Saved to the system keyring."
        : "Saved for this session; the system keyring is not available.",
      view.persisted ? "" : "error",
    );
    render();
  } catch (error) {
    setSettingsStatus(String(error), "error");
  }
}

async function clearSettings() {
  try {
    const view = await invoke("clear_llm_settings");
    applySettings(view);
    setSettingsStatus("API key cleared.");
    render();
  } catch (error) {
    setSettingsStatus(String(error), "error");
  }
}

function renderRow(row) {
  const item = document.createElement("li");
  item.className = `row row-${row.kind}`;
  const title = document.createElement("span");
  title.className = "row-title";
  title.textContent = row.title;
  const detail = document.createElement("span");
  detail.className = "row-detail";
  detail.textContent = row.detail;
  item.append(title, detail);
  return item;
}

function scopeButton(requestId, scope, active) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "scope";
  button.dataset.scope = scope;
  button.dataset.request = requestId;
  button.setAttribute("aria-pressed", active ? "true" : "false");
  button.textContent = scope;
  return button;
}

function renderConsent(entry) {
  const request = entry.request ?? {};
  const requestId = request.id ?? "";
  const tier = tierOf(request);
  const scope = ui.scopes[requestId] ?? entry.scope ?? "once";
  ui.scopes[requestId] = scope;

  const card = document.createElement("section");
  card.className = "consent";
  card.dataset.request = requestId;

  const header = document.createElement("header");
  header.className = "consent-header";
  const heading = document.createElement("span");
  heading.textContent = "Approval required";
  const badge = document.createElement("span");
  badge.className = "tier";
  badge.textContent = `Tier ${tier}`;
  header.append(heading, badge);

  const target = document.createElement("p");
  target.className = "consent-target";
  target.textContent = targetOf(request);

  const reason = document.createElement("p");
  reason.className = "consent-reason";
  reason.textContent = request.reason || request.operation || "";

  const meta = document.createElement("p");
  meta.className = "consent-meta";
  meta.textContent = [request.consent?.risk ?? (request.is_high_risk ? "high" : "mutation")]
    .concat(request.consent?.args_summary ? [request.consent.args_summary] : [])
    .join(" · ");

  const scopes = document.createElement("div");
  scopes.className = "scopes";
  for (const value of ["once", "session", "persistent"]) {
    scopes.append(scopeButton(requestId, value, value === scope));
  }

  card.append(header, target, reason, meta, scopes);

  if (tier >= 2) {
    const password = document.createElement("input");
    password.className = "consent-password";
    password.type = "password";
    password.autocomplete = "off";
    password.placeholder = "Tier 2 password";
    password.value = ui.passwords[requestId] ?? "";
    password.dataset.password = requestId;
    card.append(password);
  }

  const actions = document.createElement("div");
  actions.className = "consent-actions";
  const deny = document.createElement("button");
  deny.type = "button";
  deny.className = "ghost danger";
  deny.dataset.consent = "deny";
  deny.dataset.request = requestId;
  deny.textContent = "Deny";
  const approve = document.createElement("button");
  approve.type = "button";
  approve.className = "primary";
  approve.dataset.consent = "approve";
  approve.dataset.request = requestId;
  approve.textContent = "Approve";
  approve.disabled = tier >= 2 && !(ui.passwords[requestId] ?? "");
  actions.append(deny, approve);

  card.append(actions);
  return card;
}

function renderSessionRow(session) {
  const item = document.createElement("li");
  item.className = "session-item";
  const active = session.id === model.activeSessionId;
  if (active) {
    item.classList.add("is-active");
  }
  const titleText = sessionTitle(session);
  const select = document.createElement("button");
  select.type = "button";
  select.className = "session-select";
  select.dataset.session = String(session.id);
  select.setAttribute("aria-current", active ? "page" : "false");
  select.title = titleText;
  const title = document.createElement("span");
  title.className = "session-title";
  title.textContent = titleText;
  select.append(title);
  const remove = document.createElement("button");
  remove.type = "button";
  remove.className = "session-delete";
  remove.dataset.deleteSession = String(session.id);
  remove.title = "Delete chat";
  remove.setAttribute("aria-label", `Delete ${titleText}`);
  remove.textContent = "×";
  item.append(select, remove);
  return item;
}

function renderSessions() {
  elements.sessions.replaceChildren(...model.sessions.map(renderSessionRow));
  const active =
    model.sessions.find((entry) => entry.id === model.activeSessionId) ??
    model.sessions[0];
  elements.conversationTitle.textContent = active
    ? sessionTitle(active)
    : "New chat";
}

function resizeComposer() {
  elements.prompt.style.height = "auto";
  const next = Math.min(Math.max(elements.prompt.scrollHeight, 20), 140);
  elements.prompt.style.height = `${next}px`;
  elements.prompt.style.overflowY =
    elements.prompt.scrollHeight > 140 ? "auto" : "hidden";
}

function clearPrompt() {
  ui.prompt = "";
  elements.prompt.value = "";
  resizeComposer();
}

function render() {
  const view = statusView(model);
  document.body.dataset.tone = view.tone;
  document.body.dataset.state = view.state;

  const icon = iconFor(view.state);
  elements.logo.hidden = !icon;
  elements.logo.src = icon;
  elements.logo.alt = `Automatron ${view.label}`;
  elements.statusLabel.textContent = view.label;
  elements.statusDetail.textContent = view.detail || "";

  renderSessions();
  elements.composerModel.textContent = llm.configured
    ? `${llm.provider_label} · ${llm.model}`
    : "Harness demo";

  elements.history.replaceChildren(...model.history.map(renderHistoryEntry));
  elements.history.hidden = model.history.length === 0;

  const streaming = !model.complete && model.answer.length > 0;
  elements.answer.replaceChildren();
  if (streaming) {
    elements.answer.append(renderMarkdown(model.answer));
  }
  elements.answer.hidden = !streaming;

  elements.rows.replaceChildren(...model.rows.map(renderRow));
  elements.consents.replaceChildren(...model.consents.map(renderConsent));
  elements.consents.hidden = model.consents.length === 0;
  elements.emptyState.hidden =
    model.history.length > 0 ||
    model.answer.length > 0 ||
    model.rows.length > 0 ||
    model.consents.length > 0;

  const daemonAccepts = view.connected && (view.state === "idle" || view.state === "working");
  const localChat = llm.configured;
  const canPrompt = !view.stopped && !ui.chatting && (localChat || daemonAccepts);
  elements.prompt.disabled = !canPrompt;
  elements.prompt.placeholder = ui.chatting
    ? "Waiting for the model"
    : localChat
      ? `Message ${llm.provider_label}`
      : daemonAccepts
        ? "How can I help you today?"
        : "The agent is not accepting prompts";
  elements.send.disabled = !canPrompt || ui.prompt.trim().length === 0;
  elements.stop.disabled = !view.connected || view.stopped || !daemonAccepts;
  elements.resume.disabled = !view.stopped;
  elements.newSession.disabled = ui.chatting;
  for (const button of elements.sessions.querySelectorAll("button")) {
    button.disabled = ui.chatting;
  }

  const follow = model.history !== seenHistory || model.answer !== seenAnswer;
  seenHistory = model.history;
  seenAnswer = model.answer;
  if (follow) {
    elements.workspace.scrollTop = elements.workspace.scrollHeight;
  }
}

function dispatch(action) {
  const beforeSessions = model.sessions;
  const beforeActive = model.activeSessionId;
  model = reduce(model, action);
  if (model.sessions !== beforeSessions || model.activeSessionId !== beforeActive) {
    storeSessions();
  }
  render();
}

function startNewSession() {
  if (ui.chatting) {
    return;
  }
  setNotice("");
  dispatch({ kind: "session-new" });
  elements.prompt.focus();
}

function selectSession(id) {
  if (ui.chatting) {
    return;
  }
  setNotice("");
  dispatch({ kind: "session-select", payload: { id } });
  elements.prompt.focus();
}

function deleteSession(id) {
  if (ui.chatting) {
    return;
  }
  setNotice("");
  dispatch({ kind: "session-delete", payload: { id } });
  elements.prompt.focus();
}

function setSidebarCollapsed(collapsed) {
  elements.root.classList.toggle("sidebar-collapsed", collapsed);
  storeSidebarCollapsed(collapsed);
}

function focusables() {
  return [
    ...elements.root.querySelectorAll(
      "button:not([disabled]), input:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex='-1'])",
    ),
  ].filter((element) => element.offsetParent !== null);
}

function cycleFocus(direction) {
  const list = focusables();
  if (list.length === 0) {
    return;
  }
  const current = list.indexOf(document.activeElement);
  const next = current === -1 ? 0 : (current + direction + list.length) % list.length;
  list[next].focus();
}

async function hide() {
  try {
    await invoke("hide_palette");
  } catch (error) {
    setNotice(String(error));
  }
}

async function submitPrompt() {
  const text = ui.prompt.trim();
  if (text.length === 0 || ui.chatting) {
    return;
  }
  if (llm.configured && !model.stopped) {
    const previous = statusView(model);
    clearPrompt();
    setNotice("");
    ui.chatting = true;
    dispatch({
      kind: "chat-start",
      payload: { provider: llm.provider_label, text },
    });
    try {
      const reply = await invoke("chat_prompt", { text });
      ui.chatting = false;
      dispatch({
        kind: "chat-complete",
        payload: { text: reply, status: previous },
      });
    } catch (error) {
      ui.chatting = false;
      dispatch({
        kind: "chat-error",
        payload: { message: String(error), status: previous },
      });
    }
    return;
  }
  dispatch({ kind: "prompt-sent", payload: { text } });
  try {
    await invoke("submit_prompt", { text });
    clearPrompt();
    setNotice("");
  } catch (error) {
    dispatch({ kind: "prompt-cancelled", payload: { text } });
    setNotice(String(error));
  }
}

async function answerConsent(requestId, approved) {
  const scope = ui.scopes[requestId] ?? "once";
  const password = ui.passwords[requestId] ?? "";
  try {
    await invoke("answer_consent", {
      requestId,
      approved,
      scope,
      password: password.length > 0 ? password : null,
    });
    delete ui.passwords[requestId];
    delete ui.scopes[requestId];
    setNotice("");
  } catch (error) {
    setNotice(String(error));
  }
}

async function stopAgent() {
  try {
    await invoke("stop_agent");
    setNotice("");
  } catch (error) {
    setNotice(String(error));
  }
}

async function resumeAgent() {
  try {
    await invoke("resume_agent");
    setNotice("");
  } catch (error) {
    setNotice(String(error));
  }
}

function handleKey(event) {
  const consentApprove = event.target?.dataset?.consent === "approve";
  const action = keyAction(event, model, {
    prompt: event.target === elements.prompt ? elements.prompt.value : ui.prompt,
    consentApprove,
    tier: consentApprove ? tierOf(model.consents.find((entry) => entry.request?.id === event.target.dataset.request)?.request ?? {}) : 1,
    password: consentApprove ? ui.passwords[event.target.dataset.request] ?? "" : "",
  });
  switch (action.type) {
    case "submit":
      event.preventDefault();
      submitPrompt();
      break;
    case "newline":
      break;
    case "hide":
      event.preventDefault();
      if (settingsOpen()) {
        closeSettings();
      } else {
        hide();
      }
      break;
    case "focus-next":
      event.preventDefault();
      cycleFocus(1);
      break;
    case "focus-prev":
      event.preventDefault();
      cycleFocus(-1);
      break;
    case "approve":
      event.preventDefault();
      answerConsent(event.target.dataset.request, true);
      break;
    default:
      break;
  }
}

elements.prompt.addEventListener("input", () => {
  ui.prompt = elements.prompt.value;
  resizeComposer();
  elements.send.disabled =
    elements.prompt.disabled || ui.prompt.trim().length === 0;
});

elements.root.addEventListener("keydown", handleKey);
document.addEventListener("keydown", (event) => {
  if (event.defaultPrevented || event.key !== "Escape") {
    return;
  }
  event.preventDefault();
  if (settingsOpen()) {
    closeSettings();
  } else {
    hide();
  }
});

elements.settings.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    closeSettings();
    return;
  }
  if (event.key === "Enter") {
    event.stopPropagation();
    if (event.target.matches("input")) {
      event.preventDefault();
      saveSettings();
    }
  }
});

elements.root.addEventListener("click", (event) => {
  const link = event.target.closest("a[data-external]");
  if (link) {
    event.preventDefault();
    invoke("open_external_url", { url: link.dataset.external }).catch((error) => {
      setNotice(String(error));
    });
    return;
  }
  if (event.target.closest("#new-session")) {
    startNewSession();
    return;
  }
  if (event.target.closest("#sidebar-collapse")) {
    setSidebarCollapsed(true);
    return;
  }
  if (event.target.closest("#sidebar-toggle")) {
    setSidebarCollapsed(false);
    elements.prompt.focus();
    return;
  }
  const deleteSessionButton = event.target.closest("[data-delete-session]");
  if (deleteSessionButton) {
    event.preventDefault();
    event.stopPropagation();
    deleteSession(Number(deleteSessionButton.dataset.deleteSession));
    return;
  }
  const sessionButton = event.target.closest("[data-session]");
  if (sessionButton) {
    selectSession(Number(sessionButton.dataset.session));
    return;
  }
  if (event.target.closest("#send")) {
    submitPrompt();
    return;
  }
  if (event.target.closest("#settings-toggle")) {
    toggleSettings();
    return;
  }
  if (event.target.closest("#settings-close")) {
    closeSettings();
    return;
  }
  if (event.target.closest("#settings-save")) {
    saveSettings();
    return;
  }
  if (event.target.closest("#settings-clear")) {
    clearSettings();
    return;
  }
  const scope = event.target.closest("[data-scope]");
  if (scope) {
    ui.scopes[scope.dataset.request] = scope.dataset.scope;
    render();
    return;
  }
  const consent = event.target.closest("[data-consent]");
  if (consent) {
    answerConsent(consent.dataset.request, consent.dataset.consent === "approve");
    return;
  }
  if (event.target.closest("#stop")) {
    stopAgent();
    return;
  }
  if (event.target.closest("#resume")) {
    resumeAgent();
  }
});

elements.settingsProvider.addEventListener("change", () => {
  const selected = elements.settingsProvider.options[elements.settingsProvider.selectedIndex];
  elements.settingsModel.value = "";
  elements.settingsBaseUrl.value = llm.provider === elements.settingsProvider.value ? (llm.base_url || "") : "";
  llm.default_model = selected?.dataset?.model ?? "";
  syncProviderFields();
});

elements.root.addEventListener("input", (event) => {
  const requestId = event.target?.dataset?.password;
  if (!requestId) {
    return;
  }
  ui.passwords[requestId] = event.target.value;
  const approve = elements.root.querySelector(
    `[data-consent="approve"][data-request="${requestId}"]`,
  );
  if (approve) {
    approve.disabled = event.target.value.length === 0;
  }
});

function bindResizeHandles() {
  const windowApi = window.__TAURI__?.window;
  if (!windowApi?.getCurrentWindow) {
    return;
  }
  const current = windowApi.getCurrentWindow();
  for (const handle of document.querySelectorAll("[data-resize]")) {
    handle.addEventListener("pointerdown", (event) => {
      if (event.button !== 0) {
        return;
      }
      event.preventDefault();
      try {
        const pending = current.startResizeDragging(handle.dataset.resize);
        if (pending && typeof pending.catch === "function") {
          pending.catch(() => {});
        }
      } catch {
        return;
      }
    });
  }
}

async function boot() {
  for (const [name, action] of [
    [
      "harness://status",
      (payload) => ({ kind: "status", payload }),
    ],
    [
      "harness://control",
      (payload) => ({ kind: "control", payload }),
    ],
    [
      "harness://consent",
      (payload) => ({ kind: "consent", payload }),
    ],
    [
      "harness://event",
      (payload) => ({ kind: "daemon", event: payload }),
    ],
  ]) {
    await listen(name, (event) => {
      dispatch(action(event.payload));
    });
  }
  await listen("harness://focus", () => {
    elements.prompt.focus();
  });

  const storedSessions = loadStoredSessions();
  if (storedSessions.sessions.length > 0) {
    model = reduce(model, { kind: "sessions-restore", payload: storedSessions });
  }
  const payload = await invoke("ready");
  icons = payload.icons;
  applySettings(payload.settings);
  model = reduce(model, { kind: "ready", payload });
  storeSessions();
  if (loadSidebarCollapsed()) {
    elements.root.classList.add("sidebar-collapsed");
  }
  render();
  resizeComposer();
  elements.prompt.focus();
}

bindResizeHandles();
window.addEventListener("pagehide", storeSessions);

boot().catch((error) => {
  setNotice(String(error));
});
