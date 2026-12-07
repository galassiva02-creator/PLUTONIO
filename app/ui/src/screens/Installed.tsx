// Schermata «Installati»: che cosa ha messo Plutonio in Claude Code, e che cosa c'è d'altro (solo lettura).
import { useCallback, useEffect, useState } from "react";
import { call } from "../api";
import { t, when } from "../it";
import type { InstallEnvironment, InstallHealth, InstallList, InstalledItem } from "../types";
import type { Shell } from "../App";
import { InstallFlow, type InstallRequest } from "./InstallFlow";

export function Installed({ shell }: { shell: Shell }) {
  const [list, setList] = useState<InstallList | null>(null);
  const [env, setEnv] = useState<InstallEnvironment | null>(null);
  const [flow, setFlow] = useState<InstallRequest | null>(null);
  const [checking, setChecking] = useState<string | null>(null);
  const { fail, say } = shell;

  const load = useCallback(() => {
    call<InstallList>("install_list").then(setList).catch(fail);
    call<InstallEnvironment>("install_environment").then(setEnv).catch(fail);
  }, [fail]);
  useEffect(load, [load]);

  async function check(item: InstalledItem) {
    setChecking(item.installation_id);
    try {
      const h = await call<InstallHealth>("install_check", { installation_id: item.installation_id });
      say(h.status === "ok" ? `«${item.plugin_name}» è a posto.` : h.status === "not_verified" ? "Controllo non fatto: Claude Code non è stato trovato." : `«${item.plugin_name}» ha un problema: guarda la riga.`);
      load();
    } catch (e) {
      fail(e);
    } finally {
      setChecking(null);
    }
  }

  const act = (item: InstalledItem, action: InstallRequest["action"], package_id?: string) =>
    setFlow({ action, name: item.plugin_name, installation_id: item.installation_id, package_id });
  const others = list?.inventory.data.plugins?.filter((p) => !p.managed_by_plutonio) ?? [];
  const loose = list?.inventory.data.loose_skills ?? [];

  return (
    <section aria-labelledby="installed-title">
      <h1 id="installed-title">Installati</h1>
      <p className="lead">Che cosa Plutonio ha installato nel tuo Claude Code. Ogni operazione mostra prima un'anteprima e si può annullare.</p>

      {env && env.status !== "ok" && (
        <p className="verdict verdict-bad" data-testid="install-env-problem">
          {env.errors[0]?.message ?? "Plutonio non riesce a leggere lo stato di Claude Code."}
        </p>
      )}

      {list && list.installed.length === 0 && (
        <p className="empty" data-testid="installed-empty">Non hai ancora installato nulla. Puoi installare un plugin creato in «Crea» o un componente approvato dal «Catalogo».</p>
      )}
      {list && list.installed.length > 0 && (
        <table className="grid" data-testid="installed-table">
          <thead><tr><th>Plugin</th><th>Dove</th><th>Versione</th><th>Stato</th><th>Ultimo controllo</th><th></th></tr></thead>
          <tbody>
            {list.installed.map((i) => (
              <tr key={i.installation_id} data-testid={`installed-${i.plugin_name}`}>
                <td><strong>{i.plugin_name}</strong><span className="row-sub">{i.source === "generated_package" ? "creato con Plutonio" : "dal catalogo"}</span></td>
                <td>{i.scope === "user" ? "Tutto Claude Code" : `Progetto «${i.project_name ?? "?"}»`}</td>
                <td>{i.version}</td>
                <td><span className={`verdict-mark ${i.state === "installed" ? "check-ok" : ""}`}>{t.installState[i.state]}</span></td>
                <td>
                  {i.health
                    ? <><span className={`verdict-mark check-${i.health.status === "ok" ? "ok" : "failed"}`}>{i.health.status === "ok" ? "a posto" : i.health.status === "not_verified" ? "non verificato" : "problema"}</span>
                        <span className="row-sub">{when(i.health.checked_at)}{i.health.status === "failed" && `: ${i.health.checks.filter((c) => !c.ok).map((c) => c.detail).join("; ")}`}</span></>
                    : <em className="unknown">mai</em>}
                </td>
                <td className="row-actions">
                  <button type="button" className="quiet" onClick={() => check(i)} disabled={checking !== null}>{checking === i.installation_id ? "Controllo…" : "Controlla"}</button>
                  {i.state === "installed"
                    ? <button type="button" className="quiet" onClick={() => act(i, "disable")}>Disattiva</button>
                    : <button type="button" className="quiet" onClick={() => act(i, "enable")}>Riattiva</button>}
                  {i.update && <button type="button" onClick={() => act(i, "update", i.update!.package_id)}>Aggiorna alla {i.update.version}</button>}
                  {i.can_rollback && <button type="button" className="quiet" onClick={() => act(i, "rollback_version")}>Torna alla versione precedente</button>}
                  <button type="button" className="quiet" onClick={() => act(i, "remove")}>Rimuovi</button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}

      <h2>Altro in Claude Code</h2>
      <p className="muted small">Installato da te o da altri strumenti: Plutonio lo mostra soltanto, non lo tocca. Provenienza: non nota.</p>
      {list && list.inventory.status !== "ok" && <p className="muted" data-testid="inventory-unverified">Elenco non disponibile: {list.inventory.errors[0]?.message ?? "non verificato"}</p>}
      {list && list.inventory.status === "ok" && others.length === 0 && loose.length === 0 && <p className="muted">Nient'altro.</p>}
      {(others.length > 0 || loose.length > 0) && (
        <ul className="files" data-testid="inventory-others">
          {others.map((p) => <li key={`${p.id}:${p.scope}:${p.project_path ?? ""}`}><strong>Plugin</strong> {p.id}<span className="row-sub">versione {p.version}, {p.enabled ? "attivo" : "disattivato"}, {p.scope === "user" ? "tutto Claude Code" : p.project_path ?? p.scope}</span></li>)}
          {loose.map((s) => <li key={`${s.where}:${s.name}`}><strong>Skill</strong> {s.name}<span className="row-sub">{s.where === "user" ? "nella tua cartella di Claude Code" : s.where}</span></li>)}
        </ul>
      )}

      {flow && <InstallFlow shell={shell} request={flow} onClose={(changed) => { setFlow(null); if (changed) load(); }} />}
    </section>
  );
}
