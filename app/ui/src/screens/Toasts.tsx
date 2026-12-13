// Notifiche uniche (1.8.0, FR-085): in basso a destra, una per operazione, quattro stati riconoscibili.
// Gli errori hanno «Vedi i dettagli», che apre la Diagnostica con il codice e i dettagli tecnici.
import { dismiss, useOps, type OpState } from "../ops";
import { Icon, type IconName } from "./ui";

const LOOK: Record<OpState, { icon: IconName; word: string }> = {
  running: { icon: "refresh", word: "In corso" },
  done: { icon: "check", word: "Completata" },
  failed: { icon: "x", word: "Non riuscita" },
  cancelled: { icon: "dot", word: "Annullata" },
  blocked: { icon: "alert", word: "Non avviata" },
};

export function Toasts() {
  const { toasts } = useOps();
  if (!toasts.length) return null;
  return (
    <div className="toasts" data-testid="toasts">
      {toasts.map((t) => {
        const look = LOOK[t.state];
        const alert = t.state === "failed" || t.state === "blocked";
        return (
          <div
            key={t.id}
            className={`toast toast-${t.state}${t.page ? " notice" : ""}${t.page ? (alert ? " notice-error" : " notice-ok") : ""}`}
            role={alert ? "alert" : "status"}
            data-testid={`toast-${t.state}`}
          >
            <span className={`toast-icon${t.state === "running" ? " spin" : ""}`} aria-hidden="true"><Icon name={look.icon} size={15} /></span>
            <div className="toast-body">
              {t.label && <strong className="toast-title">{t.label} <span className="toast-state">· {look.word}</span></strong>}
              <span className="toast-text" title={t.text.length > 180 ? t.text : undefined}>{t.text}</span>
              {t.progress && t.state === "running" && <span className="toast-progress" aria-live="polite">{t.progress}</span>}
              {t.error && (
                <details className="toast-details">
                  <summary>Vedi i dettagli</summary>
                  {t.text.length > 180 && <p className="small">{t.text}</p>}
                  <code>{t.error.code}</code>
                  {Object.keys(t.error.details ?? {}).length > 0 && <pre>{JSON.stringify(t.error.details, null, 2)}</pre>}
                  <span className="muted small">Tutti gli errori restano in Impostazioni › Diagnostica.</span>
                </details>
              )}
            </div>
            {t.state !== "running" && (
              <button type="button" className="toast-close quiet" onClick={() => dismiss(t.id)} aria-label="Chiudi la notifica">Chiudi</button>
            )}
          </div>
        );
      })}
    </div>
  );
}
