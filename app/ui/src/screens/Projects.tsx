import { useCallback, useEffect, useState } from "react";
import { call } from "../api";
import { t, when } from "../it";
import type { Profile, Project, Settings } from "../types";
import type { Shell } from "../App";

const PROFILES: Profile[] = ["assisted", "balanced", "controlled_autonomy"];

export function Projects({ shell }: { shell: Shell }) {
  const [items, setItems] = useState<Project[] | null>(null);
  const [general, setGeneral] = useState<Profile>("controlled_autonomy");
  const [name, setName] = useState("");
  const [folder, setFolder] = useState("");
  const [profile, setProfile] = useState("");
  const [editing, setEditing] = useState<string | null>(null);
  const [draft, setDraft] = useState("");
  const { fail, say } = shell;

  const load = useCallback(() => {
    call<Project[]>("project_list").then(setItems).catch(fail);
    call<Settings>("settings_get").then((s) => setGeneral(s.default_autonomy_profile)).catch(fail);
  }, [fail]);
  useEffect(load, [load]);

  async function create(e: React.FormEvent) {
    e.preventDefault();
    try {
      const p = await call<Project>("project_create", {
        name, root_path: folder.trim() || null, autonomy_profile: profile || null,
      });
      say(`Progetto «${p.name}» creato.`);
      setName(""); setFolder(""); setProfile("");
      load();
    } catch (err) {
      fail(err);
    }
  }

  async function rename(id: string) {
    try {
      await call("project_update", { id, name: draft });
      say("Progetto modificato.");
      setEditing(null);
      load();
    } catch (err) {
      fail(err);
    }
  }

  async function changeProfile(id: string, value: string) {
    try {
      await call("project_update", { id, autonomy_profile: value || null });
      say("Autonomia del progetto cambiata.");
      load();
    } catch (err) {
      fail(err);
    }
  }

  async function archive(p: Project) {
    try {
      await call("project_archive", { id: p.id });
      say(`Progetto «${p.name}» archiviato.`);
      load();
    } catch (err) {
      fail(err);
    }
  }

  return (
    <section aria-labelledby="projects-title">
      <h1 id="projects-title">Progetti</h1>
      <p className="lead">Un progetto tiene in ordine i documenti e le decisioni di un lavoro, e può avere regole più prudenti di quelle generali.</p>

      <form className="filters" onSubmit={create} aria-label="Nuovo progetto">
        <label className="grow">
          <span>Nome del progetto</span>
          <input type="text" value={name} required maxLength={200} onChange={(e) => setName(e.target.value)} />
        </label>
        <label className="grow">
          <span>Cartella sul computer (facoltativa)</span>
          <input type="text" value={folder} placeholder="K:\Lavori\sito" onChange={(e) => setFolder(e.target.value)} />
        </label>
        <label>
          <span>Autonomia</span>
          <select value={profile} onChange={(e) => setProfile(e.target.value)}>
            <option value="">Come quella generale ({t.profile[general]})</option>
            {PROFILES.map((p) => <option key={p} value={p}>{t.profile[p]}</option>)}
          </select>
        </label>
        <button type="submit">Crea il progetto</button>
      </form>

      {items && items.length === 0 && <p className="empty">Non hai ancora progetti. Scrivi un nome qui sopra per crearne uno.</p>}
      {items && items.length > 0 && (
        <table className="grid">
          <thead><tr><th>Nome</th><th>Cartella</th><th>Autonomia</th><th>Creato</th><th></th></tr></thead>
          <tbody>
            {items.map((p) => (
              <tr key={p.id}>
                <td>
                  {editing === p.id ? (
                    <span className="inline">
                      <input type="text" aria-label="Nuovo nome" value={draft} onChange={(e) => setDraft(e.target.value)} />
                      <button type="button" onClick={() => rename(p.id)}>Salva il nome</button>
                      <button type="button" className="quiet" onClick={() => setEditing(null)}>Annulla</button>
                    </span>
                  ) : (
                    <>
                      <strong>{p.name}</strong>{" "}
                      <button type="button" className="link" onClick={() => { setEditing(p.id); setDraft(p.name); }}>Rinomina</button>
                    </>
                  )}
                </td>
                <td>{p.root_path ? <span className="path">{p.root_path}</span> : <em className="unknown">non indicata</em>}</td>
                <td>
                  <select aria-label={`Autonomia di ${p.name}`} value={p.autonomy_profile ?? ""} onChange={(e) => changeProfile(p.id, e.target.value)}>
                    <option value="">Come quella generale</option>
                    {PROFILES.map((x) => <option key={x} value={x}>{t.profile[x]}</option>)}
                  </select>
                </td>
                <td>{when(p.created_at)}</td>
                <td><button type="button" className="quiet" onClick={() => archive(p)}>Archivia</button></td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <p className="muted small">Un progetto non può avere più autonomia di quella generale: se ne scegli di più, vale comunque quella generale.</p>
    </section>
  );
}
