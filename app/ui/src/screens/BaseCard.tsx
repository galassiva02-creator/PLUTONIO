// Base aggiornabile e inventario (1.7.0, D-67, FR-077, FR-078): la base nuova si prende da una cartella (il repository
// di Plutonio scaricato), si controlla, si vede che cosa cambia, si firma con la chiave di questo computer. L'inventario
// dice in breve che cosa c'è in Claude Code e lo confronta con gli altri computer collegati.
import { useCallback, useEffect, useState } from "react";
import { call } from "../api";
import type { Shell } from "../App";
import { when } from "../it";
import { Loading, errorText } from "./ui";

type Diff = { added: { id: string; name: string }[]; removed: { id: string; name: string }[]; changed: { id: string; name: string; fields: string[] }[]; modules_changed: string[]; total: number };
type Status = { active: "embedded" | "updated"; entries: number; signed_by: string | null; created_at: string | null; previous: boolean; from_ecosystem: { device: string; created_at: string; changes: number } | null };
type Preview = { problems: string[]; diff: Diff; hash: string; same?: boolean; device?: string };
type Compare = { same: boolean; permissions_same: boolean; plugins: { only_here: string[]; only_there: string[] }; hooks: { only_here: string[]; only_there: string[] }; connectors: { only_here: string[]; only_there: string[] } };
type Inventory = {
  inventory: { short: string; generated_at: string; counts: { plugins: number; plugins_on: number; hooks: number; connectors: number } };
  shared: boolean;
  others: { device_name: string; generated_at: string; short: string; compare: Compare }[];
};

function DiffList({ d }: { d: Diff }) {
  const line = (label: string, xs: string[]) => (xs.length ? <li>{label}: {xs.slice(0, 12).join(", ")}{xs.length > 12 ? ` e altre ${xs.length - 12}` : ""}</li> : null);
  return (
    <ul className="plain small" data-testid="base-diff">
      {line("Nuove", d.added.map((x) => x.name))}
      {line("Tolte", d.removed.map((x) => x.name))}
      {line("Cambiate", d.changed.map((x) => `${x.name} (${x.fields.join(", ")})`))}
      {line("Moduli cambiati", d.modules_changed)}
      {d.total === 0 && <li>Nessuna differenza.</li>}
    </ul>
  );
}

