import { initialModel, keyAction, reduce, statusView } from "./render.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const elements = {
  root: document.querySelector("#palette"),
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
  notice: "",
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

function iconFor(state) {
  return icons[state] || icons.offline;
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

function setNotice(message) {
  ui.notice = message;
  elements.notice.textContent = message;
  elements.notice.hidden = message.length === 0;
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
      ? `Saved in the system keyring for ${llm.provider_label}.`
      : `Held for this session only for ${llm.provider_label}.`;
  }
  return llm.persisted
    ? `Key saved in the system keyring for ${llm.provider_label}.`
    : `Key held for this session only for ${llm.provider_label}.`;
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

function render() {
  const view = statusView(model);
  document.body.dataset.tone = view.tone;
  document.body.dataset.state = view.state;

  elements.logo.src = iconFor(view.state);
  elements.logo.alt = `Automatron ${view.label}`;
  elements.statusLabel.textContent = view.label;
  elements.statusDetail.textContent = view.detail || "";

  elements.answer.textContent = model.answer;
  elements.answer.hidden = model.answer.length === 0;

  elements.rows.replaceChildren(...model.rows.map(renderRow));
  elements.consents.replaceChildren(...model.consents.map(renderConsent));
  elements.consents.hidden = model.consents.length === 0;

  const daemonAccepts = view.connected && (view.state === "idle" || view.state === "working");
  const localChat = llm.configured;
  const canPrompt = !view.stopped && !ui.chatting && (localChat || daemonAccepts);
  elements.prompt.disabled = !canPrompt;
  elements.prompt.placeholder = ui.chatting
    ? "Waiting for the model"
    : localChat
      ? `Ask ${llm.provider_label}`
      : daemonAccepts
        ? "Ask Automatron to do something"
        : "The agent is not accepting prompts";
  elements.stop.disabled = !view.connected || view.stopped || !daemonAccepts;
  elements.resume.disabled = !view.stopped;

  setNotice(ui.notice);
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
    ui.prompt = "";
    elements.prompt.value = "";
    setNotice("");
    ui.chatting = true;
    model = reduce(model, {
      kind: "chat-start",
      payload: { provider: llm.provider_label },
    });
    render();
    try {
      const reply = await invoke("chat_prompt", { text });
      model = reduce(model, {
        kind: "chat-complete",
        payload: { text: reply, status: previous },
      });
    } catch (error) {
      model = reduce(model, {
        kind: "chat-error",
        payload: { message: String(error), status: previous },
      });
    } finally {
      ui.chatting = false;
      render();
    }
    return;
  }
  try {
    await invoke("submit_prompt", { text });
    ui.prompt = "";
    elements.prompt.value = "";
    setNotice("");
  } catch (error) {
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
      model = reduce(model, action(event.payload));
      render();
    });
  }
  await listen("harness://focus", () => {
    elements.prompt.focus();
  });

  const payload = await invoke("ready");
  icons = payload.icons;
  applySettings(payload.settings);
  model = reduce(model, { kind: "ready", payload });
  render();
  elements.prompt.focus();
}

boot().catch((error) => {
  setNotice(String(error));
});
