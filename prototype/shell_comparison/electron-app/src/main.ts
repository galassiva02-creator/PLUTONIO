// Interfaccia minima (copia identica in electron-app/src/main.ts).
import { api } from "./api";
import type { ToolName } from "./types";

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const q = $<HTMLInputElement>("q");
const status = $<HTMLParagraphElement>("status");
const hits = $<HTMLUListElement>("hits");
const out = $<HTMLPreElement>("out");
$<HTMLHeadingElement>("shell").textContent = `PLUTONIO – prova ${api.shell}`;

async function doSearch(): Promise<void> {
  const t = performance.now();
  try {
    const r = await api.search(q.value);
    const ms = performance.now() - t;
    status.textContent = `${r.total} risultati · backend ${r.backendMs.toFixed(2)} ms · andata e ritorno ${ms.toFixed(2)} ms`;
    hits.replaceChildren(
      ...r.hits.map((h) => {
        const li = document.createElement("li");
        li.textContent = `${h.title} — `;
        const s = document.createElement("small");
        s.textContent = h.snippet;
        li.append(s);
        return li;
      }),
    );
  } catch (e) {
    status.textContent = `Errore: ${String(e)}`;
  }
}

let timer: number | undefined;
q.addEventListener("input", () => {
  clearTimeout(timer);
  timer = window.setTimeout(doSearch, 120);
});

$<HTMLButtonElement>("tools").addEventListener("click", async () => {
  out.textContent = "";
  for (const n of ["git", "claude"] as ToolName[]) {
    const t = performance.now();
    try {
      const r = await api.runTool(n);
      out.textContent += `${n}: ${r.ok ? "ok" : "ERRORE"} (exit ${r.exitCode}, ${(performance.now() - t).toFixed(0)} ms)\n${r.stdout}${r.stderr}\n`;
    } catch (e) {
      out.textContent += `${n}: rifiutato — ${String(e)}\n`;
    }
  }
});

async function bench(): Promise<void> {
  await api.markReady();
  const queries = ["plugin", "sicurezza agente", "memoria orchestratore", "skill", "zzzznessuno"];
  const fts: unknown[] = [];
  for (const query of queries) {
    for (let i = 0; i < 5; i++) {
      const t = performance.now();
      const r = await api.search(query);
      fts.push({ q: query, roundtripMs: performance.now() - t, backendMs: r.backendMs, total: r.total });
    }
  }
  const tools: unknown[] = [];
  for (const n of ["git", "claude"] as ToolName[]) {
    const t = performance.now();
    const r = await api.runTool(n);
    tools.push({ ...r, roundtripMs: performance.now() - t });
  }
  let denied = "";
  try {
    await api.runTool("cmd" as ToolName);
    denied = "ACCETTATO (errore!)";
  } catch (e) {
    denied = `rifiutato: ${String(e)}`;
  }
  await api.benchDone({ fts, tools, notAllowedProgram: denied });
}

// "Finestra pronta" = DOM caricato e primo frame disegnato.
requestAnimationFrame(() =>
  requestAnimationFrame(async () => {
    if (await api.benchMode()) await bench();
  }),
);
