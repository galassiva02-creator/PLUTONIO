import { useEffect, useState } from "react";
import { call } from "../api";
import { label, t, when } from "../it";
import type { Attributed, ComponentDetail, Origin } from "../types";
import type { Shell } from "../App";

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
  if (v === "not_applicable") return "non applicabile";
  return t.unknown;
}

export function ComponentCard({ id, shell, onClose, onArchived }: { id: string; shell: Shell; onClose: () => void; onArchived: () => void }) {
  const [detail, setDetail] = useState<ComponentDetail | null>(null);
  const { fail, say } = shell;

  useEffect(() => {
    setDetail(null);
    call<ComponentDetail>("component_get", { id }).then(setDetail).catch(fail);
  }, [id, fail]);

  async function archive() {
    try {
      await call("component_archive", { id });
      say("Componente archiviato. Resta nei dati e nel registro, ma non compare più negli elenchi.");
      onArchived();
    } catch (e) {
      fail(e);
    }
  }

  if (!detail) return <aside className="card" aria-label="Scheda del componente"><p className="muted">Apro la scheda…</p></aside>;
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

      <table className="facts">
        <thead><tr><th>Dato</th><th>Valore</th><th>Da dove viene</th></tr></thead>
        <tbody>
          <Row name="Tipo" origin="extracted">{label(t.type, r.component_type)}</Row>
          <Row name="Descrizione" detail={v.description}>{v.description.value || <Unknown />}</Row>
          <Row name="Stato in Plutonio">{label(t.state, detail.state)}</Row>
          <Row name="Fiducia">{label(t.trust, detail.trust_level)}</Row>
          <Row name="Ruolo">{r.functional_roles.map((x) => label(t.role, x)).join(", ") || <Unknown />}</Row>
          <Row name="Portabilità">{r.portability === "unknown" ? <Unknown /> : label(t.portability, r.portability)}</Row>
          <Row name="Host supportati" origin={hosts?.[0]?.origin}>
            {hosts ? hosts.map((h) => h.value).join(", ") : <Unknown />}
          </Row>
          <Row name="Licenza" origin={v.license.value === "unknown" ? undefined : "extracted"}>
            {v.license.value === "unknown" ? <Unknown /> : <>{v.license.value} <span className="muted small">(prova: {v.license.evidence})</span></>}
          </Row>
          <Row name="Fonte" origin="extracted">
            {r.source.repository_url ?? <Unknown />}
            {r.source.path && <span className="muted small"> in {r.source.path}</span>}
          </Row>
          <Row name="Versione esatta" origin="extracted">
            {r.source.commit_sha ? <span className="path">{r.source.commit_sha}</span> : <Unknown />}
          </Row>
          <Row name="Impronta del contenuto" origin="extracted"><span className="path">{v.content_hash}</span></Row>
          <Row name="Caricato in Plutonio">{when(detail.created_at)}{detail.version_count > 1 && ` (${detail.version_count} versioni)`}</Row>
        </tbody>
      </table>

      <h3>Che cosa può eseguire</h3>
      {v.executable_surfaces.length === 0 ? (
        <p className="muted">Niente: questo componente è solo testo.</p>
      ) : (
        <ul className="surfaces">
          {v.executable_surfaces.map((s, i) => (
            <li key={i}>
              <strong>{label(t.surface, s.kind)}</strong>{s.event && ` all'evento ${s.event}`}
              {s.command && <span className="path block">{s.command}</span>}
              <span className="muted small">Scarica dalla rete: {tri(s.fetches_from_network)}. Versione fissata: {tri(s.pinned)}.</span>
            </li>
          ))}
        </ul>
      )}
      <p className="muted small">Plutonio non ha eseguito nulla di questo componente.</p>

      <h3>Permessi richiesti</h3>
      {v.permissions.length === 0 ? (
        <p className="muted">Nessuno dichiarato o rilevato.</p>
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

      <footer className="card-foot">
        {detail.archived_at
          ? <p className="muted">Archiviato il {when(detail.archived_at)}.</p>
          : <button type="button" className="quiet" onClick={archive}>Archivia questo componente</button>}
      </footer>
    </aside>
  );
}
