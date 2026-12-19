import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [debugPort, httpPort, outDir] = process.argv.slice(2);
if (!debugPort || !httpPort || !outDir) {
  console.error("usage: node states.mjs <debug-port> <http-port> <out-dir>");
  process.exit(2);
}

const STATES = ["idle", "working", "stopped", "offline"];

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function version() {
  const response = await fetch(`http://127.0.0.1:${debugPort}/json/version`);
  return response.json();
}

class Cdp {
  constructor(socket) {
    this.socket = socket;
    this.next = 1;
    this.pending = new Map();
    this.session = null;
    socket.addEventListener("message", (event) => {
      const message = JSON.parse(event.data);
      if (message.id === undefined) {
        return;
      }
      const entry = this.pending.get(message.id);
      if (!entry) {
        return;
      }
      this.pending.delete(message.id);
      if (message.error) {
        entry.reject(new Error(`${message.error.message} (${entry.method})`));
      } else {
        entry.resolve(message.result);
      }
    });
  }

  static async connect(url) {
    const socket = new WebSocket(url);
    await new Promise((resolve, reject) => {
      socket.addEventListener("open", resolve, { once: true });
      socket.addEventListener("error", () => reject(new Error(`cannot connect to ${url}`)), {
        once: true,
      });
    });
    return new Cdp(socket);
  }

  send(method, params = {}, sessionId = this.session) {
    const id = this.next++;
    const payload = { id, method, params };
    if (sessionId) {
      payload.sessionId = sessionId;
    }
    this.socket.send(JSON.stringify(payload));
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject, method });
    });
  }

  async evaluate(expression) {
    const result = await this.send("Runtime.evaluate", {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    if (result.exceptionDetails) {
      throw new Error(result.exceptionDetails.text ?? "the page threw");
    }
    return result.result.value;
  }
}

const readState = `(() => {
  const dot = document.querySelector(".status-dot");
  const palette = document.querySelector("#palette");
  const style = getComputedStyle(document.body);
  const box = (element) => {
    const rect = element.getBoundingClientRect();
    return { x: rect.x, y: rect.y, width: rect.width, height: rect.height };
  };
  return {
    state: document.body.dataset.state,
    tone: document.body.dataset.tone,
    brand: style.getPropertyValue("--tone").trim(),
    tint: style.getPropertyValue("--tone-soft").trim(),
    label: document.querySelector("#status-label").textContent,
    detail: document.querySelector("#status-detail").textContent,
    dot: getComputedStyle(dot).backgroundColor,
    dotBox: box(dot),
    paletteBox: box(palette),
    overflow: document.documentElement.scrollHeight - window.innerHeight,
  };
})()`;

const settle = `new Promise((resolve) => {
  const dot = document.querySelector(".status-dot");
  const probe = document.createElement("span");
  probe.style.color = "var(--tone)";
  document.body.appendChild(probe);
  const target = getComputedStyle(probe).color;
  const started = performance.now();
  const tick = () => {
    if (getComputedStyle(dot).backgroundColor === target || performance.now() - started > 2500) {
      probe.remove();
      requestAnimationFrame(() => requestAnimationFrame(() => resolve(true)));
      return;
    }
    requestAnimationFrame(tick);
  };
  tick();
})`;

async function waitForReport(cdp) {
  for (let attempt = 0; attempt < 100; attempt += 1) {
    const ready = await cdp.evaluate(
      `Boolean(document.body.dataset.state && document.body.dataset.tone && document.querySelector("#status-label"))`,
    );
    if (ready) {
      const state = await cdp.evaluate("document.body.dataset.state");
      if (state !== "offline" || attempt > 10) {
        return;
      }
    }
    await sleep(50);
  }
  throw new Error("the page did not apply a state");
}

const info = await version();
const cdp = await Cdp.connect(info.webSocketDebuggerUrl);
const { targetId } = await cdp.send("Target.createTarget", { url: "about:blank" });
const { sessionId } = await cdp.send("Target.attachToTarget", { targetId, flatten: true });
cdp.session = sessionId;

await cdp.send("Page.enable");
await cdp.send("Runtime.enable");
await cdp.send("Emulation.setDeviceMetricsOverride", {
  width: 680,
  height: 520,
  deviceScaleFactor: 1,
  mobile: false,
});

mkdirSync(outDir, { recursive: true });
const captured = [];

for (const state of STATES) {
  await cdp.send("Page.navigate", {
    url: `http://127.0.0.1:${httpPort}/index.html?s=${state}#${state}`,
  });
  await sleep(120);
  await waitForReport(cdp);
  await cdp.evaluate(settle);
  const report = await cdp.evaluate(readState);
  if (report.state !== state) {
    throw new Error(`${state}: the page applied ${report.state}`);
  }
  const shot = await cdp.send("Page.captureScreenshot", {
    format: "png",
    fromSurface: true,
    captureBeyondViewport: false,
  });
  writeFileSync(join(outDir, `${state}.png`), Buffer.from(shot.data, "base64"));
  writeFileSync(join(outDir, `${state}.json`), `${JSON.stringify(report, null, 2)}\n`);
  captured.push(report.state);
}

await cdp.send("Target.closeTarget", { targetId });
cdp.socket.close();

