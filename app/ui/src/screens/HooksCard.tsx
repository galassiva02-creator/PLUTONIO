// Scheda «Hook» della Panoramica (blueprint 1.5.0 §5, FR-057, D-61): interruttore per ogni hook di Plutonio,
// ultimo esito, inventario degli hook degli altri plugin con «Accetta» o «Spegni», regole di permesso.
import { useState } from "react";
import { call } from "../api";
import type { Shell } from "../App";
import { useHealth } from "./ui";
import type { HookPluginStatus, HooksPanel } from "./ui";

const STATUS: Record<HookPluginStatus, [string, string]> = {
  plutonio: ["Di Plutonio", "working"],
  accettato: ["Accettato", "working"],
  cambiato: ["Cambiato: da rivedere", "warning"],
  da_decidere: ["Da decidere", "warning"],
  spento: ["Spento", "unchecked"],
};
const OUTCOME: Record<string, string> = { ok: "ok", conferma: "ha chiesto conferma", negato: "ha bloccato", uso: "annotato", silenzio: "nessun testo", spento: "spento", errore: "errore" };

export function HooksCard({ h, shell }: { h: ReturnType<typeof useHealth>; shell: Shell }) {
  const [fresh, setFresh] = useState<HooksPanel | null>(null);
  const [busy, setBusy] = useState(false);
  const p = fresh ?? h.report?.hooks ?? null;
  if (!p) return null;
  const inv = p.inventory;

  const run = async (what: () => Promise<unknown>, done: string) => {
    setBusy(true);
    try {
      await what();
      setFresh(await call<HooksPanel>("setup_hooks_status", {}));
      shell.say(done);
    } catch (e) {
      shell.fail(e);
    } finally {
      setBusy(false);
    }
  };
  const toggle = (hook: string, enabled: boolean) => {
    // Subito sullo schermo, poi lo stato vero dal core.
    setFresh({ ...p, own: p.own.map((o) => (o.id === hook ? { ...o, enabled } : o)) });
    const advanced = p.own.find((o) => o.id === hook)?.package === "avanzato";
    const msg = advanced
      ? enabled ? `Hook ${hook} acceso: vale dalla prossima sessione di Claude Code, dopo «Ripara».` : `Hook ${hook} spento.`
      : enabled ? `Hook ${hook} acceso.` : `Hook ${hook} spento: vale subito, anche nelle sessioni aperte.`;
    return run(() => call("setup_hooks_toggle", { hook, enabled }), msg);
  };
  const accept = (plugin: string, fingerprint: string) => run(() => call("setup_hooks_accept", { plugin, fingerprint }), `Hook di ${plugin} accettati.`);
  const off = (plugin: string) => run(() => call("setup_space_disable", { plugins: [plugin], confirmed: true }), `${plugin} spento: resta installato e si riaccende con un clic.`);
  const rules = () => run(() => call("setup_permissions_apply", {}), "Regole di permesso aggiunte, con una copia del file.");

  const others = inv.plugins.filter((x) => x.status !== "plutonio");
  const ownRow = (o: HooksPanel["own"][number]) => (
    <li key={o.id}>
      <label>
        <input type="checkbox" checked={o.enabled} disabled={busy} onChange={(e) => toggle(o.id, e.target.checked)} data-testid={`hook-toggle-${o.id}`} />{" "}
        <strong>{o.id} {o.name}</strong> <span className="muted small">{o.description}</span>
      </label>
      {o.last && <span className="muted small"> Ultima volta: {OUTCOME[o.last.outcome] ?? o.last.outcome}, {o.last.ms} ms.</span>}
    </li>
  );
  return (
    <article className={`tile hooks-card health-${inv.to_decide > 0 ? "warning" : "working"}`} data-testid="hooks-card">
      <header className="card-head">
        <h3>Hook</h3>
        <span className={`badge badge-${inv.to_decide > 0 ? "warning" : "working"}`} data-testid="hooks-status">
          {inv.to_decide > 0 ? `${inv.to_decide} da decidere` : "In ordine"}
        </span>
      </header>
      <p className="card-summary" data-testid="hooks-count">
        All'avvio: {inv.at_start} hook, di cui {inv.plutonio} di Plutonio. Un hook è un piccolo programma che Claude Code avvia da solo in certi momenti.
      </p>

      <strong>Hook di Plutonio{p.generated ? ` (versione ${p.generated})` : ""}</strong>
      <ul className="plain" data-testid="hooks-own">
        {p.own.filter((o) => o.package !== "avanzato").map(ownRow)}
      </ul>
      {p.own.some((o) => o.package === "avanzato") && (
        <details data-testid="hooks-advanced">
          <summary>Hook avanzati (spenti fino alla prova di una settimana)</summary>
          <p className="muted small">Sono pronti ma spenti: li accendiamo uno per uno solo se la prova d'uso dice che servono, e solo col tuo sì.</p>
          <ul className="plain">{p.own.filter((o) => o.package === "avanzato").map(ownRow)}</ul>
        </details>
      )}

      {others.length > 0 && (
        <div data-testid="hooks-third">
          <strong>Hook degli altri plugin</strong>
          <p className="muted small">Accetta solo quelli che conosci. Se un plugin cambia i suoi hook, torna qui da rivedere.</p>
          <ul className="plain">
            {others.map((x) => (
              <li key={x.id} data-testid="hooks-third-row">
                <strong>{x.id}</strong> <span className={`badge badge-${STATUS[x.status][1]}`}>{STATUS[x.status][0]}</span>{" "}
                <span className="muted small">{x.count} hook</span>
                <details>
                  <summary>Che cosa eseguono</summary>
                  <ul className="plain small">
                    {x.hooks.map((e, i) => (
                      <li key={i}>{e.event}{e.matcher ? ` (${e.matcher})` : ""}: <code>{e.run}</code></li>
                    ))}
                  </ul>
                </details>
                {(x.status === "da_decidere" || x.status === "cambiato") && (
                  <span className="actions">
                    <button className="btn" disabled={busy} onClick={() => accept(x.id, x.fingerprint)} data-testid="hooks-accept">Accetta</button>{" "}
                    {x.origin !== "personal" && x.origin !== "claude_ai" && (
                      <button className="btn" disabled={busy} onClick={() => off(x.id)} data-testid="hooks-off">Spegni</button>
                    )}
                  </span>
                )}
              </li>
            ))}
          </ul>
        </div>
      )}

      <div data-testid="hooks-permissions">
        <strong>Regole di permesso</strong>{" "}
        {!p.permissions.checked ? (
          <span className="muted small">Cartella di Claude Code non trovata.</span>
        ) : p.permissions.ok ? (
          <span className="muted small">Presenti: niente lettura o modifica di ~/.ssh e ~/.aws, conferma prima di git push.</span>
        ) : (
          <>
            <span className="muted small">{p.permissions.error ?? `Mancano ${p.permissions.missing?.length ?? 0} regole.`}</span>{" "}
            {!p.permissions.error && <button className="btn" disabled={busy} onClick={rules} data-testid="hooks-rules">Aggiungi le regole</button>}
          </>
        )}
      </div>
    </article>
  );
}
