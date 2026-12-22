#!/bin/sh
set -eu

cd "$(dirname "$0")/.."

root=$(mktemp -d)
out=${STATES_OUT:-/tmp/automatron-states}
port=${STATES_PORT:-8778}
debug=${STATES_DEBUG_PORT:-9223}
server_pid=
chrome_pid=

cleanup() {
  if [ -n "$chrome_pid" ]; then
    kill "$chrome_pid" 2>/dev/null || true
  fi
  if [ -n "$server_pid" ]; then
    kill "$server_pid" 2>/dev/null || true
  fi
  rm -rf "$root"
}
trap cleanup EXIT

browser=$(command -v google-chrome-stable || command -v chromium || command -v chromium-browser || true)
if [ -z "$browser" ]; then
  echo "states: install google-chrome-stable or chromium" >&2
  exit 1
fi

cp -r web/. "$root"/
python3 - "$root" <<'PY'
import pathlib
import sys

root = pathlib.Path(sys.argv[1])
page = (root / "index.html").read_text()
mock = """<script>
const state = (location.hash || "#idle").slice(1);
const views = {
  idle: { state: "idle", label: "Idle", detail: "Ready for a task", tone: "red", connected: true, stopped: false },
  working: { state: "working", label: "Working", detail: "Running a task", tone: "blue", connected: true, stopped: false },
  stopped: { state: "stopped", label: "Stopped", detail: "Agent stopped", tone: "grey", connected: true, stopped: true },
  offline: { state: "offline", label: "Harness offline", detail: "Waiting for the harness", tone: "grey", connected: false, stopped: false },
};
const view = views[state] || views.idle;
window.__TAURI__ = {
  core: { invoke: async (cmd) => {
    if (cmd === "ready") {
      return {
        status: { state: view.state, label: view.label, detail: view.detail, tone: view.tone },
        icons: { idle: "", working: "", stopped: "", offline: "" },
        consents: { requests: [] },
        stopped: view.stopped,
        connected: view.connected,
        settings: {
          provider: "openai",
          provider_label: "OpenAI",
          model: "gpt-6.3-astra",
          default_model: "gpt-6.3-astra",
          has_key: false,
          persisted: false,
        },
      };
    }
    return null;
  }},
  event: { listen: async () => () => {} },
};
</script>
"""
page = page.replace(
    '<link rel="stylesheet" href="styles.css" />',
    '<link rel="stylesheet" href="styles.css" />\n' + mock,
)
(root / "index.html").write_text(page)
PY

python3 -m http.server "$port" --bind 127.0.0.1 --directory "$root" >/dev/null 2>&1 &
server_pid=$!

"$browser" --headless=new --no-sandbox --disable-gpu --hide-scrollbars \
  --window-size=680,520 --remote-debugging-port="$debug" \
  --user-data-dir="$root/profile" about:blank >/dev/null 2>&1 &
chrome_pid=$!

waited=0
until curl -sf "http://127.0.0.1:$debug/json/version" >/dev/null 2>&1; do
  waited=$((waited + 1))
  if [ "$waited" -gt 100 ]; then
    echo "states: the browser did not open its debugging port" >&2
    exit 1
  fi
  sleep 0.1
done

node scripts/states.mjs "$debug" "$port" "$out"
python3 scripts/states_check.py "$out"
