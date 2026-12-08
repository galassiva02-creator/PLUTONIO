import { useEffect, useState } from "react";
import { call } from "../api";
import { label, size, t, when } from "../it";
import type { Attributed, ComponentDetail, ComponentFile, FileText, Finding, FindingPage, Origin } from "../types";
import type { Shell } from "../App";
import { VerificationSection } from "./Verification";
import { InstallFlow } from "./InstallFlow";
import { SkillFlow } from "./SkillFlow";
import type { AppError, PortReport } from "../types";

const VERDICT: Record<string, string> = { cross_agent: "Funziona anche negli altri programmi", host_specific: "Usa parti che esistono solo in Claude Code", unknown: "Non si sa se funziona negli altri programmi" };
const FORMATS: [string, string][] = [["agent_skill", "Cartella nel formato aperto delle skill"], ["gemini_extension", "Estensione di Gemini CLI"], ["codex_plugin", "Plugin di Codex"]];

/** Fase 8: una skill approvata verso Gemini CLI e Codex (portabilità, esportazione, installazione). */
function OtherPrograms({ versionId, name, shell }: { versionId: string; name: string; shell: Shell }) {
  const [report, setReport] = useState<PortReport | null>(null);
  const [format, setFormat] = useState("agent_skill");
  const [flow, setFlow] = useState(false);
  async function check() {
    try {
      setReport(await call<PortReport>("skill_check", { version_id: versionId }));
    } catch (e) {
      shell.fail(e);
    }
  }
  async function exportTo() {
    try {
      const r = await call<{ path: string }>("skill_export", { version_id: versionId, format });
      shell.say(`Esportata in ${r.path}. Nulla è stato installato.`);
    } catch (e) {
      shell.fail(e as AppError);
    }
  }
  return (
    <div className="bar" data-testid="card-other">
      <p className="muted small">Questa skill si può usare anche in altri programmi: Gemini CLI e Codex.</p>
      <button type="button" className="quiet" onClick={check}>Controlla se funziona negli altri programmi</button>
      <select aria-label="Formato di esportazione" value={format} onChange={(e) => setFormat(e.target.value)}>
        {FORMATS.map(([v, l]) => <option key={v} value={v}>{l}</option>)}
      </select>
      <button type="button" className="quiet" onClick={exportTo}>Esporta</button>
      <button type="button" onClick={() => setFlow(true)}>Installa in un altro programma…</button>
      {report && (
        <div data-testid="portability">
          <p><strong>{VERDICT[report.verdict] ?? report.verdict}</strong></p>
          {report.findings.filter((f) => f.severity !== "info").length > 0 && (
            <ul>{report.findings.filter((f) => f.severity !== "info").map((f, i) => <li key={i}>{f.rule}: {f.message}</li>)}</ul>
          )}
        </div>
      )}
      {flow && <SkillFlow shell={shell} request={{ action: "install", name, version_id: versionId }} onClose={() => setFlow(false)} />}
    </div>
  );
}

/** Segno dell'origine di un dato: è il modo in cui Plutonio distingue ciò che ha letto da ciò che ha dedotto. */
function OriginMark({ origin, detail }: { origin?: Origin | null; detail?: Attributed }) {
  const key = origin ?? "none";
  const extra = detail?.origin === "inferred" && detail.confidence !== undefined
    ? ` (fiducia ${Math.round(detail.confidence * 100)}%${detail.method ? `, ${detail.method}` : ""})`
    : "";
  return <span className={`origin origin-${key}`}>{t.origin[key]}{extra}</span>;
}

function Unknown() {
  return <em className="unknown">{t.unknown}</em>;
}

function Row({ name, children, origin, detail }: { name: string; children: React.ReactNode; origin?: Origin | null; detail?: Attributed }) {
  return (
    <tr>
      <th scope="row">{name}</th>
      <td>{children}</td>
      <td>{origin !== undefined || detail ? <OriginMark origin={detail?.origin ?? origin} detail={detail} /> : null}</td>
    </tr>
  );
}

function tri(v: boolean | string): string {
  if (v === true) return "sì";
  if (v === false) return "no";
  if (v === "not_applicable") return "non serve";
  return t.unknown;
}

const ROLES = ["agent_harness", "cross_cutting", "domain", "host_specific", "integration"];

