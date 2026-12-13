// Contatore dello spazio in Claude Code (blueprint 1.3.0 §3–§5, FR-048, FR-049, D-59).
// Conta in sola lettura; spegne solo ciò che la persona sceglie nell'elenco, e tutto si riaccende con un clic.
import { useState } from "react";
import { call } from "../api";
import type { Shell } from "../App";
import { Icon, useHealth } from "./ui";
import type { SpaceColor, SpaceProposal, SpaceReport } from "./ui";

const COLOR_TEXT: Record<SpaceColor, string> = { green: "Sotto controllo", yellow: "Al limite", red: "Troppo pieno" };
const COLOR_STATUS: Record<SpaceColor, string> = { green: "working", yellow: "warning", red: "broken" };
const ORIGIN: Record<string, string> = { plutonio: "da Plutonio", claude_ai: "da claude.ai", builtin: "di Claude Code", personal: "tue", other: "altro" };
const CATEGORY: Record<SpaceProposal["category"], string> = { heavy: "Pesante", duplicate: "Doppione", level: "Fuori dallo Standard" };

const n = (v: number) => String(Math.round(v)).replace(/\B(?=(\d{3})+(?!\d))/g, ".");

function rowsOf(s: SpaceReport): [string, string, SpaceColor | undefined][] {
  const r = s.rows;
  return [
    ["Descrizioni delle skill accese", `${n(r.descriptions.value)} caratteri (verde fino a ${n(r.descriptions.green ?? 6400)})`, r.descriptions.color],
    ["Skill accese", n(r.skills.value), r.skills.color],
    ["Descrizioni degli agenti", `${n(r.agents.value)} caratteri, ${n(r.agents.count ?? 0)} agenti`, r.agents.color],
    ["Hook all'avvio", n(r.session_start.value), r.session_start.color],
    ["Hook a ogni richiesta", n(r.user_prompt.value), r.user_prompt.color],
    ["Testo sempre caricato", `${n(r.always_loaded.value)} caratteri`, r.always_loaded.color],
  ];
}

/** Una riga per plugin spento per tutti; `onIn` = progetti in cui è acceso. */
export function groupOff(rows: SpaceReport["breakdown"]): (SpaceReport["breakdown"][number] & { onIn: number })[] {
  const out = new Map<string, SpaceReport["breakdown"][number] & { onIn: number }>();
  const shown = rows.filter((b) => b.origin !== "claude_ai" && b.origin !== "builtin");
  const userOn = new Set(shown.filter((b) => b.enabled && (b.scope ?? "user") === "user").map((b) => b.id));
  for (const b of shown) {
    if (userOn.has(b.id)) continue;
    const cur = out.get(b.id) ?? { ...b, enabled: false, onIn: 0 };
    if (b.enabled && b.scope && b.scope !== "user") cur.onIn += 1;
    cur.skills = Math.max(cur.skills, b.skills);
    out.set(b.id, cur);
  }
  // Come prima della 1.8.0, compare solo ciò che Claude Code elenca come spento almeno una volta.
  return [...out.values()].filter((b) => shown.some((r) => r.id === b.id && !r.enabled));
}

