// Schermata «Installati»: che cosa ha messo Plutonio in Claude Code, e che cosa c'è d'altro (controllo e rimozione col sì, tappa 9.10).
import { useCallback, useEffect, useRef, useState } from "react";
import { call } from "../api";
import { t, when } from "../it";
import type { InstallEnvironment, InstallHealth, InstallList, InstalledItem } from "../types";
import type { Shell } from "../App";
import { InstallFlow, type InstallRequest } from "./InstallFlow";
import { Icon, SearchBox, useSearch } from "./ui";

export function Installed({ shell }: { shell: Shell }) {
  const [list, setList] = useState<InstallList | null>(null);
  const [env, setEnv] = useState<InstallEnvironment | null>(null);
  const [flow, setFlow] = useState<InstallRequest | null>(null);
  const [checking, setChecking] = useState<string | null>(null);
  // Tabella stabile (1.4.0, correzione dal PC): l'ordine resta quello del primo caricamento e una riga tolta
  // resta al suo posto, in grigio con «Tolto», finché non si cambia schermata. Così il pulsante sotto il mouse
  // non passa alla riga dopo.
  const order = useRef(new Map<string, number>());
  const [gone, setGone] = useState<InstalledItem[]>([]);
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
      say(h.status === "ok" ? `«${item.plugin_name}» è a posto.` : h.status === "not_verified" ? "Non ho potuto controllare: Claude Code non è stato trovato su questo computer." : `«${item.plugin_name}» ha un problema: leggi i dettagli nella sua riga.`);
      load();
    } catch (e) {
      fail(e);
    } finally {
      setChecking(null);
    }
  }

  const act = (item: InstalledItem, action: InstallRequest["action"], package_id?: string) => {
    setFlow({ action, name: item.plugin_name, installation_id: item.installation_id, package_id });
    flowItem.current = { item, action };
  };
  const flowItem = useRef<{ item: InstalledItem; action: InstallRequest["action"] } | null>(null);
  const rows: { item: InstalledItem; removed: boolean }[] = (() => {
    const live = list?.installed ?? [];
    const key = (i: InstalledItem) => i.plugin_name;
    for (const i of live) if (!order.current.has(key(i))) order.current.set(key(i), order.current.size);
    const all = [...live.map((item) => ({ item, removed: false })), ...gone.filter((g) => !live.some((i) => key(i) === key(g))).map((item) => ({ item, removed: true }))];
    return all.sort((a, b) => (order.current.get(key(a.item)) ?? 1e9) - (order.current.get(key(b.item)) ?? 1e9));
  })();
  const others = list?.inventory.data.plugins?.filter((p) => !p.managed_by_plutonio) ?? [];
  const loose = list?.inventory.data.loose_skills ?? [];
  const search = useSearch(rows, (r) => `${r.item.plugin_name} ${r.item.scope ?? ""}`);
  type Other = { kind: "Plugin" | "Skill"; key: string; name: string; sub: string };
  const otherItems: Other[] = [
    ...others.map((p) => ({ kind: "Plugin" as const, key: `${p.id}:${p.scope}:${p.project_path ?? ""}`, name: p.id, sub: `versione ${p.version}, ${p.enabled ? "attivo" : "disattivato"}, ${p.scope === "user" ? "tutti i progetti" : p.project_path ?? "un solo progetto"}` })),
    ...loose.map((sk) => ({ kind: "Skill" as const, key: `${sk.where}:${sk.name}`, name: sk.name, sub: sk.where === "user" ? "nella cartella di Claude Code, per tutti i progetti" : sk.where })),
  ];
  const otherSearch = useSearch(otherItems, (o) => `${o.kind} ${o.name} ${o.sub}`);

  return (
    <section aria-labelledby="installed-title">
      <h1 id="installed-title">Installati</h1>
      <p className="lead">Qui vedi che cosa Plutonio ha installato nel tuo Claude Code. Prima di ogni modifica vedi un'anteprima, e ogni modifica si può annullare.</p>

      {env && env.status !== "ok" && (
        <p className="verdict verdict-bad" data-testid="install-env-problem">
          {env.errors[0]?.message ?? "Plutonio non riesce a leggere lo stato di Claude Code."}
        </p>
      )}

      {list && rows.length === 0 && (
        <p className="empty" data-testid="installed-empty">Non hai ancora installato nulla. Puoi installare un plugin creato con «Crea e importa» oppure un componente approvato dal «Catalogo».</p>
      )}
      {list && search.enabled && <SearchBox value={search.q} onChange={search.setQ} total={rows.length} shown={search.shown.length} placeholder="Cerca tra gli installati" testId="installed-search" />}
      {list && rows.length > 0 && (
        <table className="grid" data-testid="installed-table">
          <thead><tr><th>Plugin</th><th>Dove</th><th>Versione</th><th>Stato</th><th>Ultimo controllo</th><th></th></tr></thead>
          <tbody>
            {search.shown.map(({ item: i, removed }) => removed ? (
              <tr key={`tolto-${i.installation_id}`} className="row-gone" data-testid={`installed-${i.plugin_name}`}>
                <td><strong>{i.plugin_name}</strong><span className="row-sub">tolto da Claude Code</span></td>
                <td>{i.scope === "user" ? "Tutti i progetti" : `Solo nel progetto «${i.project_name ?? "?"}»`}</td>
                <td>{i.version}</td>
                <td><span className="verdict-mark">Tolto</span></td>
                <td></td>
                <td></td>
              </tr>
            ) : (
              <tr key={i.installation_id} data-testid={`installed-${i.plugin_name}`}>
                <td><strong>{i.plugin_name}</strong><span className="row-sub">{i.source === "generated_package" ? "creato con Plutonio" : "dal catalogo"}</span></td>
                <td>{i.scope === "user" ? "Tutti i progetti" : `Solo nel progetto «${i.project_name ?? "?"}»`}</td>
                <td>{i.version}</td>
                <td><span className={`verdict-mark ${i.state === "installed" ? "check-ok" : ""}`}>{t.installState[i.state]}</span></td>
                <td>
                  {i.health
                    ? <><span className={`verdict-mark check-${i.health.status === "ok" ? "ok" : "failed"}`}>{i.health.status === "ok" ? "a posto" : i.health.status === "not_verified" ? "non verificato" : "problema"}</span>
                        <span className="row-sub">{when(i.health.checked_at)}{i.health.status === "failed" && `: ${i.health.checks.filter((c) => !c.ok).map((c) => c.detail).join("; ")}`}</span></>
                    : <em className="unknown">mai</em>}
                </td>
                <td className="row-actions">
                  <button type="button" className="quiet" onClick={() => check(i)} disabled={checking !== null}>{checking === i.installation_id ? "Sto controllando…" : "Controlla che funzioni"}</button>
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
      <p className="muted small">Cose installate da te o da altri programmi. Con «Controlla Claude Code» Plutonio le legge e le verifica senza cambiarle; le toglie solo se tu dici di sì, e si possono sempre rimettere.</p>
      <ExistingPanel shell={shell} />
      {list && list.inventory.status !== "ok" && <p className="muted" data-testid="inventory-unverified">Non riesco a leggere l'elenco: {list.inventory.errors[0]?.message ?? "motivo non noto"}</p>}
      {list && list.inventory.status === "ok" && others.length === 0 && loose.length === 0 && <p className="muted">Nient'altro.</p>}
      {otherItems.length > 0 && (
        <details className="listbox" open={otherItems.length <= 12} data-testid="inventory-others-box">
          <summary><span>Plugin e skill di altri <span className="count">· {otherItems.length}</span></span><Icon name="chevron" size={18} /></summary>
          <div className="listbox-body">
            {otherSearch.enabled && <SearchBox value={otherSearch.q} onChange={otherSearch.setQ} total={otherItems.length} shown={otherSearch.shown.length} placeholder="Cerca per nome" testId="inventory-search" />}
            <ul className="files" data-testid="inventory-others">
              {otherSearch.shown.map((o) => <li key={o.key}><strong>{o.kind}</strong> {o.name}<span className="row-sub">{o.sub}</span></li>)}
            </ul>
          </div>
        </details>
      )}

      <p className="muted small">Resti di versioni vecchie e pulizia in blocco: <button type="button" className="link" onClick={() => shell.go("cleanup")}>apri la Pulizia</button>.</p>

      {flow && <InstallFlow shell={shell} request={flow} onClose={(changed) => {
        setFlow(null);
        if (changed && flowItem.current?.action === "remove") setGone((g) => [...g, flowItem.current!.item]);
        if (changed) load();
      }} />}
    </section>
  );
}

interface Existing {
  id: string; kind: "plugin" | "skill" | "connector"; name: string; scope: string; location: string | null; detail: { status?: string; version?: string };
  present: boolean; verdict: string; verdict_note: string | null; proposal: string; state: string;
}
const KIND: Record<string, string> = { plugin: "Plugin", skill: "Skill", connector: "Connettore" };
const VERDICT: Record<string, string> = { ok: "verifica superata", warning: "con avvisi", blocked: "bloccato dalla verifica", not_verifiable: "non verificabile", unknown: "non ancora verificato" };
const PROPOSAL: Record<string, string> = { keep: "Tenere", keep_warn: "Tenere, con attenzione", remove: "Consiglio di toglierlo", view_only: "Solo da vedere: non è installato per te ma per l'organizzazione o un progetto" };

/** Ciò che c'era già in Claude Code (D-39): controllo in sola lettura, proposta per voce, rimozione col sì e «Rimetti com'era». */
function ExistingPanel({ shell }: { shell: Shell }) {
  const { fail, say } = shell;
  const [items, setItems] = useState<Existing[]>([]);
  const [running, setRunning] = useState(false);
  const [asking, setAsking] = useState<{ item: Existing; consequence: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const load = useCallback(() => {
    call<{ items: Existing[] }>("install_existing_list").then((r) => setItems(r.items)).catch(fail);
  }, [fail]);
  useEffect(load, [load]);

  async function check() {
    setRunning(true);
    try {
      let s = await call<{ done: boolean; items: Existing[] }>("setup_existing_check");
      while (!s.done) {
        await new Promise((r) => setTimeout(r, 500));
        s = await call<{ done: boolean; items: Existing[] }>("setup_existing_tick");
      }
      setItems(s.items);
      say(`Controllo finito: ${s.items.filter((i) => i.present).length} voci trovate in Claude Code.`);
    } catch (e) {
      fail(e);
    } finally {
      setRunning(false);
    }
  }
  async function ask(item: Existing) {
    try {
      const p = await call<{ consequence: string; allowed: boolean }>("install_existing_preview", { id: item.id });
      if (p.allowed) setAsking({ item, consequence: p.consequence });
    } catch (e) {
      fail(e);
    }
  }
  async function act(item: Existing, what: "remove" | "restore") {
    setBusy(true);
    try {
      const r = what === "remove"
        ? await call<{ removed: boolean; detail?: string; claude_ok: boolean }>("install_existing_remove", { id: item.id, confirmed: true })
        : await call<{ restored: boolean; detail?: string }>("install_existing_restore", { id: item.id });
      const ok = "removed" in r ? r.removed : (r as { restored: boolean }).restored;
      say(ok ? (what === "remove" ? `«${item.name}» tolto da Claude Code. Puoi rimetterlo quando vuoi.` : `«${item.name}» rimesso com'era.`) : `Non ci sono riuscito: ${r.detail ?? "motivo non noto"}.`);
      setAsking(null);
      load();
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div data-testid="existing-panel">
      <p><button type="button" onClick={check} disabled={running}>{running ? "Sto controllando…" : "Controlla Claude Code"}</button></p>
      {items.length > 0 && (
        <table className="grid" data-testid="existing-table">
          <thead><tr><th>Che cosa</th><th>Verifica</th><th>Proposta</th><th></th></tr></thead>
          <tbody>
            {items.map((i) => (
              <tr key={i.id} data-testid={`existing-${i.name}`}>
                <td><strong>{KIND[i.kind]}</strong> {i.name}<span className="row-sub">{i.state === "removed" ? "tolto da te con Plutonio" : !i.present ? "non c'è più" : i.location ?? ""}</span></td>
                <td>{VERDICT[i.verdict] ?? i.verdict}{i.verdict_note && <span className="row-sub">{i.verdict_note}</span>}</td>
                <td>{i.state === "removed" ? "—" : PROPOSAL[i.proposal] ?? i.proposal}</td>
                <td>
                  {i.state === "removed" && <button type="button" className="quiet" onClick={() => act(i, "restore")} disabled={busy}>Rimetti com'era</button>}
                  {i.state !== "removed" && i.present && i.scope === "user" && (
                    asking?.item.id === i.id ? (
                      <span>
                        <span className="row-sub">{asking.consequence}</span>
                        <button type="button" className="danger" onClick={() => act(i, "remove")} disabled={busy}>Sì, toglilo</button>{" "}
                        <button type="button" className="quiet" onClick={() => setAsking(null)}>Annulla</button>
                      </span>
                    ) : (
                      <button type="button" className="quiet" onClick={() => ask(i)}>Togli da Claude Code</button>
                    )
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}
