// Pannello «Altri programmi» (in «Impostazioni e dati › Processi interni»): Gemini CLI e Codex sul PC, skill installate da Plutonio, cartelle da importare.
import { useCallback, useEffect, useState } from "react";
import { call } from "../api";
import { when } from "../it";
import type { RuntimeList, SkillInstallation } from "../types";
import type { Shell } from "../App";
import { RUNTIME_NAME, SkillFlow, TARGET_NAME, type SkillRequest } from "./SkillFlow";

export function Programs({ shell }: { shell: Shell }) {
  const [rt, setRt] = useState<RuntimeList | null>(null);
  const [inst, setInst] = useState<SkillInstallation[] | null>(null);
  const [flow, setFlow] = useState<SkillRequest | null>(null);
  const { fail, say } = shell;

  const load = useCallback(() => {
    call<RuntimeList>("runtime_list").then(setRt).catch(fail);
    call<{ installations: SkillInstallation[] }>("skill_installations").then((r) => setInst(r.installations)).catch(fail);
  }, [fail]);
  useEffect(load, [load]);

  async function check(i: SkillInstallation) {
    try {
      const h = await call<{ status: string }>("skill_installation_check", { installation_id: i.installation_id });
      say(h.status === "ok" ? `«${i.skill_name}» è a posto.` : `«${i.skill_name}» ha un problema: i suoi file non sono più quelli messi da Plutonio.`);
      load();
    } catch (e) {
      fail(e);
    }
  }

  return (
    <section aria-labelledby="programs-title">
      <h1 id="programs-title">Altri programmi</h1>
      <p className="lead">Le skill che hai approvato si possono usare anche in Gemini CLI e Codex. Plutonio copia la cartella della skill al posto giusto, senza avviare questi programmi e senza toccare le loro impostazioni.</p>

      {rt && (
        <table className="grid" data-testid="runtimes">
          <thead><tr><th>Programma</th><th>Su questo computer</th><th>Cartelle delle skill</th></tr></thead>
          <tbody>
            {rt.runtimes.map((r) => (
              <tr key={r.runtime} data-testid={`runtime-${r.runtime}`}>
                <td><strong>{RUNTIME_NAME[r.runtime]}</strong></td>
                <td>{r.found ? `Installato${r.version ? `, versione ${r.version}` : ", versione non nota"}` : "Non installato"}</td>
                <td>{r.skill_dirs.map((d) => <span key={d.path} className="row-sub">{d.path}{d.exists ? "" : " (non c'è ancora)"}</span>)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}

      <h2>Skill installate da Plutonio</h2>
      {inst && inst.length === 0 && <p className="empty" data-testid="skills-empty">Nessuna per ora. Apri una skill approvata nel «Catalogo» e scegli «Installa in un altro programma…».</p>}
      {inst && inst.length > 0 && (
        <table className="grid" data-testid="skill-installations">
          <thead><tr><th>Skill</th><th>Dove</th><th>Stato</th><th>Ultimo controllo</th><th></th></tr></thead>
          <tbody>
            {inst.map((i) => (
              <tr key={i.installation_id} data-testid={`skill-${i.skill_name}`}>
                <td><strong>{i.skill_name}</strong><span className="row-sub">la legge {i.readers.map((r) => RUNTIME_NAME[r] ?? r).join(" e ")}</span></td>
                <td>{TARGET_NAME[i.target] ?? i.target}<span className="row-sub">{i.dest_dir}</span></td>
                <td>{i.state === "installed" ? "Attiva" : "Disattivata"}</td>
                <td>{i.health ? <>{i.health === "ok" ? "a posto" : "problema"}<span className="row-sub">{when(i.at)}</span></> : <em className="unknown">mai</em>}</td>
                <td className="row-actions">
                  <button type="button" className="quiet" onClick={() => check(i)}>Controlla i file</button>
                  {i.state === "installed"
                    ? <button type="button" className="quiet" onClick={() => setFlow({ action: "disable", name: i.skill_name, installation_id: i.installation_id })}>Disattiva</button>
                    : <button type="button" className="quiet" onClick={() => setFlow({ action: "enable", name: i.skill_name, installation_id: i.installation_id })}>Riattiva</button>}
                  <button type="button" className="quiet" onClick={() => setFlow({ action: "remove", name: i.skill_name, installation_id: i.installation_id })}>Rimuovi</button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <p className="muted small">Questo controllo guarda solo i file. Se il programma usi davvero la skill, si vede provando il programma.</p>

      {rt && rt.skill_sources.length > 0 && (
        <>
          <h2>Skill già presenti negli altri programmi</h2>
          <ul data-testid="skill-sources">
            {rt.skill_sources.map((s) => (
              <li key={s.path}>{s.path}: {s.skills} skill (la legge {s.readers.map((r) => RUNTIME_NAME[r] ?? r).join(" e ")})</li>
            ))}
          </ul>
          <p className="muted small">Per averle nel catalogo, importa la loro cartella da «Importa» (Plutonio la legge soltanto): poi vengono verificate come tutte le altre.</p>
        </>
      )}
      {flow && <SkillFlow shell={shell} request={flow} onClose={(changed) => { setFlow(null); if (changed) load(); }} />}
    </section>
  );
}
