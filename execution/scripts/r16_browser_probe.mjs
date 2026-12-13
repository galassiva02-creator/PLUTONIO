// T-99 (blueprint 1.6.0 §5, scelta V-2): prova a tre del browser SENZA modello. La lancia r16_windows.ps1 -Step browser.
// Per ognuno dei tre (Playwright MCP, Chrome DevTools MCP, agent-browser), già installati a versione fissata nella
// cartella separata --dir: tempo di avvio, numero di strumenti, peso delle loro descrizioni, apertura di una pagina
// locale (servita da qui, su 127.0.0.1) e lettura dei suoi elementi, con un profilo del browser temporaneo.
// Non tocca Claude Code, non usa l'abbonamento, non apre pagine fuori dal computer. Scrive solo il rapporto --out.
//
//   node r16_browser_probe.mjs --dir <cartella npm> --out <rapporto.json> [--exe <browser>] [--no-sandbox]
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { writeFileSync } from "node:fs";
import { join } from "node:path";

const arg = (k) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : undefined; };
const dir = arg("--dir");
const out = arg("--out");
const exe = arg("--exe");
const noSandbox = process.argv.includes("--no-sandbox");
if (!dir || !out) { console.error("uso: --dir <cartella> --out <rapporto.json>"); process.exit(2); }

const PAGE = "<html><head><title>Prova Plutonio</title></head><body><h1>Ciao</h1><button>Premi qui</button></body></html>";
const server = createServer((_, res) => { res.writeHead(200, { "Content-Type": "text/html; charset=utf-8" }); res.end(PAGE); });
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const url = `http://127.0.0.1:${server.address().port}/`;
const env = { ...process.env, NO_PROXY: "127.0.0.1,localhost", no_proxy: "127.0.0.1,localhost", CHROME_DEVTOOLS_MCP_NO_USAGE_STATISTICS: "1" };

function mcpClient(args) {
  const p = spawn(process.execPath, args, { env, stdio: ["pipe", "pipe", "ignore"] });
  let buf = "";
  const waiting = new Map();
  p.stdout.on("data", (d) => {
    buf += d;
    let i;
    while ((i = buf.indexOf("\n")) >= 0) {
      const line = buf.slice(0, i); buf = buf.slice(i + 1);
      try { const m = JSON.parse(line); if (waiting.has(m.id)) { waiting.get(m.id)(m); waiting.delete(m.id); } } catch { /* righe non JSON */ }
    }
  });
  let id = 0;
  const rpc = (method, params = {}, ms = 60000) => new Promise((ok, ko) => {
    const n = ++id;
    const t = setTimeout(() => ko(new Error(`${method}: nessuna risposta in ${ms / 1000} s`)), ms);
    waiting.set(n, (m) => { clearTimeout(t); ok(m); });
    p.stdin.write(JSON.stringify({ jsonrpc: "2.0", id: n, method, params }) + "\n");
  });
  const note = (method) => p.stdin.write(JSON.stringify({ jsonrpc: "2.0", method }) + "\n");
  return { p, rpc, note };
}
const text = (r) => JSON.stringify(r?.result?.content ?? r?.error ?? "");