export function ComponentCard({ id, shell, onClose, onArchived, onOpenSource, onOpenComponent, onChanged }: {
  id: string; shell: Shell; onClose: () => void; onArchived: () => void; onOpenSource?: (id: string) => void;
  onOpenComponent?: (id: string) => void; onChanged?: () => void;
}) {
  const [detail, setDetail] = useState<ComponentDetail | null>(null);
  const { fail, say } = shell;

  const [reload, setReload] = useState(0);
  const [installing, setInstalling] = useState(false);
  useEffect(() => {
    call<ComponentDetail>("component_get", { id }).then(setDetail).catch(fail);
  }, [id, reload, fail]);
  useEffect(() => setDetail(null), [id]);

  async function archive() {
    try {
      await call("component_archive", { id });
      say("Componente archiviato. Resta salvato e nel registro, ma non compare più negli elenchi.");
      onArchived();
    } catch (e) {
      fail(e);
    }
  }

  if (!detail) return <aside className="card" aria-label="Scheda del componente"><p className="muted">Sto aprendo la scheda…</p></aside>;
  const r = detail.record;
  const v = r.version;
  const hosts = v.supported_hosts === "unknown" ? null : v.supported_hosts;

  return (
    <aside className="card" aria-labelledby="card-title">
      <header className="bar">
        <h2 id="card-title">{r.name}</h2>
        <button type="button" className="quiet" onClick={onClose}>Chiudi la scheda</button>
      </header>
      <p className="card-lead">{v.description.value || <Unknown />}</p>

      <VerificationSection componentId={detail.id} versionId={detail.version_id} shell={shell} onOpenComponent={onOpenComponent}
        onChanged={() => { setReload((n) => n + 1); onChanged?.(); }} />

      {["skill", "agent", "command", "plugin"].includes(r.component_type) && (detail.state === "approved" || detail.state === "restricted") && (
        <div className="bar" data-testid="card-install">
          <p className="muted small">L'hai approvato, quindi puoi installarlo in Claude Code. Prima vedrai che cosa cambia.</p>
          <button type="button" onClick={() => setInstalling(true)}>Installa in Claude Code…</button>
        </div>
      )}
      {r.component_type === "skill" && (detail.state === "approved" || detail.state === "restricted") && (
        <OtherPrograms versionId={detail.version_id} name={r.name} shell={shell} />
      )}
      {installing && <InstallFlow shell={shell} request={{ action: "install", name: r.name, version_id: detail.version_id }} onClose={() => setInstalling(false)} />}

      <table className="facts">
        <thead><tr><th>Voce</th><th>Valore</th><th>Da dove viene</th></tr></thead>
        <tbody>
          <Row name="Tipo" origin="extracted">{label(t.type, r.component_type)}</Row>
          <Row name="Descrizione" detail={v.description}>{v.description.value || <Unknown />}</Row>
          <Row name="Stato in Plutonio">{label(t.state, detail.state)}</Row>
          <Row name="Affidabilità">{label(t.trust, detail.trust_level)}</Row>
          <Row name="Ruolo" origin={detail.roles_origin === "user" ? "user" : "inferred"}>
            {(detail.functional_roles ?? r.functional_roles).map((x) => label(t.role, x)).join(", ") || <Unknown />}
          </Row>
          <Row name="Portabilità">{r.portability === "unknown" ? <Unknown /> : label(t.portability, r.portability)}</Row>
          <Row name="Funziona con" origin={hosts?.[0]?.origin}>
            {hosts ? hosts.map((h) => h.value).join(", ") : <Unknown />}
          </Row>
          <Row name="Licenza" origin={v.license.value === "unknown" ? undefined : "extracted"}>
            {v.license.value === "unknown" ? <Unknown /> : <>{v.license.value} <span className="muted small">(prova: {v.license.evidence})</span></>}
          </Row>
          <Row name="Fonte" origin="extracted">
            {r.source.repository_url ?? (r.source.kind === "local_dir" ? "cartella locale" : r.source.kind === "archive" ? "file .zip" : <Unknown />)}
            {r.source.path && <span className="muted small"> in <span className="path">{r.source.path}</span></span>}
            {detail.source_repository_id && onOpenSource && (
              <button type="button" className="link block" onClick={() => onOpenSource(detail.source_repository_id!)}>Vedi la fonte</button>
            )}
          </Row>
          <Row name="Versione esatta" origin="extracted">
            {r.source.commit_sha ? <span className="path">{r.source.commit_sha}</span> : <Unknown />}
          </Row>
          <Row name="Impronta del contenuto" origin="extracted"><span className="path">{v.content_hash}</span></Row>
          <Row name="Caricato in Plutonio">{when(detail.created_at)}{detail.version_count > 1 && ` (${detail.version_count} versioni)`}</Row>
        </tbody>
      </table>

      <h3>Programmi e script che contiene</h3>
      {v.executable_surfaces.length === 0 ? (
        <p className="muted">Nessuno: questo componente è solo testo.</p>
      ) : (
        <ul className="surfaces">
          {v.executable_surfaces.map((s, i) => (
            <li key={i}>
              <strong>{label(t.surface, s.kind)}</strong>{s.event && ` all'evento ${s.event}`}
              {s.command && <span className="path block">{s.command}</span>}
              <span className="muted small">Scarica qualcosa da Internet: {tri(s.fetches_from_network)}. Versione bloccata: {tri(s.pinned)}.</span>
            </li>
          ))}
        </ul>
      )}
      <p className="muted small">Plutonio non ha mai avviato nulla di questo componente.</p>

      <Findings versionId={detail.version_id} shell={shell} />

      <h3>Permessi che chiede</h3>
      {v.permissions.length === 0 ? (
        <p className="muted">Nessuno: né dichiarato dall'autore né trovato da Plutonio.</p>
      ) : (
        <table className="facts">
          <thead><tr><th>Permesso</th><th>Perché</th><th>Da dove viene</th></tr></thead>
          <tbody>
            {v.permissions.map((p, i) => (
              <tr key={i}>
                <th scope="row">{label(t.permAction, p.action)} <span className="muted small">su {p.scope}</span></th>
                <td>{p.reason}{p.evidence && <span className="muted small"> ({p.evidence})</span>}</td>
                <td><OriginMark origin={p.origin ?? null} /></td>
              </tr>
            ))}
          </tbody>
        </table>
      )}

      <Classification detail={detail} shell={shell} onSaved={() => setReload((n) => n + 1)} />

      <Files versionId={detail.version_id} shell={shell} />

      <footer className="card-foot">
        {detail.archived_at
          ? <p className="muted">Archiviato il {when(detail.archived_at)}.</p>
          : <button type="button" className="quiet" onClick={archive}>Archivia questo componente</button>}
      </footer>
    </aside>
  );
}

