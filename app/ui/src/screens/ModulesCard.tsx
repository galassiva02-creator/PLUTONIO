// Scheda «Moduli» della Panoramica (blueprint 1.6.0 §5, FR-061, D-62): i moduli Avanzati, il loro peso
// nell'elenco delle skill e l'accensione per tutto Claude Code o per un solo progetto.
import { useEffect, useState } from "react";
import { call } from "../api";
import type { Shell } from "../App";
import type { ModulesPanel } from "./ui";
import { Loading, errorText } from "./ui";

const n = (x: number | null | undefined) => (x ?? 0).toLocaleString("it-IT");

export function ModulesCard({ shell }: { shell: Shell }) {
  const [p, setP] = useState<ModulesPanel | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [pick, setPick] = useState<Record<string, string>>({});
  const [progs, setProgs] = useState<Record<string, string>>({});

  const load = () =>
    call<ModulesPanel>("setup_modules_status", {})
      .then((r) => { setP(r); setErr(null); })
      .catch((e) => setErr(errorText(e)));
  // 1.6.3 (D-65 V-4): programmi del modulo installati solo a richiesta (Whisper), con l'installatore dei programmi.
  const loadProgs = () =>
    call<{ programs: { expected_id: string; state: string }[] }>("install_program_list")
      .then((r) => setProgs(Object.fromEntries(r.programs.map((x) => [x.expected_id, x.state]))))
      .catch(() => setProgs({}));
  useEffect(() => {
    void load();
    void loadProgs();
  }, []);
  if (!p) return <Loading what="i moduli" error={err} retry={() => { setErr(null); void load(); }} testId="modules-loading" />;

  const set = async (module: string, enabled: boolean, project_id: string | null, done: string) => {
    // Subito sullo schermo per l'interruttore generale, poi lo stato vero dal core.
    if (project_id === null) setP({ ...p, modules: p.modules.map((m) => (m.id === module ? { ...m, on_user: enabled } : m)) });
    setBusy(module);
    try {
      await call("setup_modules_set", { module, enabled, project_id });
      await load();
      shell.say(done);
    } catch (e) {
      await load();
      shell.fail(e);
    } finally {
      setBusy(null);
    }
  };

  // 1.6.1 (D-63): plugin altrui già installati e connettore del modulo, solo nel progetto dove il modulo è acceso.
  const extra = async (module: string, kind: "plugin" | "connector", name: string, enabled: boolean, project_id: string, done: string) => {
    setBusy(module);
    try {
      await call("setup_modules_extra", { module, kind, name, enabled, project_id });
      await load();
      shell.say(done);
    } catch (e) {
      await load();
      shell.fail(e);
    } finally {
      setBusy(null);
    }
  };

  const installProgram = async (module: string, id: string, label: string) => {
    setBusy(module);
    try {
      for (let i = 0; i < 400; i++) {
        const r = await call<{ state: string; message?: string; reason?: string; requires?: string }>("install_program_install", { expected_id: id });
        if (r.state === "running" || r.state === "busy") {
          await new Promise((ok) => setTimeout(ok, 3000));
          continue;
        }
        await loadProgs();
        if (r.state === "installed" || r.state === "present") shell.say(`${label} è pronto sul computer.`);
        else if (r.state === "waiting" && r.requires) shell.say(`${label} aspetta prima ${r.requires}: premi «Ripara» nella Panoramica, poi riprova.`);
        else shell.say(r.message ?? `${label} non installato (${r.state}).`);
        return;
      }
    } catch (e) {
      shell.fail(e);
    } finally {
      setBusy(null);
    }
  };

  return (
    <article className={`tile modules-card health-${p.space_red ? "warning" : "working"}`} data-testid="modules-card">
      <header className="card-head">
        <h3>Moduli</h3>
        <span className={`badge badge-${p.space_red ? "warning" : "working"}`} data-testid="modules-space">
          {p.space_chars == null ? "Spazio non misurato" : `Elenco skill: ${n(p.space_chars)} caratteri`}
        </span>
      </header>
      <p className="card-summary">
        Un modulo aggiunge a Claude Code uno specialista e i suoi testi per un tipo di lavoro. Si accende per tutto Claude Code o solo in un progetto. {p.advice}
      </p>
      <ul className="plain" data-testid="modules-list">
        {p.modules.map((m) => (
          <li key={m.id} data-testid={`module-${m.id}`}>
            <strong>{m.label}</strong> <span className="muted small">{m.summary}</span>
            {!m.available ? (
              <span className="muted small"> Arriva con la versione {m.release}.</span>
            ) : (
              <div className="module-body">
                {m.doubles_on && m.doubles_on.length > 0 && (
                  <span className="small" data-testid="module-doubles">
                    Il plugin {m.doubles_on.map((d) => `«${d}»`).join(", ")} di claude.ai fa le stesse cose: spegnilo su claude.ai per non avere doppioni.{" "}
                  </span>
                )}
                <span className="muted small" data-testid="module-weight">
                  Aggiunge circa {n(m.listing_chars)} caratteri all'elenco delle skill.
                  {m.missing && m.missing.length > 0 ? ` Testi non ancora nel catalogo: ${m.missing.length}.` : ""}
                </span>
                <label>
                  <input
                    type="checkbox"
                    checked={m.on_user}
                    disabled={busy !== null}
                    onChange={(e) => set(m.id, e.target.checked, null, e.target.checked ? `«${m.label}» acceso per tutto Claude Code: vale dalla prossima sessione.` : `«${m.label}» spento per tutto Claude Code.`)}
                    data-testid="module-user"
                  />{" "}
                  Acceso per tutto Claude Code
                </label>
                {m.on_projects.length > 0 && (
                  <ul className="plain small" data-testid="module-projects">
                    {m.on_projects.map((x) => {
                      const pid = p.projects.find((q) => q.root === x.root)?.id;
                      return (
                        <li key={x.root} data-testid="module-project-row">
                          Acceso in «{x.name}»{" "}
                          <button className="btn" disabled={busy !== null || !pid} onClick={() => {
                            if (pid) void set(m.id, false, pid, `«${m.label}» spento in «${x.name}».`);
                          }}>Spegni</button>
                          {pid && m.per_project.map((f) => {
                            const on = x.plugins.includes(f.plugin);
                            return (
                              <button key={f.plugin} className="btn" disabled={busy !== null} data-testid={`module-extra-${f.plugin}`}
                                title={f.install ? "La prima volta Plutonio lo installa spento per tutto Claude Code (ha piccoli programmi Python, senza rete) e lo accende solo qui." : "Se è acceso per tutto Claude Code, Plutonio prima lo spegne per tutti, poi lo accende solo qui."}
                                onClick={() => void extra(m.id, "plugin", f.plugin, !on, pid, on ? `${f.plugin} spento in «${x.name}».` : `${f.plugin} acceso solo in «${x.name}»: vale dalla prossima sessione aperta in quella cartella.`)}>
                                {on ? `Spegni ${f.plugin} qui` : `Accendi ${f.plugin} qui`}
                              </button>
                            );
                          })}
                          {pid && m.connectors.map((c) => {
                            const on = x.connectors.includes(c.name);
                            const what = c.name === "playwright" ? "il browser" : c.name.charAt(0).toUpperCase() + c.name.slice(1);
                            return (
                              <button key={c.name} className="btn" disabled={busy !== null} data-testid={`module-extra-${c.name}`} title={c.label}
                                onClick={() => void extra(m.id, "connector", c.name, !on, pid, on ? `${what.charAt(0).toUpperCase() + what.slice(1)} scollegato da «${x.name}».` : `${what.charAt(0).toUpperCase() + what.slice(1)} collegato solo in «${x.name}»: vale dalla prossima sessione aperta in quella cartella.`)}>
                                {on ? `Scollega ${what} qui` : `Collega ${what} qui`}
                              </button>
                            );
                          })}
                        </li>
                      );
                    })}
                  </ul>
                )}
                {p.projects.length > 0 ? (
                  <span className="actions">
                    <select value={pick[m.id] ?? ""} onChange={(e) => setPick({ ...pick, [m.id]: e.target.value })} disabled={busy !== null} data-testid="module-project-pick">
                      <option value="">Scegli un progetto…</option>
                      {p.projects.map((q) => (
                        <option key={q.id} value={q.id}>{q.name}</option>
                      ))}
                    </select>{" "}
                    <button
                      className="btn"
                      disabled={busy !== null || !pick[m.id]}
                      onClick={() => {
                        const q = p.projects.find((x) => x.id === pick[m.id]);
                        void set(m.id, true, pick[m.id], `«${m.label}» acceso solo in «${q?.name ?? ""}»: vale dalla prossima sessione aperta in quella cartella.`);
                      }}
                      data-testid="module-project-on"
                    >Accendi in questo progetto</button>
                  </span>
                ) : (
                  <span className="muted small"> Per accenderlo in un solo progetto, aggiungi prima il progetto con la sua cartella.</span>
                )}
                {(m.programs ?? []).map((g) => {
                  const st = progs[g.id];
                  const ready = st === "installed" || st === "present";
                  return (
                    <span key={g.id} className="small" data-testid={`module-program-${g.id.split("/").pop()}`}>
                      {" "}{ready ? `${g.label} è sul computer.` : `${g.label} non è ancora sul computer (scarica alcuni GB).`}{" "}
                      {!ready && (
                        <button className="btn" disabled={busy !== null} onClick={() => void installProgram(m.id, g.id, g.label)}>Installa {g.label}</button>
                      )}
                    </span>
                  );
                })}
                {(m.per_project.length > 0 || m.whole.length > 0) && (
                  <span className="muted small">
                    {" "}Insieme al modulo, a richiesta: {[...m.whole, ...m.per_project].map((x) => x.id.split("/").pop()).join(", ")}.
                  </span>
                )}
                {m.connectors.length > 0 && (
                  <span className="muted small" data-testid="module-connectors">
                    {" "}Connettori solo nel progetto: {m.connectors.map((c) => c.label).join(", ")}.
                  </span>
                )}
              </div>
            )}
          </li>
        ))}
      </ul>
    </article>
  );
}
