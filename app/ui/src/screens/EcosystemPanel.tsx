// «Più computer» (Fase 9 §3): identità di questo PC, repository privato dell'ecosistema, PC collegati.
import { useCallback, useEffect, useState } from "react";
import { call } from "../api";
import { when } from "../it";
import type { Shell } from "../App";
import { Loading, errorText } from "./ui";

type Member = { fingerprint: string; fingerprint_short: string; device_name: string; state: string; is_self: boolean };
type Status = {
  device: { name: string; fingerprint: string } | null;
  ecosystem: { name: string; location: string; last_pull_at: string | null } | null;
  members: Member[];
  outbox: number;
  problems: { path: string; reason: string }[];
  token_saved: boolean;
};
type Founder = { name: string; founder_device_name: string; founder_fingerprint: string; founder_fingerprint_short: string };

const MEMBER_STATE: Record<string, string> = { accepted: "Collegato", pending: "Aspetta che tu lo accetti", removed: "Tolto" };

export function EcosystemPanel({ shell }: { shell: Shell }) {
  const { fail, say } = shell;
  const [st, setSt] = useState<Status | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [pcName, setPcName] = useState("");
  const [repo, setRepo] = useState("");
  const [ecoName, setEcoName] = useState("");
  const [founder, setFounder] = useState<Founder | null>(null);
  const [asking, setAsking] = useState<{ member: Member; accept: boolean } | null>(null);

  const load = useCallback(() => {
    call<Status>("ecosystem_status").then((r) => { setSt(r); setErr(null); }).catch((e) => { setErr(errorText(e)); fail(e); });
  }, [fail]);
  useEffect(load, [load]);

  const run = async (f: () => Promise<void>) => {
    try {
      await f();
      load();
    } catch (e) {
      fail(e);
    }
  };

  if (!st) return <Loading what="lo stato dei computer" error={err} retry={() => { setErr(null); load(); }} testId="ecosystem-loading" />;
  return (
    <div data-testid="ecosystem-panel">
      <h2>Più computer</h2>
      <p className="small">
        Se usi Plutonio su più computer, puoi collegarli: condividono l'elenco dei componenti previsti e le tue scelte, attraverso un
        repository privato su GitHub che crei tu. Ogni computer firma quello che scrive; nessuno installa niente sugli altri.
      </p>

      {!st.device && (
        <div className="actions">
          <label className="field"><span>Nome di questo computer</span><input value={pcName} onChange={(e) => setPcName(e.target.value)} maxLength={80} /></label>
          <button type="button" disabled={!pcName.trim()} onClick={() => run(async () => {
            await call("ecosystem_device_create", { name: pcName.trim() });
            say("Identità del computer creata.");
          })}>Crea l'identità di questo computer</button>
        </div>
      )}

      {st.device && !st.ecosystem && (
        <>
          <p className="small">Questo computer: <strong>{st.device.name}</strong>.</p>
          <label className="field"><span>Repository privato dell'ecosistema (proprietario/nome)</span><input value={repo} onChange={(e) => setRepo(e.target.value)} placeholder="per esempio: tuonome/plutonio-ecosistema" /></label>
          <KeyBox shell={shell} saved={st.token_saved} reload={load} />
          <div className="actions">
            <button type="button" disabled={!st.token_saved || !repo.trim()} onClick={() => run(async () => {
              setFounder(await call<Founder>("ecosystem_inspect", { transport: "github", location: repo.trim() }));
            })}>Collegati a un ecosistema esistente</button>
          </div>
          {founder && (
            <div className="verdict" data-testid="ecosystem-founder">
              <p>Ecosistema «{founder.name}», creato dal computer <strong>{founder.founder_device_name}</strong>, impronta <code>{founder.founder_fingerprint_short}</code>.
                Controlla che l'impronta sia quella che vedi sull'altro computer.</p>
              <button type="button" onClick={() => run(async () => {
                await call("ecosystem_join", { transport: "github", location: repo.trim(), confirmed_founder: founder.founder_fingerprint });
                setFounder(null);
                say("Collegato. L'altro computer deve accettarti.");
              })}>Sì, è lui: collegati</button>
              <button type="button" className="quiet" onClick={() => setFounder(null)}>Annulla</button>
            </div>
          )}
          <div className="actions">
            <label className="field"><span>Oppure crea un ecosistema nuovo, con questo nome</span><input value={ecoName} onChange={(e) => setEcoName(e.target.value)} maxLength={80} /></label>
            <button type="button" disabled={!st.token_saved || !repo.trim() || !ecoName.trim()} onClick={() => run(async () => {
              await call("ecosystem_create", { transport: "github", location: repo.trim(), name: ecoName.trim() });
              say("Ecosistema creato.");
            })}>Crea un ecosistema nuovo</button>
          </div>
        </>
      )}

      {st.ecosystem && (
        <>
          <p className="small">Ecosistema <strong>{st.ecosystem.name}</strong> ({st.ecosystem.location}). Ultima lettura: {st.ecosystem.last_pull_at ? when(st.ecosystem.last_pull_at) : "mai"}. Cambi da inviare: {st.outbox}.</p>
          <div className="actions">
            <button type="button" onClick={() => run(async () => {
              await call("ecosystem_sync");
              say("Ecosistema aggiornato.");
            })}>Aggiorna ora</button>
          </div>
          <table className="grid" data-testid="ecosystem-members">
            <thead><tr><th>Computer</th><th>Impronta</th><th>Stato</th><th></th></tr></thead>
            <tbody>
              {st.members.map((m) => (
                <tr key={m.fingerprint}>
                  <td>{m.device_name}{m.is_self && " (questo)"}</td>
                  <td><code>{m.fingerprint_short}</code></td>
                  <td>{MEMBER_STATE[m.state] ?? m.state}</td>
                  <td>
                    {!m.is_self && m.state === "pending" && <button type="button" onClick={() => setAsking({ member: m, accept: true })}>Accetta</button>}
                    {!m.is_self && m.state === "accepted" && <button type="button" className="quiet" onClick={() => setAsking({ member: m, accept: false })}>Togli</button>}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          {asking && (
            <div className="verdict" role="alertdialog" aria-label="Conferma">
              <p>{asking.accept
                ? `Accettare «${asking.member.device_name}» (impronta ${asking.member.fingerprint_short})? Potrà leggere e proporre cambi all'elenco dei componenti previsti.`
                : `Togliere «${asking.member.device_name}»? I suoi cambi futuri verranno ignorati. Su quel computer non cambia niente.`}</p>
              <button type="button" onClick={() => run(async () => {
                await call("ecosystem_member_decide", { fingerprint: asking.member.fingerprint, accept: asking.accept, confirmed: true });
                setAsking(null);
              })}>{asking.accept ? "Conferma: accetta" : "Conferma: togli"}</button>
              <button type="button" className="quiet" onClick={() => setAsking(null)}>Annulla</button>
            </div>
          )}
          <KeyBox shell={shell} saved={st.token_saved} reload={load} />
          <AlignBox shell={shell} />
          {st.problems.length > 0 && <p className="small">File ignorati perché non validi o non firmati da un computer accettato: {st.problems.length}.</p>}
        </>
      )}
    </div>
  );
}

type AlignModule = { module: string; label?: string | null; enabled: boolean };

// «Allinea» (1.7.0, D-67, FR-079): le scelte dei moduli per tutto Claude Code fatte sugli altri computer. I moduli
// accesi solo in un progetto restano di quel computer (V-2). La base nuova si prende dalla scheda «Base e inventario».
function AlignBox({ shell }: { shell: Shell }) {
  const [mods, setMods] = useState<AlignModule[] | null>(null);
  const [busy, setBusy] = useState(false);
  const look = async () => {
    try {
      setMods((await call<{ modules: AlignModule[] }>("setup_align_modules_preview")).modules);
    } catch (e) {
      shell.fail(e);
    }
  };
  const apply = async () => {
    setBusy(true);
    try {
      const r = await call<{ results: { module: string; ok: boolean; message?: string }[] }>("setup_align_modules_apply");
      const bad = r.results.filter((x) => !x.ok);
      shell.say(bad.length ? `Allineati ${r.results.length - bad.length}; non riusciti: ${bad.map((b) => `${b.module} (${b.message})`).join("; ")}` : `Allineati ${r.results.length} moduli. Premi «Ripara» nella Panoramica.`);
      setMods(null);
    } catch (e) {
      shell.fail(e);
    } finally {
      setBusy(false);
    }
  };
  return (
    <div data-testid="ecosystem-align">
      <h3>Allinea questo computer</h3>
      <p className="small">Accende o spegne i moduli per tutto Claude Code come sugli altri computer collegati. I moduli accesi solo in un progetto non cambiano.</p>
      <button type="button" onClick={look}>Guarda che cosa cambierebbe</button>
      {mods && (mods.length === 0 ? <p className="small muted">Già allineato.</p> : (
        <div className="verdict">
          <ul className="plain">{mods.map((m) => <li key={m.module}>{m.label ?? m.module}: {m.enabled ? "da accendere" : "da spegnere"}</li>)}</ul>
          <button type="button" disabled={busy} onClick={apply}>Allinea</button>
          <button type="button" className="quiet" onClick={() => setMods(null)}>Annulla</button>
        </div>
      ))}
    </div>
  );
}

// Chiave di accesso al repository dell'ecosistema (D-34). 1.7.1: «Cambia la chiave» quando quella salvata non va più
// (scaduta, senza permessi): la nuova prende il posto della vecchia, protetta allo stesso modo. Non si mostra mai.
function KeyBox({ shell, saved, reload }: { shell: Shell; saved: boolean; reload: () => void }) {
  const [token, setToken] = useState("");
  const [open, setOpen] = useState(false);
  const save = async () => {
    try {
      await call("ecosystem_token_save", { token: token.trim() });
      setToken("");
      setOpen(false);
      shell.say(saved ? "Chiave nuova salvata e protetta su questo computer. Quella vecchia non c'è più." : "Chiave salvata e protetta su questo computer. Plutonio non la mostra più.");
      reload();
    } catch (e) {
      shell.fail(e);
    }
  };
  if (saved && !open) {
    return (
      <div className="actions" data-testid="ecosystem-key">
        <p className="small muted">Chiave di accesso salvata e protetta su questo computer.</p>
        <button type="button" className="quiet" onClick={() => setOpen(true)}>Cambia la chiave</button>
      </div>
    );
  }
  return (
    <div className="actions" data-testid="ecosystem-key">
      <label className="field"><span>{saved ? "Chiave nuova" : "Chiave di accesso"} (token a grana fine, solo per quel repository, con «Contents: Read and write»)</span><input type="password" value={token} onChange={(e) => setToken(e.target.value)} autoComplete="off" /></label>
      <button type="button" disabled={!token.trim()} onClick={save}>Salva la chiave</button>
      {saved && <button type="button" className="quiet" onClick={() => { setToken(""); setOpen(false); }}>Annulla</button>}
    </div>
  );
}