function Findings({ versionId, shell }: { versionId: string; shell: Shell }) {
  const [page, setPage] = useState<FindingPage | null>(null);
  const [reload, setReload] = useState(0);
  const { fail } = shell;
  useEffect(() => {
    call<FindingPage>("finding_list", { version_id: versionId, limit: 100 }).then(setPage).catch(fail);
  }, [versionId, reload, fail]);

  async function setStatus(f: Finding, status: Finding["status"]) {
    try {
      await call("finding_set_status", { id: f.id, status });
      setReload((n) => n + 1);
    } catch (e) {
      fail(e);
    }
  }

  if (!page) return null;
  return (
    <>
      <h3>Segnalazioni</h3>
      {page.total === 0 ? <p className="muted">Nessuna. Le segnalazioni sono indizi trovati leggendo il testo, non sentenze.</p> : (
        <ul className="findings" data-testid="findings">
          {page.items.map((f) => (
            <li key={f.id} className={`finding sev-${f.severity} status-${f.status}`}>
              <div className="finding-head">
                <strong>{label(t.rule, f.rule)}</strong>
                <span className="small">gravità {label(t.severity, f.severity).toLowerCase()}, {label(t.findingStatus, f.status).toLowerCase()}</span>
              </div>
              <p className="small">{f.message}</p>
              {f.excerpt && <pre className="excerpt">{f.excerpt}</pre>}
              {f.path && <span className="muted small">{f.path}{f.line !== null && `, riga ${f.line}`}</span>}
              <div className="inline">
                {f.status !== "seen" && <button type="button" className="quiet" onClick={() => setStatus(f, "seen")}>Segna come già vista</button>}
                {f.status !== "false_positive" && <button type="button" className="quiet" onClick={() => setStatus(f, "false_positive")}>È un falso allarme</button>}
                {f.status !== "open" && <button type="button" className="quiet" onClick={() => setStatus(f, "open")}>Riapri</button>}
              </div>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

function Classification({ detail, shell, onSaved }: { detail: ComponentDetail; shell: Shell; onSaved: () => void }) {
  const roles = detail.functional_roles ?? detail.record.functional_roles;
  const [editing, setEditing] = useState(false);
  const [picked, setPicked] = useState<string[]>(roles);
  const why = detail.record.version.host_extras?.plutonio;
  const { fail, say } = shell;

  async function save() {
    try {
      await call("component_set_roles", { id: detail.id, functional_roles: picked });
      say("Ruoli salvati. Le prossime importazioni non li cambieranno.");
      setEditing(false);
      onSaved();
    } catch (e) {
      fail(e);
    }
  }

  return (
    <>
      <h3>Perché è classificato così</h3>
      {why ? (
        <ul className="evidence small">
          {why.type_rule && <li>Tipo: {why.type_rule}</li>}
          {why.portability_method && <li>Portabilità: {why.portability_method}</li>}
          {why.roles_method && <li>Ruoli: {why.roles_method}</li>}
        </ul>
      ) : <p className="muted">Nessuna motivazione salvata: questo componente non viene da un'importazione.</p>}
      <p className="small">
        {detail.roles_origin === "user" ? "I ruoli li hai scelti tu." : "I ruoli li ha dedotti Plutonio: puoi correggerli."}{" "}
        {!editing && <button type="button" className="link" onClick={() => { setPicked(roles); setEditing(true); }}>Correggi i ruoli</button>}
      </p>
      {editing && (
        <fieldset className="roles">
          <legend className="sr">Ruoli del componente</legend>
          {ROLES.map((r) => (
            <label key={r} className="inline">
              <input type="checkbox" checked={picked.includes(r)}
                onChange={(e) => setPicked(e.target.checked ? [...picked, r] : picked.filter((x) => x !== r))} />
              {label(t.role, r)}
            </label>
          ))}
          <div className="inline">
            <button type="button" onClick={save}>Salva i ruoli</button>
            <button type="button" className="quiet" onClick={() => setEditing(false)}>Annulla</button>
          </div>
        </fieldset>
      )}
    </>
  );
}

function Files({ versionId, shell }: { versionId: string; shell: Shell }) {
  const [files, setFiles] = useState<ComponentFile[] | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  const [text, setText] = useState<FileText | null>(null);
  const { fail } = shell;
  useEffect(() => {
    setOpen(null);
    setText(null);
    call<{ items: ComponentFile[] }>("component_files", { version_id: versionId }).then((r) => setFiles(r.items)).catch(fail);
  }, [versionId, fail]);

  async function show(f: ComponentFile) {
    if (open === f.path) {
      setOpen(null);
      return;
    }
    setOpen(f.path);
    setText(null);
    try {
      setText(await call<FileText>("file_text", { hash: f.hash, max_bytes: 65536 }));
    } catch (e) {
      fail(e);
    }
  }

  if (!files || files.length === 0) return null;
  return (
    <>
      <h3>File</h3>
      <p className="muted small">Il testo viene solo mostrato: Plutonio non apre questi file con altri programmi. Password e chiavi sono nascoste.</p>
      <ul className="files" data-testid="files">
        {files.map((f) => (
          <li key={f.path}>
            <button type="button" className="link" aria-expanded={open === f.path} onClick={() => show(f)}>{f.path}</button>{" "}
            <span className="muted small">{label(t.fileRole, f.role)}, {size(f.size_bytes)}</span>
            {open === f.path && (
              text === null ? <p className="muted small">Sto aprendo il testo…</p>
                : text.text === null
                  ? <p className="muted small">{!text.stored ? "File troppo grande: Plutonio ne conserva solo l'impronta." : "Non è un file di testo, quindi non viene mostrato."}</p>
                  : <pre className="file-text" data-testid="file-text">{text.text}{text.truncated && "\n[…testo troncato]"}</pre>
            )}
          </li>
        ))}
      </ul>
    </>
  );
}
