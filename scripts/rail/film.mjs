// SPDX-License-Identifier: Apache-2.0
// Renders the demo film from the real page, frame by frame, so it is smooth on any machine.
//   pnpm web:build && node scripts/rail/film.mjs OUT_DIR    writes film.mp4 (silent) and beats.json
//   python3 scripts/rail/film-sound.py OUT_DIR              adds the sound effects: film-sound.mp4
// The transfer on screen is a REPLAY of a real one (fixtures/rail/page-transfer.testnet.json) with its recorded step
// times, amounts and hashes; the wait for the validators is skipped, and the film says so. It is not a live screen recording. The supply numbers are read from both chains while
// rendering. The captions, cards, pointer and row highlights are drawn over the page; the page is not changed.
import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const OUT = resolve(process.argv[2] ?? "out/film");
const ROOT = fileURLToPath(new URL("../../", import.meta.url));
const REPLAY = JSON.parse(readFileSync(join(ROOT, "fixtures/rail/page-transfer.testnet.json"), "utf8"));
const [W, H, SCALE, PORT, FPS] = [1152, 648, 1920 / 1152, 9466, 30];
mkdirSync(OUT, { recursive: true });
const work = mkdtempSync(join(tmpdir(), "rail-film-"));
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2" };
const site = createServer((req, res) => {
  const path = new URL(req.url, "http://x").pathname; // URL() has already resolved any ".."
  try {
    const body = readFileSync(join(ROOT, "web/dist", path === "/" ? "index.html" : path));
    res.writeHead(200, { "content-type": TYPES[extname(path)] ?? "text/html" }).end(body);
  } catch {
    res.writeHead(404).end();
  }
}).listen(0, "127.0.0.1");
await new Promise((r) => site.once("listening", r));
const chrome = spawn("google-chrome", ["--headless=new", `--remote-debugging-port=${PORT}`, `--user-data-dir=${join(work, "profile")}`, `--window-size=${W},${H}`, "--use-angle=gl-egl", "--enable-gpu", "--ignore-gpu-blocklist", "--hide-scrollbars", "--no-first-run", "--disable-extensions", "about:blank"], { stdio: "ignore" });
const cleanUp = () => {
  chrome.kill();
  site.close();
};
for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => (cleanUp(), process.exit(1)));
const real = (ms) => new Promise((r) => setTimeout(r, ms));

async function connect() {
  for (let i = 0; i < 80; i++) {
    try {
      const page = (await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json()).find((t) => t.type === "page");
      if (page) return new WebSocket(page.webSocketDebuggerUrl);
    } catch {}
    await real(250);
  }
  throw new Error("Chrome did not start");
}
const ws = await connect();
await new Promise((r) => (ws.onopen = r));
let seq = 0;
const waiting = new Map();
ws.onmessage = ({ data }) => {
  const m = JSON.parse(data);
  const p = waiting.get(m.id);
  if (!p) return;
  waiting.delete(m.id);
  m.error ? p.reject(new Error(JSON.stringify(m.error))) : p.resolve(m.result);
};
const send = (method, params = {}) => new Promise((resolve, reject) => {
  waiting.set(++seq, { resolve, reject });
  ws.send(JSON.stringify({ id: seq, method, params }));
});
const page = async (expression) => {
  const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? "page error");
  return r.result.value;
};
const headline = "document.querySelector('[role=timer]').parentElement.querySelector('[aria-live]').textContent";

