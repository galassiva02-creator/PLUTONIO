// «Ripristina» (1.8.7, D-69, FR-088…FR-090): toglie da Claude Code tutti i componenti, anche quelli che non ha
// installato Plutonio, dopo una copia completa e controllata. Quattro passi: guarda, copia, svuota, controlla.
// Si parte solo scrivendo la parola e dopo aver chiuso Claude Code; poi «Rimetti Plutonio» o «Rimetti com'era».
import { useCallback, useEffect, useState } from "react";
import { call } from "../api";
import type { Shell } from "../App";
import { size, when } from "../it";

type Counts = { plugins: number; marketplaces: number; connectors: number; skills: number; other_files: number; hooks: number };
type Preview = {
  items: {
    plugins: { id: string; scope: string; project?: string | null; origin: string }[];
    marketplaces: { name: string; only_in_settings: boolean }[];
    connectors: { name: string; scope: string; project?: string }[];
    personal: { dir: string; entries: string[] }[];
    claude_md: boolean;
    hooks: string[];
  };
  counts: Counts; total: number; kept: { name: string; why: string }[]; hash: string; confirm_word: string; config_dir: string;
};
type Step = { what: string; name: string; ok: boolean; message?: string };
type Done = { id: string; ok: boolean; steps: Step[]; failed: number; remaining: string[]; bytes: number };
type Backup = { id: string; kind: string; of?: string | null; created_at: string; total?: number; bytes: number; ok?: boolean | null; restored_at?: string | null };

const COUNT_LABEL: [keyof Counts, string][] = [
  ["plugins", "plugin"], ["marketplaces", "elenchi di plugin"], ["connectors", "connettori"], ["skills", "skill"], ["other_files", "agenti, comandi, regole e istruzioni"], ["hooks", "hook nelle impostazioni"],
];
const DIR_LABEL: Record<string, string> = { skills: "Skill", agents: "Agenti", commands: "Comandi", "output-styles": "Stili di risposta", rules: "Regole" };