async function probeMcp(name, args, navigate) {
  const row = { name, ok: false };
  const c = mcpClient(args);
  try {
    let t = Date.now();
    const init = await c.rpc("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "plutonio-r16", version: "1" } });
    row.start_ms = Date.now() - t;
    row.server = init.result?.serverInfo ?? null;
    c.note("notifications/initialized");
    const tools = (await c.rpc("tools/list")).result.tools;
    row.tools = tools.length;
    row.tools_chars = JSON.stringify(tools).length;
    t = Date.now();
    row.page_seen = await navigate(c.rpc);
    row.page_ms = Date.now() - t;
    row.ok = row.page_seen === true;
  } catch (e) {
    row.error = String(e.message ?? e).slice(0, 300);
  } finally {
    c.p.kill();
  }
  return row;
}

const results = [];
const bin = (...p) => join(dir, "node_modules", ...p);

// 1. Playwright MCP: profilo temporaneo (--isolated), senza finestra.
const pw = ["--isolated", "--headless", ...(exe ? ["--executable-path", exe] : []), ...(noSandbox ? ["--no-sandbox"] : [])];
results.push(await probeMcp("playwright-mcp", [bin("@playwright", "mcp", "cli.js"), ...pw], async (rpc) => {
  const n = await rpc("tools/call", { name: "browser_navigate", arguments: { url } }, 90000);
  if (n.result?.isError) throw new Error(text(n).slice(0, 300));
  const s = await rpc("tools/call", { name: "browser_snapshot", arguments: {} });
  return text(s).includes("Premi qui");
}));

// 2. Chrome DevTools MCP: profilo temporaneo, statistiche d'uso e CrUX spente.
const cd = ["--isolated", "--headless", "--no-usage-statistics", "--no-performance-crux", ...(exe ? ["-e", exe] : []), ...(noSandbox ? ["--chromeArg=--no-sandbox"] : [])];
results.push(await probeMcp("chrome-devtools-mcp", [bin("chrome-devtools-mcp", "out", "Default", "gen", "src", "bin", "chrome-devtools-mcp.js"), ...cd], async (rpc) => {
  const n = await rpc("tools/call", { name: "new_page", arguments: { url } }, 90000);
  if (n.result?.isError) throw new Error(text(n).slice(0, 300));
  const m = text(n).match(/(\d+): Prova Plutonio[^\n\\]*\[selected\]/);
  if (!m) return false;
  const s = await rpc("tools/call", { name: "take_snapshot", arguments: { pageId: Number(m[1]) } });
  return text(s).includes("Premi qui");
}));

// 3. agent-browser: programma a riga di comando con la sua skill; sessione con nome proprio, chiusa alla fine.
{
  const row = { name: "agent-browser", ok: false };
  const ab = bin("agent-browser", "bin", "agent-browser.js");
  const abEnv = { ...env, AGENT_BROWSER_SESSION: `plutonio-r16-${process.pid}`, ...(exe ? { AGENT_BROWSER_EXECUTABLE_PATH: exe } : {}) };
  // Asincrono: con spawnSync il server della pagina, che sta in questo stesso processo, non risponderebbe.
  const run = (...a) => new Promise((ok) => {
    const p = spawn(process.execPath, [ab, ...a], { env: abEnv });
    let stdout = "", stderr = "";
    p.stdout.on("data", (d) => (stdout += d));
    p.stderr.on("data", (d) => (stderr += d));
    const t = setTimeout(() => p.kill(), 120000);
    p.on("close", (status) => { clearTimeout(t); ok({ status, stdout, stderr }); });
  });
  let t = Date.now();
  const v = await run("--version");
  row.start_ms = Date.now() - t;
  row.server = { name: "agent-browser", version: (v.stdout ?? "").trim() };
  const skill = await run("skills", "get", "core");
  row.tools = null;
  row.tools_chars = (skill.stdout ?? "").length; // la guida che l'agente legge al posto delle descrizioni degli strumenti
  t = Date.now();
  let o = await run("open", url);
  let s = await run("snapshot", "-i");
  if (o.status !== 0 || !(s.stdout ?? "").includes("Premi qui")) {
    // Un secondo tentativo: alla prima apertura il programma può riavviare il browser (avviso «relaunched browser»).
    o = await run("open", url);
    s = await run("snapshot", "-i");
    row.retried = true;
  }
  await run("close");
  row.page_ms = Date.now() - t;
  row.page_seen = o.status === 0 && (s.stdout ?? "").includes("Premi qui");
  if (!row.page_seen) row.error = ((o.stderr ?? "") + (s.stderr ?? "")).slice(0, 300);
  row.ok = row.page_seen;
  results.push(row);
}

server.close();
// Vince il primo che passa tutto; a parità vince Playwright (totale più alto nel documento 03).
const order = ["playwright-mcp", "chrome-devtools-mcp", "agent-browser"];
const winner = order.find((n) => results.find((r) => r.name === n)?.ok) ?? null;
writeFileSync(out, JSON.stringify({ checked_at: new Date().toISOString(), url_local: true, results, winner }, null, 2));
for (const r of results) console.log(`${r.ok ? "PASS" : "FAIL"}  ${r.name}  avvio ${r.start_ms} ms, strumenti ${r.tools ?? "-"}, ${r.tools_chars} caratteri, pagina ${r.page_seen ? "letta" : "non letta"}${r.error ? " — " + r.error : ""}`);
console.log(`Scelto: ${winner ?? "nessuno"}`);
process.exit(winner ? 0 : 1);
