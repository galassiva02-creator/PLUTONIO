// Pulizia in blocco (1.7.0, D-67, FR-076): scegli dall'elenco, un solo sì per tutto l'elenco scelto, e ogni voce si
// rimette com'era. Plutonio, lo Standard, i moduli e ciò che arriva da claude.ai restano fuori, con il motivo.
import { useCallback, useState } from "react";
import { call } from "../api";
import type { Shell } from "../App";
import { when } from "../it";
import { SearchBox, useSearch } from "./ui";

type Item = { key: string; kind: string; name: string; origin: string; level?: string | null; enabled?: boolean };
type Kept = { name: string; why: string };
type Removed = { key: string; name: string; kind: string; removed_at?: string | null };
type List = { items: Item[]; kept: Kept[]; removed: Removed[] };
type Result = { key: string; ok: boolean; message?: string };

const KIND: Record<string, string> = { plugin: "plugin", skill: "skill" };
const LEVEL: Record<string, string> = { AVANZATO: "Avanzato", SPECIALISTICO: "Specialistico", ESCLUSO: "Escluso" };

export function BulkCard({ shell }: { shell: Shell }) {
  const [list, setList] = useState<List | null>(null);
  const [picked, setPicked] = useState<string[]>([]);
  const [asking, setAsking] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    setBusy(true);
    try {
      setList(await call<List>("setup_bulk_list"));
    } catch (e) {
      shell.fail(e);
    } finally {
      setBusy(false);
    }
  }, [shell]);

  const toggle = (k: string) => setPicked((p) => (p.includes(k) ? p.filter((x) => x !== k) : [...p, k]));
  const all = () => setPicked(list ? list.items.map((i) => i.key) : []);

  const ask = async () => {
    try {
      const r = await call<{ hash: string }>("setup_bulk_hash", { keys: picked });
      setAsking(r.hash);
    } catch (e) {
      shell.fail(e);
    }
  };
  const remove = async () => {
    if (!asking) return;
    setBusy(true);
    try {
      const r = await call<{ results: Result[] }>("setup_bulk_remove", { keys: picked, confirmed_hash: asking });
      const bad = r.results.filter((x) => !x.ok);
      shell.say(bad.length ? `Tolti ${r.results.length - bad.length}; non tolti ${bad.length}: ${bad.map((b) => b.message).join("; ")}` : `Tolti ${r.results.length}. Si possono rimettere da «Tolti».`);
      setPicked([]);
      setAsking(null);
      setList(await call<List>("setup_bulk_list"));
    } catch (e) {
      shell.fail(e);
    } finally {
      setBusy(false);
    }
  };
  const restore = async (k: string) => {
    setBusy(true);
    try {
      await call("setup_bulk_restore", { key: k });
      shell.say("Rimesso com'era.");
      setList(await call<List>("setup_bulk_list"));
    } catch (e) {
      shell.fail(e);
    } finally {
      setBusy(false);
    }
  };

  const names = list ? list.items.filter((i) => picked.includes(i.key)).map((i) => i.name) : [];
  const search = useSearch(list?.items ?? [], (i) => `${i.name} ${i.kind} ${i.origin}`);
  return (
    <article className="tile" data-testid="bulk-card">
      <header className="card-head"><h3>Pulizia in blocco</h3></header>
      <p className="card-summary">
        Togli in una volta plugin e skill che non usi. Prima vedi l'elenco e scegli; poi confermi una sola volta. Plutonio tiene una copia di ogni voce e la
        rimette com'era quando vuoi. Plutonio, lo Standard e i moduli non compaiono: restano sempre.
      </p>
      {!list && <button type="button" onClick={load} disabled={busy} data-testid="bulk-open">{busy ? "Controllo Claude Code…" : "Mostra che cosa si può togliere"}</button>}
      {list && (
        <>
          {list.items.length === 0 ? <p className="muted" data-testid="bulk-empty">Niente da togliere.</p> : (
            <>
              {search.enabled && <SearchBox value={search.q} onChange={search.setQ} total={list.items.length} shown={search.shown.length} placeholder="Cerca un plugin o una skill" testId="bulk-search" />}
              <p className="small"><button type="button" className="link" onClick={all}>Scegli tutti</button> · <button type="button" className="link" onClick={() => setPicked([])}>Nessuno</button></p>
              <ul className="plain" data-testid="bulk-items">
                {search.shown.map((i) => (
                  <li key={i.key}>
                    <label>
                      <input type="checkbox" checked={picked.includes(i.key)} onChange={() => toggle(i.key)} data-testid="bulk-pick" />{" "}
                      <strong>{i.name}</strong> <span className="muted small">{KIND[i.kind] ?? i.kind}{i.origin === "plutonio" ? ", installato da Plutonio" : ""}{i.level && LEVEL[i.level] ? `, ${LEVEL[i.level]}` : ""}{i.enabled === false ? ", spento" : ""}</span>
                    </label>
                  </li>
                ))}
              </ul>
              <button type="button" onClick={ask} disabled={busy || picked.length === 0} data-testid="bulk-remove">Togli quelli scelti{picked.length ? ` (${picked.length})` : ""}…</button>
            </>
          )}
          {asking && (
            <div className="verdict" role="alertdialog" aria-label="Conferma" data-testid="bulk-confirm">
              <p>Togliere da Claude Code queste {names.length} voci? {names.join(", ")}. Spariscono da Claude Code dalla prossima sessione; Plutonio ne tiene una copia e le rimette com'era quando vuoi.</p>
              <button type="button" onClick={remove} disabled={busy} data-testid="bulk-confirm-yes">Conferma: togli</button>
              <button type="button" className="quiet" onClick={() => setAsking(null)}>Annulla</button>
            </div>
          )}
          {list.kept.length > 0 && (
            <details>
              <summary>Che cosa resta e perché ({list.kept.length})</summary>
              <ul className="plain" data-testid="bulk-kept">
                {list.kept.map((k) => <li key={k.name}>{k.name} <span className="muted small">{k.why}</span></li>)}
              </ul>
            </details>
          )}
          {list.removed.length > 0 && (
            <div data-testid="bulk-removed">
              <strong>Tolti</strong>
              <ul className="plain">
                {list.removed.map((r) => (
                  <li key={r.key}>
                    {r.name} <span className="muted small">{r.removed_at ? when(r.removed_at) : ""}</span>{" "}
                    <button type="button" className="link" onClick={() => restore(r.key)} disabled={busy} data-testid="bulk-restore">Rimetti com'era</button>
                  </li>
                ))}
              </ul>
            </div>
          )}
        </>
      )}
    </article>
  );
}