export function BaseCard({ shell }: { shell: Shell }) {
  const [st, setSt] = useState<Status | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [folder, setFolder] = useState("");
  const [pv, setPv] = useState<Preview | null>(null);
  const [eco, setEco] = useState<Preview | null>(null);
  const [inv, setInv] = useState<Inventory | null>(null);
  const [undo, setUndo] = useState(false);
  const [busy, setBusy] = useState(false);

  const load = useCallback(() => {
    call<Status>("setup_base_status").then((r) => { setSt(r); setErr(null); }).catch((e) => { setErr(errorText(e)); shell.fail(e); });
  }, [shell]);
  useEffect(load, [load]);

  const run = async (f: () => Promise<void>) => {
    setBusy(true);
    try {
      await f();
    } catch (e) {
      shell.fail(e);
    } finally {
      setBusy(false);
      load();
    }
  };
  const choose = async () => {
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const picked = await open({ directory: true, multiple: false, title: "Scegli la cartella del repository di Plutonio" });
      if (typeof picked === "string") setFolder(picked);
    } catch (e) {
      shell.fail(e);
    }
  };

  if (!st) return <Loading what="la base" error={err} retry={() => { setErr(null); load(); }} testId="base-loading" />;
  return (
    <article className="tile" data-testid="base-card">
      <header className="card-head">
        <h3>Base e inventario</h3>
        <span className="badge" data-testid="base-active">{st.active === "updated" ? "Base aggiornata" : "Base di questa versione"}</span>
      </header>
      <p className="card-summary">
        La base è l'elenco dei componenti previsti ({st.entries} voci).
        {st.active === "updated" && st.created_at ? ` Aggiornata il ${when(st.created_at)}, firmata da questo computer o da uno collegato.` : " È quella arrivata con questa versione di Plutonio."}
      </p>

      {st.from_ecosystem && !eco && (
        <div className="callout" data-testid="base-from-ecosystem">
          <div><strong>Base nuova da un altro computer</strong><p className="small">{st.from_ecosystem.changes} cambi, del {when(st.from_ecosystem.created_at)}.</p></div>
          <button type="button" disabled={busy} onClick={() => run(async () => setEco(await call<Preview>("setup_base_preview_ecosystem")))}>Guarda che cosa cambia</button>
        </div>
      )}
      {eco && (
        <div className="verdict" data-testid="base-eco-preview">
          {eco.problems.length > 0 ? <p>Non si può usare: {eco.problems.join("; ")}</p> : <DiffList d={eco.diff} />}
          {eco.problems.length === 0 && (
            <button type="button" disabled={busy} onClick={() => run(async () => {
              await call("setup_base_apply_ecosystem", { confirmed_hash: eco.hash });
              setEco(null);
              shell.say("Base aggiornata. Premi «Ripara» nella Panoramica per allineare Claude Code.");
            })}>Usa questa base</button>
          )}
          <button type="button" className="quiet" onClick={() => setEco(null)}>Chiudi</button>
        </div>
      )}

      <details>
        <summary>Aggiorna la base da una cartella</summary>
        <p className="small">Scegli la cartella del repository di Plutonio scaricato da GitHub. Plutonio controlla ogni voce, ti mostra che cosa cambia e la usa solo dopo il tuo sì.</p>
        <div className="actions">
          <label className="field"><span>Cartella</span><input value={folder} onChange={(e) => setFolder(e.target.value)} data-testid="base-folder" /></label>
          <button type="button" className="quiet" onClick={choose}>Scegli…</button>
          <button type="button" disabled={busy || !folder.trim()} onClick={() => run(async () => setPv(await call<Preview>("setup_base_preview", { folder: folder.trim() })))} data-testid="base-preview">Controlla</button>
        </div>
        {pv && (
          <div className="verdict" data-testid="base-preview-result">
            {pv.problems.length > 0 ? (
              <><p>La base di quella cartella non va bene:</p><ul className="plain small">{pv.problems.map((p) => <li key={p}>{p}</li>)}</ul></>
            ) : pv.same ? <p>È uguale a quella in uso.</p> : (
              <>
                <DiffList d={pv.diff} />
                <button type="button" disabled={busy} data-testid="base-apply" onClick={() => run(async () => {
                  const r = await call<{ shared: boolean }>("setup_base_apply", { folder: folder.trim(), confirmed_hash: pv.hash });
                  setPv(null);
                  shell.say(r.shared ? "Base aggiornata e mandata agli altri computer. Premi «Ripara» nella Panoramica." : "Base aggiornata. Premi «Ripara» nella Panoramica per allineare Claude Code.");
                })}>Sì, usa questa base</button>
              </>
            )}
            <button type="button" className="quiet" onClick={() => setPv(null)}>Chiudi</button>
          </div>
        )}
        {st.active === "updated" && !undo && <button type="button" className="link" onClick={() => setUndo(true)}>Rimetti la base di prima…</button>}
        {undo && (
          <div className="verdict" role="alertdialog" aria-label="Conferma">
            <p>Tornare alla base di prima? Le voci nuove restano installate, ma non sono più previste.</p>
            <button type="button" disabled={busy} onClick={() => run(async () => {
              await call("setup_base_restore", { confirmed: true });
              setUndo(false);
              shell.say("Base di prima rimessa.");
            })}>Conferma</button>
            <button type="button" className="quiet" onClick={() => setUndo(false)}>Annulla</button>
          </div>
        )}
      </details>

      <details>
        <summary>Inventario di Claude Code</summary>
        <button type="button" disabled={busy} data-testid="inventory-open" onClick={() => run(async () => setInv(await call<Inventory>("setup_inventory")))}>Fai l'inventario</button>
        {inv && (
          <div data-testid="inventory-result">
            <p className="small">
              {inv.inventory.counts.plugins} plugin ({inv.inventory.counts.plugins_on} accesi), {inv.inventory.counts.hooks} hook all'avvio, {inv.inventory.counts.connectors} connettori.
              Impronta <code>{inv.inventory.short}</code>.{inv.shared ? " Mandato agli altri computer." : ""}
            </p>
            {inv.others.map((o) => (
              <div key={o.device_name} className="small" data-testid="inventory-other">
                <strong>{o.device_name}</strong> <span className="muted">({when(o.generated_at)})</span>:{" "}
                {o.compare.same ? "uguale a questo computer." : (
                  <ul className="plain">
                    {o.compare.plugins.only_here.length > 0 && <li>Solo qui: {o.compare.plugins.only_here.join(", ")}</li>}
                    {o.compare.plugins.only_there.length > 0 && <li>Solo là: {o.compare.plugins.only_there.join(", ")}</li>}
                    {(o.compare.hooks.only_here.length > 0 || o.compare.hooks.only_there.length > 0) && <li>Hook diversi.</li>}
                    {(o.compare.connectors.only_here.length > 0 || o.compare.connectors.only_there.length > 0) && <li>Connettori diversi: {[...o.compare.connectors.only_here, ...o.compare.connectors.only_there].join(", ")}</li>}
                    {!o.compare.permissions_same && <li>Regole di permesso diverse.</li>}
                  </ul>
                )}
              </div>
            ))}
          </div>
        )}
      </details>
    </article>
  );
}
