import { useCallback, useEffect, useState } from "react";
import { call } from "../api";
import { size, t, when } from "../it";
import { TaskSettings } from "./Tasks";
import type { AppStatus, Approval, Backup, BuilderRuntime, BuilderSettings, InstallEnvironment, PlanPreview, Profile, Settings, SettingsBackupEntry } from "../types";
import type { Shell } from "../App";

const PROFILES: Profile[] = ["assisted", "balanced", "controlled_autonomy"];

export function DataSettings({ shell }: { shell: Shell }) {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [status, setStatus] = useState<AppStatus | null>(null);
  const [backups, setBackups] = useState<Backup[] | null>(null);
  const [pending, setPending] = useState<{ backup: Backup; preview: PlanPreview } | null>(null);
  const [busy, setBusy] = useState(false);
  const [runtime, setRuntime] = useState<BuilderRuntime | null>(null);
  const [builder, setBuilder] = useState<BuilderSettings | null>(null);
  const [installEnv, setInstallEnv] = useState<InstallEnvironment | null>(null);
  const [settingsBackups, setSettingsBackups] = useState<SettingsBackupEntry[]>([]);
  const { fail, say } = shell;

  const load = useCallback(() => {
    call<Settings>("settings_get").then(setSettings).catch(fail);
    call<AppStatus>("app_status").then(setStatus).catch(fail);
    call<Backup[]>("backup_list").then(setBackups).catch(fail);
    call<BuilderSettings>("builder_settings_get").then(setBuilder).catch(fail);
    call<BuilderRuntime>("builder_runtime").then(setRuntime).catch(fail);
    call<InstallEnvironment>("install_environment").then(setInstallEnv).catch(fail);
    call<{ backups: SettingsBackupEntry[] }>("install_backups").then((r) => setSettingsBackups(r.backups)).catch(fail);
  }, [fail]);

  async function setBuilderSetting(args: Partial<BuilderSettings>) {
    try {
      setBuilder(await call<BuilderSettings>("builder_settings_set", args));
      say(args.consent === false ? "Consenso ritirato: d'ora in poi «Crea» non manda più nulla a Claude." : "Impostazione di «Crea» salvata.");
    } catch (e) {
      fail(e);
    }
  }
  useEffect(load, [load]);

  async function setProfile(value: Profile) {
    try {
      setSettings(await call<Settings>("settings_set", { key: "default_autonomy_profile", value }));
      say(`Ora Plutonio lavora in modo «${t.profile[value]}».`);
    } catch (e) {
      fail(e);
    }
  }

  async function createBackup() {
    setBusy(true);
    try {
      const b = await call<Backup>("backup_create");
      say(`Copia di sicurezza creata e controllata (${size(b.size)}).`);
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
      say(`Dati rimessi come erano il ${when(backup.created_at)}. Prima di farlo Plutonio ha salvato i dati di adesso in una nuova copia di sicurezza.`);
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
        <legend className="sr">Quanta autonomia ha Plutonio</legend>
        {settings && PROFILES.map((p) => (
          <label key={p} className="choice">
            <input type="radio" name="profile" checked={settings.default_autonomy_profile === p} onChange={() => setProfile(p)} />
            <span><strong>{t.profile[p]}</strong><span className="muted">{t.profileHelp[p]}</span></span>
          </label>
        ))}
      </fieldset>
      <p className="muted small">Qualunque cosa scegli, Plutonio ti chiede sempre conferma prima di ripristinare o cancellare dati.</p>
      <p className="muted small" data-testid="install-autonomy-help">
        Installazioni in Claude Code: ogni modifica parte solo quando premi un pulsante, e prima vedi un'anteprima. Alcune azioni chiedono sempre una conferma in più: la primissima installazione,
        la rimozione, il ritorno alla versione precedente, i permessi nuovi e i file modificati a mano. Con «Autonomo controllato» installare, riattivare e aggiornare un componente approvato
        partono subito; con «Bilanciato» ti chiedono conferma; con «Assistito» la chiede anche la disattivazione. Ogni progetto può essere più prudente di così («Impostazioni e dati › Progetti»).
      </p>

      <h2>«Crea» e Claude Code</h2>
      <dl className="ledger" data-testid="builder-runtime">
        <div><dt>Claude Code</dt><dd className="ledger-text">{runtime ? (runtime.found ? `Installato, versione ${runtime.version ?? "non nota"}` : "Non trovato su questo computer") : "…"}</dd></div>
        <div><dt>Accesso</dt><dd className="ledger-text">{runtime?.ready ? "Fatto con il tuo abbonamento Claude" : runtime ? "Non ancora fatto" : "…"}</dd></div>
      </dl>
      {runtime && !runtime.ready && <p className="muted">{runtime.message}</p>}
      {builder && (
        <fieldset className="choices">
          <legend className="sr">Consenso e modello di Claude</legend>
          <label className="choice">
            <input type="checkbox" checked={builder.consent} onChange={(e) => setBuilderSetting({ consent: e.target.checked })} data-testid="builder-consent" />
            <span><strong>«Crea» può mandare dati a Claude</strong><span className="muted">Manda la tua richiesta, le tue risposte e il nome e la descrizione dei componenti del catalogo che potrebbero servire. Password e chiavi vengono nascoste prima. Senza questo consenso «Crea» non parte.</span></span>
          </label>
          <label className="field">
            <span>Modello di Claude usato da «Crea»</span>
            <select value={builder.model} onChange={(e) => setBuilderSetting({ model: e.target.value as BuilderSettings["model"] })}>
              <option value="sonnet">Sonnet (consigliato)</option>
              <option value="opus">Opus (più preciso, consuma più abbonamento)</option>
              <option value="haiku">Haiku (più veloce, meno preciso)</option>
            </select>
          </label>
        </fieldset>
      )}

      <h2>Compiti</h2>
      <p className="muted small">Ogni passo di un compito è una sessione di Claude Code che non può avviare programmi né usare Internet. Valgono questi limiti: appena uno viene superato, il compito si ferma.</p>
      <TaskSettings shell={shell} />

      <h2>Installazioni in Claude Code</h2>
      <dl className="ledger" data-testid="install-environment">
        <div><dt>Cartella delle impostazioni di Claude Code</dt><dd className="ledger-text path">{installEnv ? installEnv.config_dir ?? "non trovata" : "…"}</dd></div>
        <div><dt>Cartella dei plugin di Plutonio</dt><dd className="ledger-text path">{installEnv?.marketplace_dir ?? "…"}</dd></div>
        <div><dt>Stato</dt><dd className="ledger-text">{installEnv ? (installEnv.status === "ok" ? "Pronto" : installEnv.errors[0]?.message ?? "Non ancora controllato") : "…"}</dd></div>
      </dl>
      <p className="muted small">Plutonio non modifica direttamente i file di Claude Code: usa i comandi ufficiali di Claude Code. Prima di ogni modifica salva una copia delle impostazioni che cambieranno.</p>
      {settingsBackups.length > 0 && (
        <table className="grid" data-testid="settings-backups">
          <thead><tr><th>Quando</th><th>Modifica</th><th>File</th><th>Copia</th></tr></thead>
          <tbody>
            {settingsBackups.slice(0, 20).map((b) => (
              <tr key={b.id}>
                <td>{when(b.created_at)}</td>
                <td>{t.installAction[b.action]} «{b.plugin_name}»</td>
                <td>{b.file === "user_settings" ? "Impostazioni per tutti i progetti" : "Impostazioni solo per un progetto"}</td>
                <td>{b.existed ? <span className="path">{b.path}</span> : <em className="unknown">il file non esisteva</em>}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}

      <h2>Copie di sicurezza</h2>
      <div className="bar">
        <p className="lead">Una copia di sicurezza contiene catalogo, progetti e impostazioni, e Plutonio controlla che sia leggibile.</p>
        <button type="button" onClick={createBackup} disabled={busy}>Crea ora una copia di sicurezza</button>
      </div>
      {backups && backups.length === 0 && <p className="empty">Non hai ancora copie di sicurezza. Creane una prima di fare modifiche importanti.</p>}
      {backups && backups.length > 0 && (
        <table className="grid">
          <thead><tr><th>Quando</th><th>Tipo</th><th>Dimensione</th><th>Controllo</th><th></th></tr></thead>
          <tbody>
            {backups.map((b) => (
              <tr key={b.id}>
                <td>{when(b.created_at)}</td>
                <td>{b.kind === "manual" ? "Chiesta da te" : b.label.startsWith("pre-restore") ? "Automatica, prima di un ripristino" : "Automatica, prima di un aggiornamento di Plutonio"}</td>
                <td>{size(b.size)}</td>
                <td>{b.verified ? "Controllata" : "Non controllata"}</td>
                <td><button type="button" className="quiet" onClick={() => askRestore(b)} disabled={busy}>Ripristina</button></td>
              </tr>
            ))}
          </tbody>
        </table>
      )}

      {pending && (
        <div className="dialog-back">
          <div className="dialog" role="alertdialog" aria-modal="true" aria-labelledby="restore-title">
            <h2 id="restore-title">Rimettere i dati come erano il {when(pending.backup.created_at)}?</h2>
            <p>Verranno rimessi come nella copia: {pending.preview.plan.replaces.join(", ")}.</p>
            <p>Non cambiano: {pending.preview.plan.keeps.join(", ")}.</p>
            <p>Prima di cambiare qualcosa, Plutonio salva i dati di adesso in una nuova copia di sicurezza: potrai sempre tornare indietro.</p>
            <div className="dialog-actions">
              <button type="button" className="quiet" onClick={() => setPending(null)} disabled={busy}>Annulla</button>
              <button type="button" className="danger" onClick={confirmRestore} disabled={busy}>Rimetti i dati come erano</button>
            </div>
          </div>
        </div>
      )}

      <h2>Dove sono i tuoi dati</h2>
      {status && (
        <p>
          <span className="path">{status.data_dir}</span>
          <span className="muted small block">I registri tecnici sono nella sottocartella «logs», le copie di sicurezza in «backups».</span>
        </p>
      )}
    </section>
  );
}
