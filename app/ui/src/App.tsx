import { useCallback, useState } from "react";
import { t } from "./it";
import type { AppError } from "./types";
import { Home } from "./screens/Home";
import { Catalog } from "./screens/Catalog";
import { Projects } from "./screens/Projects";
import { DataSettings } from "./screens/DataSettings";
import { Audit } from "./screens/Audit";

export type Screen = "home" | "catalog" | "projects" | "data" | "audit";
export type Notice = { kind: "ok" | "error"; text: string } | null;

export interface Shell {
  go: (s: Screen) => void;
  say: (text: string) => void;
  fail: (e: unknown) => void;
}

const SCREENS: Screen[] = ["home", "catalog", "projects", "data", "audit"];

export function App() {
  const [screen, setScreen] = useState<Screen>("home");
  const [notice, setNotice] = useState<Notice>(null);

  const say = useCallback((text: string) => setNotice({ kind: "ok", text }), []);
  const fail = useCallback((e: unknown) => {
    const err = e as AppError;
    setNotice({ kind: "error", text: err?.message ?? "Errore imprevisto." });
  }, []);
  const go = useCallback((s: Screen) => {
    setNotice(null);
    setScreen(s);
  }, []);
  const shell: Shell = { go, say, fail };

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
              <button type="button" className="rail-link" aria-current={screen === s ? "page" : undefined} onClick={() => go(s)}>
                {t.nav[s]}
              </button>
            </li>
          ))}
        </ul>
        <p className="rail-foot">Tutto resta su questo computer. Nessuna connessione di rete.</p>
      </nav>
      <main className="stage">
        {notice && (
          <div className={`notice notice-${notice.kind}`} role={notice.kind === "error" ? "alert" : "status"}>
            <span>{notice.text}</span>
            <button type="button" className="quiet" onClick={() => setNotice(null)}>Chiudi</button>
          </div>
        )}
        {screen === "home" && <Home shell={shell} />}
        {screen === "catalog" && <Catalog shell={shell} />}
        {screen === "projects" && <Projects shell={shell} />}
        {screen === "data" && <DataSettings shell={shell} />}
        {screen === "audit" && <Audit shell={shell} />}
      </main>
    </div>
  );
}
