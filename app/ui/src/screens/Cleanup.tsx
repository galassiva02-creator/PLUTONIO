// «Pulizia» (blueprint 1.1.0 §8, FR-042, U-18): toglie da Plutonio ciò che non serve più, con anteprima,
// copia di sicurezza, rapporto e «Rimetti com'era». I dati di Plutonio con un sì per l'elenco; le cartelle
// lette da Claude Code con un sì per ogni voce. Niente si cancella: le cartelle vanno in quarantena.
import { useCallback, useEffect, useState } from "react";
import { call } from "../api";
import { when } from "../it";
import type { Shell } from "../App";
import { Loading, errorText } from "./ui";

export type CleanupItem = { group: string; id: string; what: string; action: string; consequence?: string; per_item: boolean; path?: string };
export type CleanupPreview = { items: CleanupItem[]; total: number; summary: Record<string, number>; notes: string[]; reports: { id: string; created_at: string; items: number }[] };

const GROUP: Record<string, string> = {
  A: "Voci non più nella base",
  B: "Consensi automatici da ritirare",
  C: "Installazioni tolte fuori da Plutonio",
  D: "Fonti non più previste",
  E: "Cartelle nell'elenco locale di Plutonio",
  F: "Copie vecchie nella cartella di Claude Code",
};

export function CleanupPanel({ shell }: { shell: Shell }) {
  const [pv, setPv] = useState<CleanupPreview | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [files, setFiles] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const { fail, say } = shell;

  // Le voci scelte si azzerano solo dopo una Pulizia o un ritorno indietro, non a ogni nuova lettura.
  const load = useCallback((reset = false) => {
    call<CleanupPreview>("setup_cleanup_preview").then((r) => { setPv(r); setErr(null); if (reset) setFiles(new Set()); }).catch((e) => { setErr(errorText(e)); fail(e); });
  }, [fail]);
  useEffect(() => { load(); }, [load]);

  if (!pv) return <Loading what="la Pulizia" error={err} retry={() => { setErr(null); load(); }} testId="cleanup-loading" />;
  const data = pv.items.filter((i) => !i.per_item);
  const perItem = pv.items.filter((i) => i.per_item);

  async function apply(withData: boolean, chosen: string[]) {
    setBusy(true);
    try {
      const r = await call<{ applied: boolean; reason?: string; report?: { done: unknown[] } }>("setup_cleanup_apply", { confirmed: true, data: withData, files: chosen });
      say(r.applied ? `Pulizia fatta: ${r.report?.done.length ?? 0} voci. Prima ho fatto una copia di sicurezza; puoi rimettere tutto com'era.` : r.reason ?? "Niente da pulire.");
      load(true);
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  }

  async function restore(id: string) {
    setBusy(true);
    try {
      await call("setup_cleanup_restore", { report_id: id, confirmed: true });
      say("Ho rimesso tutto com'era prima della Pulizia.");
      load(true);
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  }

  const toggle = (id: string) => setFiles((s) => { const n = new Set(s); if (n.has(id)) n.delete(id); else n.add(id); return n; });

  return (
    <div className="tile" data-testid="cleanup-panel">
      <h2>Pulizia</h2>
      <p className="muted small">Toglie da Plutonio ciò che non serve più, così un nuovo «Prepara tutto» non lo rimette. Prima fa una copia di sicurezza; le cartelle non si cancellano, si spostano in una cartella di quarantena, e c'è sempre «Rimetti com'era».</p>
      {pv.total === 0 && <p className="small" data-testid="cleanup-empty">Niente da pulire.</p>}
      {data.length > 0 && (
        <>
          <h3>Dati di Plutonio</h3>
          <ul className="files" data-testid="cleanup-data">
            {data.map((i) => <li key={i.id} data-testid={`cleanup-${i.id}`}><strong>{GROUP[i.group]}</strong> {i.what}<span className="row-sub">{i.action}</span></li>)}
          </ul>
          <button type="button" disabled={busy} onClick={() => apply(true, [])} data-testid="cleanup-apply-data">Pulisci queste {data.length} voci</button>
        </>
      )}
      {perItem.length > 0 && (
        <>
          <h3>Cartelle lette da Claude Code</h3>
          <p className="muted small">Per queste serve un sì per ogni voce: scegli quali spostare.</p>
          <ul className="files" data-testid="cleanup-files">
            {perItem.map((i) => (
              <li key={i.id} data-testid={`cleanup-${i.id}`}>
                <label>
                  <input type="checkbox" checked={files.has(i.id)} onChange={() => toggle(i.id)} disabled={busy} /> <strong>{GROUP[i.group]}</strong> {i.what}
                </label>
                <span className="row-sub">{i.action} {i.consequence}</span>
                {i.path && <span className="row-sub path">{i.path}</span>}
              </li>
            ))}
          </ul>
          <button type="button" disabled={busy || files.size === 0} onClick={() => apply(false, [...files])} data-testid="cleanup-apply-files">Sposta le {files.size} voci scelte</button>
        </>
      )}
      {pv.notes.length > 0 && <ul className="muted small">{pv.notes.map((n) => <li key={n}>{n}</li>)}</ul>}
      {pv.reports.length > 0 && (
        <>
          <h3>Pulizie fatte</h3>
          <ul className="files" data-testid="cleanup-reports">
            {pv.reports.map((r) => (
              <li key={r.id}>
                {when(r.created_at)}: {r.items} voci
                <button type="button" className="link" disabled={busy} onClick={() => restore(r.id)} data-testid={`cleanup-restore-${r.id}`}>Rimetti com'era</button>
              </li>
            ))}
          </ul>
        </>
      )}
    </div>
  );
}