/** Puts the page on a clock that this script moves, and answers the demo server's requests from the recording. */
function clock(replay) {
  const nativeTimeout = window.setTimeout.bind(window);
  const nativeNow = performance.now.bind(performance);
  const nativeFetch = window.fetch.bind(window);
  const epoch = Date.now();
  let now = 0;
  let id = 0;
  let clicked = null;
  let skipped = 0;
  let changed = true;
  const timers = new Map();
  let frames = [];
  const seen = new WeakMap();
  performance.now = () => now;
  Date.now = () => epoch + now;
  window.setTimeout = (fn, ms = 0, ...args) => (timers.set(++id, { fn: () => fn(...args), at: now + Math.max(0, ms) }), id);
  window.setInterval = (fn, ms = 0, ...args) => (timers.set(++id, { fn: () => fn(...args), at: now + ms, every: Math.max(1, ms) }), id);
  window.clearTimeout = window.clearInterval = (n) => void timers.delete(n);
  window.requestAnimationFrame = (fn) => (frames.push(fn), frames.length);
  const json = (body, status = 200) => Promise.resolve(new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json" } }));
  const transfer = () => {
    const ms = now - clicked - replay.preparingMs + skipped;
    const steps = replay.transfer.steps.filter((s) => s.ms <= ms);
    const arrived = steps.find((s) => s.name === "arrived");
    const done = steps.some((s) => s.name === "final");
    return { ...replay.transfer, state: done ? "done" : "running", ms: arrived ? arrived.ms : ms < 0 ? null : ms, steps };
  };
  window.fetch = (url, init) => {
    const path = String(url);
    if (path.endsWith("/api/status")) return json({ amount: replay.transfer.amount, closed: null, current: null, recent: [] });
    if (path.endsWith("/api/transfers/to-evm") && init?.method === "POST") return (clicked = now), json(transfer(), 202);
    if (/\/api\/transfers\/\d+$/.test(path)) return json(transfer());
    return nativeFetch(url, init); // the two chains
  };
  const settle = () => new Promise((r) => nativeTimeout(() => nativeTimeout(r, 0), 0));
  addEventListener("scroll", () => (changed = true), true);
  addEventListener("DOMContentLoaded", () => new MutationObserver(() => (changed = true)).observe(document, { subtree: true, childList: true, attributes: true, characterData: true }));
  const advance = async (ms) => {
    const until = now + ms;
    for (;;) {
      const next = [...timers].filter(([, t]) => t.at <= until).sort((a, b) => a[1].at - b[1].at)[0];
      if (!next) break;
      const [n, t] = next;
      now = Math.max(now, t.at);
      t.every ? (t.at = now + t.every) : timers.delete(n);
      t.fn();
      await settle();
    }
    now = until;
    const due = frames;
    frames = [];
    for (const f of due) f(now);
    await settle();
    let moving = false;
    for (const a of document.getAnimations()) {
      if (!seen.has(a)) seen.set(a, now), a.pause();
      const at = now - seen.get(a);
      moving = true;
      at >= a.effect.getComputedTiming().endTime ? a.finish() : (a.currentTime = at);
    }
    const dirty = changed || moving;
    changed = false;
    return dirty;
  };
  // Until filming starts, the clock follows real time so the page can load.
  let live = true;
  let last = nativeNow();
  (async () => {
    while (live) {
      const t = nativeNow();
      const step = t - last;
      last = t;
      await advance(step);
      await new Promise((r) => nativeTimeout(r, 16));
    }
  })();
  window.__clock = { advance, skipTo: (ms) => (skipped += ms - (now - clicked - replay.preparingMs + skipped)), async freeze() { live = false; await new Promise((r) => nativeTimeout(r, 200)); } };
}

const beats = [];
const list = [];
let frame = 0;
let shot = null;
const beat = (name, extra = {}) => beats.push({ name, at: Number((frame / FPS).toFixed(2)), ...extra });
/** Moves the film forward. A frame in which nothing changed reuses the last picture. */
async function run(ms) {
  for (let n = Math.round((ms / 1000) * FPS); n > 0; n--) {
    if ((await page(`window.__clock.advance(${1000 / FPS})`)) || !shot) {
      const { data } = await send("Page.captureScreenshot", { format: "jpeg", quality: 94, optimizeForSpeed: true });
      shot = join(work, `f${String(list.length).padStart(5, "0")}.jpg`);
      writeFileSync(shot, Buffer.from(data, "base64"));
      list.push({ file: shot, frames: 0 });
    }
    list.at(-1).frames++;
    frame++;
  }
}
async function until(expression, ms) {
  for (const end = frame + (ms / 1000) * FPS; frame < end; await run(1000 / FPS)) if (await page(expression)) return;
  throw new Error(`timed out: ${expression}`);
}
/** Starts something in the overlay without waiting for it: it plays as the clock moves. */
const film = (call) => page(`void window.__film.${call}`);
const say = async (text) => {
  beat("caption", { text });
  await film(`say(${JSON.stringify(text)})`);
};

function overlay() {
  const el = (css, parent = document.body) => Object.assign(parent.appendChild(document.createElement("div")), { style: css });
  const font = "font-family:var(--sik-font-sans);letter-spacing:-0.02em;";
  const card = el(`position:fixed;inset:0;z-index:90;background:var(--sik-canvas);color:var(--sik-ink);${font}opacity:0;pointer-events:none;transition:opacity .45s;display:grid;align-content:center;padding:0 96px`);
  const cap = el(`position:fixed;left:50%;bottom:30px;z-index:95;transform:translateX(-50%);${font}font-size:25px;font-weight:600;line-height:1.25;color:#fff;background:#12161c;padding:13px 24px;border-radius:10px;opacity:0;transition:opacity .25s;white-space:nowrap;pointer-events:none`);
  const fade = el("position:fixed;left:0;right:0;bottom:0;height:170px;z-index:94;pointer-events:none;opacity:0;transition:opacity .25s;background:linear-gradient(transparent,var(--sik-canvas) 45%)");
  const dot = el("position:fixed;left:0;top:0;z-index:99;width:26px;height:26px;transform:translate(900px,560px);transition:transform .9s cubic-bezier(.3,.7,.2,1);opacity:0;pointer-events:none");
  dot.innerHTML = '<svg width="26" height="26" viewBox="0 0 24 24"><path d="M5 2l14 11-7 1 4 7-3 1.5-4-7-4 4z" fill="#12161c" stroke="#fff" stroke-width="1.5"/></svg>';
  let y = 0;
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  window.__film = {
    async say(text) {
      cap.style.opacity = 0;
      fade.style.opacity = text ? 1 : 0;
      await wait(text ? 180 : 0);
      if (!text) return;
      cap.textContent = text;
      cap.style.opacity = 1;
    },
    async card(html) {
      if (html !== null) card.innerHTML = html;
      card.style.opacity = html === null ? 0 : 1;
      await wait(450);
    },
    async cardStep(i) {
      const n = card.querySelectorAll("[data-step]")[i];
      n.style.opacity = 1;
      n.querySelectorAll("[data-w]").forEach((b) => (b.style.transform = `scaleX(${b.dataset.w})`));
    },
    async scroll(to, ms = 1100) {
      const from = scrollY;
      const t0 = performance.now();
      await new Promise((done) => {
        const go = (t) => {
          const k = Math.min(1, Math.max(0, (t - t0) / ms));
          scrollTo(0, from + (to - from) * (k < 0.5 ? 4 * k ** 3 : 1 - (-2 * k + 2) ** 3 / 2));
          k < 1 ? requestAnimationFrame(go) : done();
        };
        requestAnimationFrame(go);
      });
    },
    top: (text, above) => {
      const h = [...document.querySelectorAll("main h2")].find((n) => n.textContent.startsWith(text));
      return Math.max(0, h.getBoundingClientRect().top + scrollY - above);
    },
    async point(selector) {
      const b = [...document.querySelectorAll("button")].find((n) => n.textContent.startsWith(selector)).getBoundingClientRect();
      const at = { x: b.left + b.width * 0.6, y: b.top + b.height * 0.55 };
      dot.style.opacity = 1;
      dot.style.transform = `translate(${at.x}px,${at.y}px)`;
      await wait(950);
      return at;
    },
    hidePointer() {
      dot.style.opacity = 0;
    },
    /** Dims every step of the transfer but the last; null brings them back. */
    lastStep(on) {
      const steps = [...document.querySelectorAll('section[aria-label="Send a transfer"] ol > li')];
      steps.forEach((li, n) => {
        li.style.transition = "opacity .35s";
        li.style.opacity = on === null || n === steps.length - 1 ? 1 : 0.25;
      });
    },
    /** Brings one recorded transfer to the middle and dims the others. */
    async record(note) {
      const rows = [...document.querySelectorAll("main tbody tr")];
      const r = rows.find((n) => n.textContent.includes(note));
      rows.forEach((n) => ((n.style.transition = "opacity .35s"), (n.style.opacity = n === r ? 1 : 0.25)));
      const box = r.getBoundingClientRect();
      await window.__film.scroll(box.top + scrollY - 300);
    },
    rows(i) {
      const ol = [...document.querySelectorAll("main h2")].find((n) => n.textContent.startsWith("What happens")).parentElement.querySelector("ol");
      [...ol.children].forEach((li, n) => {
        li.style.transition = "opacity .35s";
        li.style.opacity = i === null || n <= i ? 1 : 0.18;
      });
    },
  };
}

const row = (label, value, w, note) => `<div data-step style="opacity:0;transition:opacity .4s;margin-top:34px"><div style="display:flex;justify-content:space-between;align-items:baseline;font-size:27px;font-weight:600"><span>${label}</span><span style="font-variant-numeric:tabular-nums">${value}</span></div><div style="height:16px;margin-top:12px;border-radius:4px;background:var(--sik-line)"><div data-w="${w}" style="height:100%;border-radius:4px;background:var(--sik-accent);transform-origin:left;transform:scaleX(0);transition:transform 1.1s cubic-bezier(.2,.8,.2,1)"></div></div><div style="margin-top:8px;font-size:17px;color:var(--sik-ink-2);letter-spacing:0">${note}</div></div>`;
const step = (html, css = "") => `<div data-step style="opacity:0;transition:opacity .4s;${css}">${html}</div>`;

const TITLE = step("30 minutes", "font-size:104px;font-weight:650;letter-spacing:-0.045em;line-height:1") + step("That is how long my token took from Stellar to Monad.", "font-size:31px;color:var(--sik-ink-2);margin-top:18px") + step("So I built my own bridge.", "font-size:31px;font-weight:600;color:var(--sik-accent);margin-top:34px");
const WEAK = step("Not finished yet", "font-size:54px;font-weight:650;letter-spacing:-0.035em") + step("Test tokens only.", "font-size:29px;margin-top:26px") + step("I run all three signers myself, and nobody outside has audited it.", "font-size:29px;margin-top:12px") + step("The validators only check Stellar to Monad, not the way back.", "font-size:29px;margin-top:12px") + step("Next: a ZK prover, to make their check affordable on the main network.", "font-size:29px;font-weight:600;color:var(--sik-accent);margin-top:26px");
const END = step("Move your token between<br>Stellar and Monad in seconds", "font-size:58px;font-weight:650;letter-spacing:-0.04em;line-height:1.08") + step("Issuer Readiness Kit, open source", "font-size:27px;color:var(--sik-ink-2);margin-top:26px") + step("github.com/queency-mimi/issuer-readiness-kit", "font-size:27px;font-weight:600;color:var(--sik-accent);margin-top:10px");
const card = (html) => film(`card(${JSON.stringify(html)})`);
const supply = "/They match/.test(document.querySelector('main dl')?.innerText ?? '')";

try {
  await send("Page.enable");
  await send("Emulation.setDeviceMetricsOverride", { width: W, height: H, deviceScaleFactor: SCALE, mobile: false });
  await send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: "light" }] });
  await send("Page.addScriptToEvaluateOnNewDocument", { source: `(${clock})(${JSON.stringify(REPLAY)})` });
  await send("Page.navigate", { url: `http://127.0.0.1:${site.address().port}/` });
  for (const end = Date.now() + 40_000; !(await page(`!!document.querySelector('[role=timer]') && ${supply}`)); await real(300)) if (Date.now() > end) throw new Error("the page did not load, or a chain did not answer");
  await page(`document.fonts.ready.then(() => (${overlay})())`);
  await page("window.__clock.freeze()");
  await card(TITLE);
  await page("window.__clock.advance(600)"); // the card is up before the first frame
  await page("scrollTo(0, 208)");

  await run(300);
  await film("cardStep(0)"); beat("title");
  await run(1400);
  await film("cardStep(1)");
  await run(2300);
  await film("cardStep(2)"); beat("answer");
  await run(2100);

  await say("The same trip, on my bridge");
  await run(300);
  await card(null);
  await run(2000);
  await say("One real transfer, at its real speed");
  await run(1500);
  await film("point('Send')");
  await run(1100);
  beat("click");
  await page("[...document.querySelectorAll('button')].find((b) => b.textContent.startsWith('Send')).click()");
  await run(500);
  await film("hidePointer()");
  await until(`${headline}.startsWith('Burning')`, 3_000);
  await say("The tokens are destroyed on Stellar");
  await until(`${headline}.startsWith('Two of')`, 9_000); beat("burned");
  await say("Three signers each look it up. Two must agree.");
  await until(`${headline}.startsWith('Arrived')`, 9_000); beat("arrived");
  const took = await page("document.querySelector('[role=timer]').firstChild.textContent");
  await run(1300);
  await say(`Created on Monad, ${took} seconds after it left Stellar`);
  await run(3200);
  const proven = REPLAY.transfer.steps.find((s) => s.name === "proven").ms;
  const later = `${Math.floor(Math.round(proven / 1000) / 60)} min ${Math.round(proven / 1000) % 60} s`;
  await film("lastStep(true)");
  await say(`Skipping ahead to ${later}`);
  await run(1700);
  await page(`window.__clock.skipTo(${proven})`);
  // Part of the skipped wait: the page asks every five seconds, and none of that is filmed.
  for (let i = 0; !(await page("/checked their signatures/.test(document.querySelector('section[aria-label=\"Send a transfer\"] ol').textContent)")); i++) {
    if (i === 100) throw new Error("the page did not show the confirmation");
    await page("window.__clock.advance(100)");
  }
  shot = null; // the page changed while nothing was filmed
  beat("confirmed");
  await say("Now Stellar's own validators confirm it");
  await run(2700);
  await say("Monad checks their signatures, not my word.");
  await run(3500);

  await say("");
  await card(row("My USDT0 transfer", "30 minutes", 1, "Real money, on the route I used") + row("This bridge", `${took} seconds`, Math.max(Number(took) / 1800, 0.004), "Test tokens, on test networks"));
  await run(450);
  await film("cardStep(0)"); beat("bar");
  await run(1600);
  await film("cardStep(1)"); beat("bar");
  await run(3800);
  for (const end = Date.now() + 20_000; !(await page(supply)); await real(300)) if (Date.now() > end) throw new Error("the supply check did not match");
  await page("scrollTo(0, window.__film.top('Nothing extra', 150))");
  await say("Your own browser asks both chains: do the numbers match?");
  await run(300);
  await card(null);
  await run(3300); beat("match");
  await say("Every token that left Stellar is on Monad. No extras.");
  await run(3300);

  await film("rows(-1)");
  await film("scroll(window.__film.top('What happens', 84))");
  await say("Bridges get robbed. So I robbed mine.");
  await run(3000);
  await film("rows(0)"); beat("theft");
  await say("On a spare copy of the first version, I used my own keys to make 500 fake tokens");
  await run(3700);
  await film("rows(1)"); beat("alarm");
  await say("The watcher saw tokens with nothing behind them");
  await run(3000);
  await film("rows(3)"); beat("stopped");
  await say("It stopped both chains in 13.8 seconds. Nobody touched it.");
  await run(4200);

  await say("What if all my signers disappear?");
  await film("record('Every signer was switched off')");
  await run(2800); beat("confirmed");
  await say("I switched them all off. Stellar's validators still got 30 tokens across.");
  await run(4300);

  await say("");
  await card(WEAK);
  await run(450);
  for (let i = 0; i < 5; i++) {
    await film(`cardStep(${i})`); beat("line");
    await run(950);
  }
  await run(2300);
  await card(END);
  await film("cardStep(0)"); beat("end");
  await run(500);
  await film("cardStep(1)");
  await film("cardStep(2)");
  await run(4300);

  writeFileSync(join(work, "list.txt"), `${list.map((s) => `file '${s.file}'\nduration ${(s.frames / FPS).toFixed(5)}`).join("\n")}\nfile '${list.at(-1).file}'\n`);
  const code = await new Promise((r) => spawn("ffmpeg", ["-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i", join(work, "list.txt"), "-vf", `fps=${FPS},scale=1920:1080:flags=lanczos,format=yuv420p`, "-c:v", "libx264", "-preset", "veryfast", "-crf", "17", "-t", String(frame / FPS), "-movflags", "+faststart", join(OUT, "film.mp4")], { stdio: "inherit" }).on("exit", r));
  if (code !== 0) throw new Error("ffmpeg failed");
  writeFileSync(join(OUT, "beats.json"), `${JSON.stringify({ seconds: frame / FPS, transfer: Number(took), beats }, null, 2)}\n`);
  console.log(`transfer ${took} s, film ${(frame / FPS).toFixed(1)} s, ${list.length} pictures for ${frame} frames`);
} finally {
  ws.close();
  cleanUp();
  await real(600);
  rmSync(work, { recursive: true, force: true });
}
