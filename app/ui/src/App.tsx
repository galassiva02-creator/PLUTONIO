import { useCallback, useState } from "react";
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

export type Screen = "home" | "builder" | "import" | "sources" | "catalog" | "installed" | "checks" | "projects" | "tasks" | "brain" | "data" | "audit";
export type Notice = { kind: "ok" | "error"; text: string } | null;

export interface Shell {
  go: (s: Screen) => void;
  say: (text: string) => void;
  fail: (e: unknown) => void;
}

const SCREENS: Screen[] = ["home", "builder", "import", "sources", "catalog", "installed", "checks", "projects", "tasks", "brain", "data", "audit"];

export function App() {
  const [screen, setScreen] = useState<Screen>("home");
  const [notice, setNotice] = useState<Notice>(null);
  const [catalogSource, setCatalogSource] = useState<string>("");
  const [catalogOutcome, setCatalogOutcome] = useState<string>("");
  const [openSource, setOpenSource] = useState<string | null>(null);

  const say = useCallback((text: string) => setNotice({ kind: "ok", text }), []);
  const fail = useCallback((e: unknown) => {
    const err = e as AppError;
    setNotice({ kind: "error", text: err?.message ?? "Errore imprevisto." });
  }, []);
  const go = useCallback((s: Screen) => {
    setNotice(null);
    setScreen(s);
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
        <p className="rail-foot">Tutto resta su questo computer. Rete solo verso GitHub, in sola lettura e senza account, e verso Hugging Face per scaricare una volta il modello del Second Brain, con la tua conferma. Il Builder usa il tuo Claude Code, solo con il tuo consenso. Plutonio installa in Claude Code solo ciò che hai approvato, mostrandoti prima che cosa cambia.</p>
      </nav>
      <main className="stage">
        {notice && (
          <div className={`notice notice-${notice.kind}`} role={notice.kind === "error" ? "alert" : "status"}>
            <span>{notice.text}</span>
            <button type="button" className="quiet" onClick={() => setNotice(null)}>Chiudi</button>
          </div>
        )}
        {screen === "home" && <Home shell={shell} />}
        {screen === "builder" && <Builder shell={shell} />}
        {screen === "import" && <ImportScreen shell={shell} onOpenSource={showSource} onOpenCatalog={showCatalog} />}
        {screen === "sources" && <Sources shell={shell} openId={openSource} onOpen={setOpenSource} onOpenCatalog={showCatalog} />}
        {screen === "catalog" && <Catalog key={catalogOutcome} shell={shell} source={catalogSource} outcome={catalogOutcome} onSource={setCatalogSource} onOpenSource={showSource} />}
        {screen === "installed" && <Installed shell={shell} />}
        {screen === "checks" && <Checks shell={shell} onOpenCatalog={showOutcome} onOpenSource={showSource} />}
        {screen === "projects" && <Projects shell={shell} />}
        {screen === "tasks" && <Tasks shell={shell} />}
        {screen === "brain" && <Brain shell={shell} />}
        {screen === "data" && <DataSettings shell={shell} />}
        {screen === "audit" && <Audit shell={shell} />}
      </main>
    </div>
  );
}