export function ResetCard({ shell }: { shell: Shell }) {
  const [pv, setPv] = useState<Preview | null>(null);
  const [typed, setTyped] = useState("");
  const [closed, setClosed] = useState(false);
  const [busy, setBusy] = useState<"" | "preview" | "apply" | "restore">("");
  const [done, setDone] = useState<Done | null>(null);
  const [backups, setBackups] = useState<Backup[]>([]);
  const [asking, setAsking] = useState<{ id: string; what: "restore" | "delete" } | null>(null);

  const loadBackups = useCallback(() => {
    call<{ backups: Backup[] }>("install_reset_list").then((r) => setBackups(r.backups)).catch(shell.fail);
  }, [shell]);
  useEffect(loadBackups, [loadBackups]);

  const look = async () => {
    setBusy("preview");
    setDone(null);
    try {
      setPv(await call<Preview>("install_reset_preview"));
      setTyped("");
    } catch (e) {
      shell.fail(e);
    } finally {
      setBusy("");
    }
  };

  const apply = async () => {
    if (!pv) return;
    setBusy("apply");
    try {
      const r = await call<Done>("install_reset_apply", { confirmed_hash: pv.hash, typed });
      setDone(r);
      setPv(null);
      setTyped("");
      setClosed(false);
      shell.say(r.ok ? "Claude Code è pulito. La copia completa è nei dati di Plutonio." : `Ripristino finito con ${r.failed} voci non tolte: guarda il riepilogo.`);
      loadBackups();
    } catch (e) {
      shell.fail(e);
    } finally {
      setBusy("");
    }
  };

  const restore = async (id: string) => {
    setBusy("restore");
    setAsking(null);
    try {
      const r = await call<{ ok: boolean; missing: string[]; steps: Step[] }>("install_reset_restore", { id, confirmed: true });
      const bad = r.steps.filter((s) => !s.ok).map((b) => `${b.name}: ${b.message}`).concat(r.missing.map((m) => `manca ${m}`));
      shell.say(r.ok ? "Claude Code è di nuovo com'era. Riavvia Claude Code per vederlo." : `Rimesso in parte: ${bad.join("; ")}`);
      setDone(null);
      loadBackups();
    } catch (e) {
      shell.fail(e);
    } finally {
      setBusy("");
    }
  };

  const remove = async (id: string) => {
    setAsking(null);
    try {
      await call("install_reset_delete", { id, confirmed: true });
      shell.say("Copia eliminata.");
      loadBackups();
    } catch (e) {
      shell.fail(e);
    }
  };

  const ready = !!pv && pv.total > 0 && closed && typed.trim() === pv.confirm_word && !busy;
  return (
    <article className="tile" data-testid="reset-card">
      <header className="card-head"><h3>Ripristina Claude Code</h3></header>
      <p className="card-summary">
        Toglie da Claude Code tutti i plugin, le skill, i connettori e gli hook, anche quelli che non ha installato Plutonio. Restano il tuo accesso, la
        cronologia delle chat e le preferenze. Prima fa una copia completa: puoi rimettere tutto com'era quando vuoi.
      </p>

      {!pv && !done && (
        <button type="button" onClick={look} disabled={!!busy} data-testid="reset-look">
          {busy === "preview" ? <><span className="spinner" aria-hidden="true" /> Leggo Claude Code…</> : "1. Guarda che cosa verrebbe tolto"}
        </button>
      )}

      {pv && (
        <div data-testid="reset-preview">
          {pv.total === 0 ? <p className="verdict verdict-ok" data-testid="reset-empty">Claude Code è già pulito: non c'è niente da togliere.</p> : (
            <>
              <ul className="reset-counts" data-testid="reset-counts">
                {COUNT_LABEL.filter(([k]) => pv.counts[k] > 0).map(([k, label]) => (
                  <li key={k}><span className="big">{pv.counts[k]}</span> <span className="unit">{label}</span></li>
                ))}
              </ul>
              <details>
                <summary>Elenco completo ({pv.total} voci)</summary>
                <ul className="plain small" data-testid="reset-items">
                  {pv.items.plugins.map((p) => <li key={`${p.scope}:${p.project ?? ""}:${p.id}`}><strong>{p.id}</strong> <span className="muted">plugin {p.scope === "local" ? `nel progetto ${p.project}` : "per tutto Claude Code"}{p.origin === "plutonio" ? ", di Plutonio" : ""}</span></li>)}
                  {pv.items.marketplaces.map((m) => <li key={`m:${m.name}`}><strong>{m.name}</strong> <span className="muted">elenco di plugin{m.only_in_settings ? ", rimasto solo nelle impostazioni" : ""}</span></li>)}
                  {pv.items.connectors.map((c) => <li key={`c:${c.scope}:${c.project ?? ""}:${c.name}`}><strong>{c.name}</strong> <span className="muted">connettore {c.scope === "local" ? `nel progetto ${c.project}` : "per tutto Claude Code"}</span></li>)}
                  {pv.items.personal.map((d) => <li key={`d:${d.dir}`}><strong>{DIR_LABEL[d.dir] ?? d.dir}</strong> <span className="muted">{d.entries.join(", ")}</span></li>)}
                  {pv.items.claude_md && <li><strong>CLAUDE.md</strong> <span className="muted">le tue istruzioni personali</span></li>}
                  {pv.items.hooks.length > 0 && <li><strong>Hook</strong> <span className="muted">{pv.items.hooks.join(", ")}</span></li>}
                </ul>
              </details>
              <details>
                <summary>Che cosa resta e perché ({pv.kept.length})</summary>
                <ul className="plain small" data-testid="reset-kept">
                  {pv.kept.map((k) => <li key={k.name}>{k.name} <span className="muted">{k.why}</span></li>)}
                </ul>
              </details>
              <div className="verdict verdict-ask" role="group" aria-label="Conferma del ripristino" data-testid="reset-confirm">
                <p><strong>2. Prima di partire</strong>: chiudi tutte le finestre di Claude Code e l'app Claude, altrimenti potrebbero riscrivere gli stessi file.</p>
                <label><input type="checkbox" checked={closed} onChange={(e) => setClosed(e.target.checked)} data-testid="reset-closed" /> Ho chiuso Claude Code e l'app Claude</label>
                <label className="block">Per confermare scrivi <strong>{pv.confirm_word}</strong>{" "}
                  <input type="text" value={typed} onChange={(e) => setTyped(e.target.value)} autoComplete="off" spellCheck={false} aria-label={`Scrivi ${pv.confirm_word}`} data-testid="reset-word" style={{ width: "12em" }} />
                </label>
                <p className="small muted">Plutonio copia prima ogni file che cambierà (cartella «ripristino» nei suoi dati) e controlla la copia. Se la copia non riesce, non tocca niente.</p>
                <button type="button" className="danger" onClick={apply} disabled={!ready} data-testid="reset-apply">
                  {busy === "apply" ? <><span className="spinner" aria-hidden="true" /> Copio e svuoto Claude Code…</> : "3. Ripristina Claude Code"}
                </button>{" "}
                <button type="button" className="quiet" onClick={() => setPv(null)} disabled={!!busy}>Annulla</button>
              </div>
            </>
          )}
          {pv.total === 0 && <button type="button" className="quiet" onClick={() => setPv(null)}>Chiudi</button>}
        </div>
      )}

      {done && (
        <div data-testid="reset-done" role="status">
          <p className={`verdict ${done.ok ? "verdict-ok" : "verdict-bad"}`}>
            {done.ok ? "4. Fatto: Claude Code è pulito. Riavvialo per vederlo." : `4. Finito, ma ${done.failed + done.remaining.length} voci sono rimaste: le trovi qui sotto.`}
          </p>
          {!done.ok && (
            <ul className="plain small" data-testid="reset-problems">
              {done.steps.filter((s) => !s.ok).map((s) => <li key={`${s.what}:${s.name}`}><strong>{s.name}</strong> <span className="muted">{s.message}</span></li>)}
              {done.remaining.map((r) => <li key={r}>Ancora presente: {r}</li>)}
            </ul>
          )}
          <p className="small muted">Copia completa salvata ({size(done.bytes)}).</p>
          <button type="button" onClick={() => shell.go("setup")} data-testid="reset-plutonio">Rimetti Plutonio</button>{" "}
          <button type="button" className="quiet" onClick={() => setAsking({ id: done.id, what: "restore" })} disabled={!!busy} data-testid="reset-undo">Rimetti com'era</button>
          <p className="small muted">«Rimetti Plutonio» apre la Configurazione: premi «Prepara tutto» per reinstallare l'orchestratore, gli hook e la base. I moduli si riaccendono dalla scheda Moduli.</p>
        </div>
      )}

      {asking && (
        <div className="verdict verdict-ask" role="alertdialog" aria-label="Conferma" data-testid="reset-ask">
          {asking.what === "restore" ? (
            <p>Rimettere Claude Code e i dati di Plutonio com'erano il {when(backups.find((b) => b.id === asking.id)?.created_at)}? Chiudi prima Claude Code. Plutonio copia lo stato di adesso, così puoi tornare anche a questo.</p>
          ) : (
            <p>Eliminare questa copia? Dopo non si potrà più rimettere com'era da qui.</p>
          )}
          <button type="button" className={asking.what === "delete" ? "danger" : ""} onClick={() => (asking.what === "restore" ? restore(asking.id) : remove(asking.id))} disabled={!!busy} data-testid="reset-ask-yes">
            {asking.what === "restore" ? "Conferma: rimetti com'era" : "Conferma: elimina"}
          </button>{" "}
          <button type="button" className="quiet" onClick={() => setAsking(null)}>Annulla</button>
        </div>
      )}
      {busy === "restore" && <p role="status"><span className="spinner" aria-hidden="true" /> Rimetto i file com'erano…</p>}

      {backups.length > 0 && (
        <details data-testid="reset-backups">
          <summary>Copie salvate ({backups.length})</summary>
          <ul className="plain small">
            {backups.map((b) => (
              <li key={b.id} data-testid="reset-backup">
                <strong>{when(b.created_at)}</strong>{" "}
                <span className="muted">{b.kind === "pre-restore" ? "stato prima di un «Rimetti com'era»" : `ripristino, ${b.total ?? 0} voci tolte`}, {size(b.bytes)}{b.restored_at ? `, rimessa il ${when(b.restored_at)}` : ""}</span>{" "}
                <button type="button" className="link" onClick={() => setAsking({ id: b.id, what: "restore" })} disabled={!!busy}>Rimetti com'era</button>{" · "}
                <button type="button" className="link" onClick={() => setAsking({ id: b.id, what: "delete" })} disabled={!!busy}>Elimina questa copia</button>
              </li>
            ))}
          </ul>
        </details>
      )}
    </article>
  );
}