export function SpaceCard({ h, shell }: { h: ReturnType<typeof useHealth>; shell: Shell }) {
  const s = h.report?.space;
  const [picked, setPicked] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  if (!s) return null;
  const mine = s.proposals.filter((p) => p.who === "plutonio");
  const yours = s.proposals.filter((p) => p.who === "you");
  // 1.8.0: Claude Code elenca lo stesso plugin una volta per tutti e una volta per ogni progetto in cui è stato
  // acceso o spento: qui si mostra una riga sola per plugin, con i progetti in cui è acceso.
  const off = groupOff(s.breakdown);
  const top = s.breakdown.filter((b) => b.enabled && b.chars > 0).slice(0, 8);

  const toggle = (id: string) => setPicked((p) => (p.includes(id) ? p.filter((x) => x !== id) : [...p, id]));
  const disable = async () => {
    setBusy(true);
    try {
      const r = await call<{ results: { plugin: string; ok: boolean; message?: string }[] }>("setup_space_disable", { plugins: picked, confirmed: true });
      const bad = r.results.filter((x) => !x.ok);
      shell.say(bad.length ? `Spenti ${r.results.length - bad.length}; non spenti: ${bad.map((b) => `${b.plugin} (${b.message})`).join("; ")}` : `Spenti ${r.results.length}. Ricontrollo lo spazio.`);
      setPicked([]);
      h.start(false);
    } catch (e) {
      shell.fail(e);
    } finally {
      setBusy(false);
    }
  };
  const enable = async (plugin: string) => {
    setBusy(true);
    try {
      await call("setup_space_enable", { plugin });
      shell.say(`Riacceso ${plugin}. Ricontrollo lo spazio.`);
      h.start(false);
    } catch (e) {
      shell.fail(e);
    } finally {
      setBusy(false);
    }
  };

  return (
    <article className={`tile space-card health-${COLOR_STATUS[s.status]}`} data-testid="space-card">
      <header className="card-head">
        <h3>Spazio in Claude Code</h3>
        <span className={`badge badge-${COLOR_STATUS[s.status]}`} data-testid="space-status">{COLOR_TEXT[s.status]}</span>
      </header>
      <p className="card-summary">
        Claude legge l'elenco delle skill a ogni richiesta, ma lo spazio è poco (riferimento: modello da {n(s.reference_tokens)} token). Se l'elenco è troppo pieno,
        alcune descrizioni non arrivano e Claude non sa che quelle skill esistono.
      </p>
      <table className="space-rows" data-testid="space-rows">
        <tbody>
          {rowsOf(s).map(([label, value, color]) => (
            <tr key={label}>
              <td><span className={`dot dot-${color ?? "green"}`} />{label}</td>
              <td>{value}</td>
            </tr>
          ))}
        </tbody>
      </table>

      {top.length > 0 && (
        <details>
          <summary>Da dove viene il peso</summary>
          <ul className="plain" data-testid="space-breakdown">
            {top.map((b) => (
              <li key={b.id}><strong>{b.id}</strong> <span className="muted small">{ORIGIN[b.origin] ?? b.origin}: {b.skills} skill, {b.share}%</span></li>
            ))}
          </ul>
          {s.duplicates.length > 0 && <p className="muted small">{s.duplicates.length} skill sono presenti in più di un plugin.</p>}
        </details>
      )}

      {s.modules && s.modules.length > 0 && (
        <details>
          <summary>Moduli Avanzati: quanto aggiungerebbero</summary>
          <ul className="plain" data-testid="space-modules">
            {s.modules.map((m) => (
              <li key={m.module}>{m.module}: {m.entries} voci, circa {n(m.chars)} caratteri{m.unmeasured ? ` (${m.unmeasured} non misurate)` : ""}</li>
            ))}
          </ul>
        </details>
      )}

      {mine.length > 0 && (
        <div data-testid="space-proposals">
          <strong>Che cosa conviene spegnere</strong>
          <p className="muted small">Spegnere non toglie niente: il plugin resta installato e si riaccende con un clic.</p>
          <ul className="plain">
            {mine.map((p) => (
              <li key={p.plugin}>
                <label>
                  <input type="checkbox" checked={picked.includes(p.plugin)} onChange={() => toggle(p.plugin)} data-testid="space-pick" />{" "}
                  <strong>{p.plugin}</strong> <span className="badge">{CATEGORY[p.category]}</span>
                </label>
                <span className="row-sub">{p.reason}{p.lose.length ? ` Spariscono dall'elenco: ${p.lose.slice(0, 6).join(", ")}${p.lose.length > 6 ? "…" : ""}.` : ""}</span>
              </li>
            ))}
          </ul>
          <button type="button" onClick={disable} disabled={busy || picked.length === 0 || !!h.run} data-testid="space-disable">
            <Icon name="x" size={16} /> Spegni i selezionati{picked.length ? ` (${picked.length})` : ""}
          </button>
        </div>
      )}

      {yours.length > 0 && (
        <div data-testid="space-yours">
          <strong>Da spegnere tu (arrivano da claude.ai)</strong>
          <ul className="plain">
            {yours.map((p) => (
              <li key={p.plugin}><strong>{p.plugin}</strong> <span className="row-sub">{p.reason} Si spegne in Claude Code con /plugin oppure su claude.ai.</span></li>
            ))}
          </ul>
        </div>
      )}

      {off.length > 0 && (
        <div data-testid="space-off">
          <strong>Spenti</strong>
          <ul className="plain">
            {off.map((b) => (
              <li key={b.id} data-testid="space-off-item">
                {b.id} <span className="muted small">{b.skills} skill · spento per tutti{b.onIn > 0 ? `, acceso in ${b.onIn === 1 ? "1 progetto" : `${b.onIn} progetti`}` : ""}</span>{" "}
                <button type="button" className="link" onClick={() => enable(b.id)} disabled={busy} data-testid="space-enable">Riaccendi</button>
              </li>
            ))}
          </ul>
        </div>
      )}
    </article>
  );
}
