// Schermata «Raccolte»: cartelle firmate con i componenti approvati, da copiare su un altro PC; importazione
// con controllo di firma e impronte prima di tutto. Plutonio non pubblica nulla.
import { useCallback, useEffect, useState } from "react";
import { call } from "../api";
import { when } from "../it";
import type { AppError, CollectionItemPreview, CollectionRow, ComponentSummary, KeyStatus, SearchResult } from "../types";
import type { Shell } from "../App";

const STATE: Record<string, string> = { signed_by_me: "Firmata da te", trusted: "Firmata da una chiave di cui ti fidi", unknown_key: "Firmata da una chiave sconosciuta", invalid: "Firma non valida: raccolta rifiutata" };
const FORMAT: Record<string, string> = { claude_plugin: "plugin di Claude Code", agent_skill: "skill nel formato aperto" };

type Pending =
  | { kind: "key" }
  | { kind: "create"; items: CollectionItemPreview[]; notes: { note: string }[] }
  | { kind: "import"; state: string; fingerprint: string; items: CollectionItemPreview[]; name: string };

export function Collections({ shell }: { shell: Shell }) {
  const [key, setKey] = useState<KeyStatus | null>(null);
  const [rows, setRows] = useState<CollectionRow[]>([]);
  const [approved, setApproved] = useState<(ComponentSummary & { version_id: string })[]>([]);
  const [chosen, setChosen] = useState<string[]>([]);
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [path, setPath] = useState("");
  const [pending, setPending] = useState<Pending | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const { fail, say } = shell;

  const load = useCallback(async () => {
    try {
      setKey(await call<KeyStatus>("collection_key"));
      setRows((await call<{ collections: CollectionRow[] }>("collection_list")).collections);
      const r = await call<SearchResult>("catalog_search", { text: "", filters: { state: ["approved", "restricted"] }, limit: 200 });
      const items = r.items.filter((i) => ["skill", "agent", "command", "plugin"].includes(i.component_type) && !i.has_executable_surface);
      const full = await Promise.all(items.map(async (i) => ({ ...i, version_id: (await call<{ version_id: string }>("component_get", { id: i.id })).version_id })));
      setApproved(full);
    } catch (e) {
      fail(e);
    }
  }, [fail]);
  useEffect(() => { load(); }, [load]);

  async function createKey() {
    try {
      const k = await call<KeyStatus>("collection_key_create", { confirmed: true });
      setKey(k);
      say("Chiave di firma creata sul tuo computer.");
    } catch (e) {
      fail(e);
    } finally {
      setPending(null);
    }
  }

  async function create(confirmed: boolean) {
    setProblem(null);
    setBusy(true);
    try {
      const r = await call<{ path: string; items: CollectionItemPreview[] }>("collection_create", { name, description, version_ids: chosen, confirmed });
      setPending(null);
      setChosen([]);
      say(`Raccolta «${name}» creata e firmata in ${r.path}`);
      load();
    } catch (e) {
      const ae = e as AppError;
      if (ae.code === "approval_required" && ae.details?.items) setPending({ kind: "create", items: ae.details.items as CollectionItemPreview[], notes: (ae.details.notes ?? []) as { note: string }[] });
      else setProblem(ae.message);
    } finally {
      setBusy(false);
    }
  }

  async function importFrom(confirmed: boolean, trust: boolean) {
    setProblem(null);
    setBusy(true);
    try {
      const r = await call<{ import_path: string; signature_state: string; items: CollectionItemPreview[] }>("collection_import", { path: path.trim(), confirmed, trust_new_key: trust });
      setPending(null);
      // Firma a posto: i componenti entrano con l'importazione normale, in sola lettura, poi la verifica.
      const p = await call<{ job_id: string }>("import_preview", { source: { kind: "local_dir", path: r.import_path } });
      await call("import_start", { job_id: p.job_id });
      say(`Raccolta controllata (${STATE[r.signature_state].toLowerCase()}): i componenti sono entrati nel catalogo e vanno verificati.`);
      load();
    } catch (e) {
      const ae = e as AppError;
      const pv = ae.details?.preview as { signature_state: string; fingerprint: string; items: CollectionItemPreview[]; name: string } | undefined;
      if (ae.code === "approval_required" && pv) setPending({ kind: "import", state: pv.signature_state, fingerprint: pv.fingerprint, items: pv.items, name: pv.name });
      else {
        setProblem(ae.message);
        load();
      }
    } finally {
      setBusy(false);
    }
  }

  async function choose() {
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const picked = await open({ directory: true, multiple: false, title: "Scegli la cartella della raccolta" });
      if (typeof picked === "string") setPath(picked);
    } catch (e) {
      fail(e);
    }
  }

  const toggle = (v: string) => setChosen((c) => (c.includes(v) ? c.filter((x) => x !== v) : [...c, v]));

  return (
    <section aria-labelledby="collections-title">
      <h1 id="collections-title">Raccolte</h1>
      <p className="lead">Una raccolta è una cartella con dei componenti che hai approvato, firmata dal tuo computer. Puoi copiarla su un altro computer o metterla in un tuo repository privato. Plutonio non la pubblica da nessuna parte.</p>

      <div className="bar" data-testid="collection-key">
        {key?.exists
          ? <p>Chiave di firma: <code>{key.fingerprint}</code>{key.protected ? " (protetta da Windows)" : " (non protetta su questo sistema: va bene solo per le prove)"}</p>
          : <><p className="muted">Per firmare serve una chiave. Plutonio la crea sul tuo computer e non la fa mai uscire da lì.</p>
              <button type="button" onClick={() => setPending({ kind: "key" })}>Crea la chiave…</button></>}
      </div>

      <h2>Nuova raccolta</h2>
      <form className="filters" onSubmit={(e) => { e.preventDefault(); create(false); }}>
        <label className="grow"><span>Nome della raccolta</span><input value={name} onChange={(e) => setName(e.target.value)} placeholder="per-esempio-le-mie-skill" /></label>
        <label className="grow"><span>Descrizione</span><input value={description} onChange={(e) => setDescription(e.target.value)} /></label>
        <fieldset className="choices" style={{ flexBasis: "100%" }} data-testid="collection-choose">
          <legend>Componenti approvati</legend>
          {approved.length === 0 && <p className="muted">Non hai ancora componenti approvati da mettere in una raccolta.</p>}
          {approved.map((c) => (
            <label key={c.id} className="choice">
              <input type="checkbox" checked={chosen.includes(c.version_id)} disabled={c.license === "unknown"} onChange={() => toggle(c.version_id)} /> {c.name}
              <span className="muted small"> ({c.component_type}, {c.license === "unknown" ? "licenza non nota: non si può condividere" : `licenza ${c.license}`})</span>
            </label>
          ))}
        </fieldset>
        <button type="submit" disabled={!key?.exists || !name || chosen.length === 0 || busy}>Mostra che cosa ci va dentro</button>
      </form>

      <h2>Importa una raccolta</h2>
      <form className="filters" onSubmit={(e) => { e.preventDefault(); importFrom(false, false); }}>
        <label className="grow"><span>Cartella della raccolta</span><input value={path} onChange={(e) => setPath(e.target.value)} /></label>
        <button type="button" className="quiet" onClick={choose}>Scegli…</button>
        <button type="submit" disabled={!path.trim() || busy}>Controlla la firma</button>
      </form>
      {problem && <p className="verdict verdict-bad" data-testid="collection-problem">{problem}</p>}

      {rows.length > 0 && (
        <table className="grid" data-testid="collections">
          <thead><tr><th>Raccolta</th><th>Firma</th><th>Componenti</th><th>Quando</th></tr></thead>
          <tbody>
            {rows.map((r) => (
              <tr key={r.collection_id}>
                <td><strong>{r.name}</strong><span className="row-sub">{r.direction === "created" ? "creata qui" : "importata"}: {r.path}</span></td>
                <td>{STATE[r.signature_state] ?? r.signature_state}<span className="row-sub">{r.fingerprint.slice(0, 23)}…</span></td>
                <td>{r.items}</td>
                <td>{when(r.created_at)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}

      {pending && (
        <div className="dialog-back">
          <div className="dialog" role="alertdialog" aria-modal="true" aria-labelledby="collection-confirm-title">
            {pending.kind === "key" && <>
              <h2 id="collection-confirm-title">Creare la chiave di firma?</h2>
              <p>Plutonio crea una chiave sul tuo computer, protetta da Windows e legata al tuo utente. La chiave non esce mai dal computer: nelle raccolte finisce solo la parte pubblica, che serve a controllare la firma.</p>
              <div className="dialog-actions">
                <button type="button" className="quiet" onClick={() => setPending(null)}>Annulla</button>
                <button type="button" onClick={createKey}>Conferma: crea la chiave</button>
              </div>
            </>}
            {pending.kind === "create" && <>
              <h2 id="collection-confirm-title">Creare la raccolta «{name}»?</h2>
              <ul>{pending.items.map((i) => <li key={`${i.name}-${i.format}`}>{i.name}: {FORMAT[i.format] ?? i.format}, licenza {i.license}</li>)}</ul>
              {pending.notes.map((n) => <p key={n.note} className="muted small">{n.note}</p>)}
              <div className="dialog-actions">
                <button type="button" className="quiet" onClick={() => setPending(null)}>Annulla</button>
                <button type="button" onClick={() => create(true)}>Conferma: crea e firma</button>
              </div>
            </>}
            {pending.kind === "import" && <>
              <h2 id="collection-confirm-title">Importare la raccolta «{pending.name}»?</h2>
              <p data-testid="collection-signature"><strong>{STATE[pending.state]}</strong></p>
              {pending.state === "unknown_key" && <p>Impronta della chiave: <code>{pending.fingerprint}</code>. Fidati solo se sai con certezza da chi viene.</p>}
              <ul>{pending.items.map((i) => <li key={`${i.name}-${i.format}`}>{i.name}: {FORMAT[i.format] ?? i.format}, licenza {i.license}</li>)}</ul>
              <p className="muted small">I componenti entrano nel catalogo e andranno verificati: non viene installato nulla.</p>
              <div className="dialog-actions">
                <button type="button" className="quiet" onClick={() => setPending(null)}>Annulla</button>
                <button type="button" onClick={() => importFrom(true, pending.state === "unknown_key")}>
                  {pending.state === "unknown_key" ? "Fidati di questa chiave e importa" : "Conferma: importa"}
                </button>
              </div>
            </>}
          </div>
        </div>
      )}
    </section>
  );
}
