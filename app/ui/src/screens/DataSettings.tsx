import { useCallback, useEffect, useState } from "react";
import { call } from "../api";
import { size, t, when } from "../it";
import type { AppStatus, Approval, Backup, PlanPreview, Profile, Settings } from "../types";
import type { Shell } from "../App";

const PROFILES: Profile[] = ["assisted", "balanced", "controlled_autonomy"];

export function DataSettings({ shell }: { shell: Shell }) {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [status, setStatus] = useState<AppStatus | null>(null);
  const [backups, setBackups] = useState<Backup[] | null>(null);
  const [pending, setPending] = useState<{ backup: Backup; preview: PlanPreview } | null>(null);
  const [busy, setBusy] = useState(false);
  const { fail, say } = shell;

  const load = useCallback(() => {
    call<Settings>("settings_get").then(setSettings).catch(fail);
    call<AppStatus>("app_status").then(setStatus).catch(fail);
    call<Backup[]>("backup_list").then(setBackups).catch(fail);
  }, [fail]);
  useEffect(load, [load]);

  async function setProfile(value: Profile) {
    try {
      setSettings(await call<Settings>("settings_set", { key: "default_autonomy_profile", value }));
      say(`Autonomia generale: ${t.profile[value]}.`);
    } catch (e) {
      fail(e);
    }
  }

  async function createBackup() {
    setBusy(true);
    try {
      const b = await call<Backup>("backup_create");
      say(`Backup creato e verificato (${size(b.size)}).`);
      load();
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  }

  async function askRestore(backup: Backup) {
    try {
      const preview = await call<PlanPreview>("approval_request", { subject_type: "backup", subject_id: backup.id });
      setPending({ backup, preview });
    } catch (e) {
      fail(e);
    }
  }

  async function confirmRestore() {
    if (!pending) return;
    setBusy(true);
    try {
      const { backup, preview } = pending;
      const approval = await call<Approval>("approval_decide", {
        subject_type: "backup", subject_id: backup.id, plan_hash: preview.plan_hash, decision: "approved",
      });
      await call("backup_restore", { id: backup.id, approval_id: approval.id });
      say(`Backup del ${when(backup.created_at)} ripristinato. Lo stato di prima è stato salvato in un backup automatico.`);
      setPending(null);
      load();
    } catch (e) {
      fail(e);
      setPending(null);
    } finally {
      setBusy(false);
    }
  }

  return (
    <section aria-labelledby="data-title">
      <h1 id="data-title">Impostazioni e dati</h1>

      <h2>Quanta autonomia ha Plutonio</h2>
      <fieldset className="choices">
        <legend className="sr">Autonomia generale</legend>
        {settings && PROFILES.map((p) => (
          <label key={p} className="choice">
            <input type="radio" name="profile" checked={settings.default_autonomy_profile === p} onChange={() => setProfile(p)} />
            <span><strong>{t.profile[p]}</strong><span className="muted">{t.profileHelp[p]}</span></span>
          </label>
        ))}
      </fieldset>
      <p className="muted small">Ripristinare o cancellare dati richiede sempre la tua conferma, con qualunque scelta.</p>

      <h2>Backup</h2>
      <div className="bar">
        <p className="lead">Un backup è una copia verificata di catalogo, progetti e impostazioni.</p>
        <button type="button" onClick={createBackup} disabled={busy}>Crea un backup ora</button>
      </div>
      {backups && backups.length === 0 && <p className="empty">Non c'è ancora nessun backup. Creane uno prima di fare modifiche importanti.</p>}
      {backups && backups.length > 0 && (
        <table className="grid">
          <thead><tr><th>Quando</th><th>Tipo</th><th>Dimensione</th><th>Verifica</th><th></th></tr></thead>
          <tbody>
            {backups.map((b) => (
              <tr key={b.id}>
                <td>{when(b.created_at)}</td>
                <td>{b.kind === "manual" ? "Chiesto da te" : b.label.startsWith("pre-restore") ? "Automatico, prima di un ripristino" : "Automatico, prima di un aggiornamento dei dati"}</td>
                <td>{size(b.size)}</td>
                <td>{b.verified ? "Verificato" : "Non verificato"}</td>
                <td><button type="button" className="quiet" onClick={() => askRestore(b)} disabled={busy}>Ripristina</button></td>
              </tr>
            ))}
          </tbody>
        </table>
      )}

      {pending && (
        <div className="dialog-back">
          <div className="dialog" role="alertdialog" aria-modal="true" aria-labelledby="restore-title">
            <h2 id="restore-title">Ripristinare il backup del {when(pending.backup.created_at)}?</h2>
            <p>Verranno sostituiti con quelli del backup: {pending.preview.plan.replaces.join(", ")}.</p>
            <p>Restano come sono: {pending.preview.plan.keeps.join(", ")}.</p>
            <p>Prima di sostituire qualcosa Plutonio salva lo stato attuale in un backup automatico, così puoi tornare indietro.</p>
            <div className="dialog-actions">
              <button type="button" className="quiet" onClick={() => setPending(null)} disabled={busy}>Annulla</button>
              <button type="button" className="danger" onClick={confirmRestore} disabled={busy}>Ripristina questo backup</button>
            </div>
          </div>
        </div>
      )}

      <h2>Dove sono i dati</h2>
      {status && (
        <p>
          <span className="path">{status.data_dir}</span>
          <span className="muted small block">I log tecnici sono nella sottocartella logs, i backup in backups.</span>
        </p>
      )}
    </section>
  );
}
