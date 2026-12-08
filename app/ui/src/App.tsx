import { useCallback, useEffect, useState } from "react";
import { t } from "./it";
import type { AppError } from "./types";
import { Home } from "./screens/Home";
import { Catalog } from "./screens/Catalog";
import { Projects } from "./screens/Projects";
import { DataSettings } from "./screens/DataSettings";
import { Audit } from "./screens/Audit";
import { ImportScreen } from "./screens/Import";
import { Tasks } from "./screens/Tasks";
import { Sources } from "./screens/Sources";
import { Checks } from "./screens/Checks";
import { Builder } from "./screens/Builder";
import { Installed } from "./screens/Installed";
import { Brain } from "./screens/Brain";
import { Programs } from "./screens/Programs";
import { Collections } from "./screens/Collections";
import { Automations } from "./screens/Automations";
import { Setup } from "./screens/Setup";
import { call } from "./api";
import type { TickResult } from "./types";

export type Screen = "home" | "setup" | "builder" | "import" | "sources" | "catalog" | "installed" | "programs" | "collections" | "checks" | "projects" | "tasks" | "automations" | "brain" | "data" | "audit";
export type Notice = { kind: "ok" | "error"; text: string } | null;

export interface Shell {
  go: (s: Screen) => void;
  say: (text: string) => void;
  fail: (e: unknown) => void;
}

const TICK_OUTCOME: Record<string, string> = {
  ok: "fatta", failed: "non riuscita", stopped_budget: "fermata: ha raggiunto il limite di spesa", stopped_plan_changed: "fermata perché il piano è cambiato: guarda «Automazioni»",
  stopped_offline: "fermata: manca la connessione a Internet", running: "partita",
};

const SCREENS: Screen[] = ["home", "setup", "builder", "import", "sources", "catalog", "installed", "programs", "collections", "checks", "projects", "tasks", "automations", "brain", "data", "audit"];

export function App() {
  const [screen, setScreen] = useState<Screen>("home");
  const [notice, setNotice] = useState<Notice>(null);
  const [catalogSource, setCatalogSource] = useState<string>("");
  const [catalogOutcome, setCatalogOutcome] = useState<string>("");
  const [openSource, setOpenSource] = useState<string | null>(null);

  const say = useCallback((text: string) => setNotice({ kind: "ok", text }), []);
  const fail = useCallback((e: unknown) => {
    const err = e as AppError;
    setNotice({ kind: "error", text: err?.message ?? "È successo un errore imprevisto." });
  }, []);
  const go = useCallback((s: Screen) => {
    setNotice(null);
    setScreen(s);
  }, []);
  // Automazioni (Fase 8): girano solo mentre l'app è aperta; un giro all'avvio e poi ogni minuto.
  useEffect(() => {
    const tick = () =>
      call<TickResult>("automation_tick")
        .then((r) => {
          const n = r.notices[0];
          if (n) setNotice({ kind: n.outcome === "ok" ? "ok" : "error", text: `Automazione «${n.label ?? n.kind}»: ${TICK_OUTCOME[n.outcome] ?? n.outcome}${r.notices.length > 1 ? ` (e altre ${r.notices.length - 1})` : ""}.` });
        })
        .catch(() => {});
    tick();
    const id = window.setInterval(tick, 60_000);
    return () => window.clearInterval(id);
  }, []);
  const navigate = useCallback((s: Screen) => {
    if (s === "catalog") setCatalogOutcome("");
    go(s);
  }, [go]);
  const shell: Shell = { go, say, fail };
  const showSource = useCallback((id: string | null) => {
    setOpenSource(id);
    if (id) go("sources");
  }, [go]);
  const showCatalog = useCallback((sourceId: string) => {
    setCatalogSource(sourceId);
    setCatalogOutcome("");
    go("catalog");
  }, [go]);
  const showOutcome = useCallback((outcome: string) => {
    setCatalogSource("");
    setCatalogOutcome(outcome);
    go("catalog");
  }, [go]);

  return (
    <div className="shell">
      <nav className="rail" aria-label="Sezioni">
        <div className="mark" aria-hidden="true">
          <span className="mark-number">94</span>
          <span className="mark-symbol">Pu</span>
          <span className="mark-name">Plutonio</span>
        </div>
        <ul>
          {SCREENS.map((s) => (
            <li key={s}>
              <button type="button" className="rail-link" aria-current={screen === s ? "page" : undefined} onClick={() => navigate(s)}>
                {t.nav[s]}
              </button>
            </li>
          ))}
        </ul>
        <p className="rail-foot">I tuoi dati restano su questo computer. Plutonio usa Internet solo per leggere da GitHub e, una volta sola e con la tua conferma, per scaricare il modello del Second Brain. «Crea» usa il tuo Claude Code solo con il tuo consenso. In Claude Code Plutonio installa da solo i componenti previsti che passano i controlli; ti chiede il permesso per aggiungere qualcosa di nuovo o per togliere qualcosa.</p>
      </nav>
      <main className="stage">
        {notice && (
          <div className={`notice notice-${notice.kind}`} role={notice.kind === "error" ? "alert" : "status"}>
            <span>{notice.text}</span>
            <button type="button" className="quiet" onClick={() => setNotice(null)}>Chiudi</button>
          </div>
        )}
        {screen === "home" && <Home shell={shell} />}
        {screen === "setup" && <Setup shell={shell} />}
        {screen === "builder" && <Builder shell={shell} />}
        {screen === "import" && <ImportScreen shell={shell} onOpenSource={showSource} onOpenCatalog={showCatalog} />}
        {screen === "sources" && <Sources shell={shell} openId={openSource} onOpen={setOpenSource} onOpenCatalog={showCatalog} />}
        {screen === "catalog" && <Catalog key={catalogOutcome} shell={shell} source={catalogSource} outcome={catalogOutcome} onSource={setCatalogSource} onOpenSource={showSource} />}
        {screen === "installed" && <Installed shell={shell} />}
        {screen === "checks" && <Checks shell={shell} onOpenCatalog={showOutcome} onOpenSource={showSource} />}
        {screen === "projects" && <Projects shell={shell} />}
        {screen === "tasks" && <Tasks shell={shell} />}
        {screen === "brain" && <Brain shell={shell} />}
        {screen === "programs" && <Programs shell={shell} />}
        {screen === "collections" && <Collections shell={shell} />}
        {screen === "automations" && <Automations shell={shell} />}
        {screen === "data" && <DataSettings shell={shell} />}
        {screen === "audit" && <Audit shell={shell} />}
      </main>
    </div>
  );
}
