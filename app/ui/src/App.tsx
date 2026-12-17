// Guscio dell'app (1.8.0, D-68): menu a pillole in alto, Panoramica all'avvio e sei sezioni con le loro schede.
import brandMark from "./assets/brand/plutonio-mark.png";
// Le destinazioni di prima («catalog», «tasks», «projects»…) restano valide e portano alla scheda giusta.
// Le sezioni si caricano solo quando si aprono (codice diviso), le notifiche sono uniche per tutta l'app.
import { lazy, Suspense, useCallback, useEffect, useState, type ReactNode } from "react";
import { t } from "./it";
import { Dashboard } from "./screens/Dashboard";
import { Icon, useHealth, type IconName } from "./screens/ui";
import { call } from "./api";
import type { TickResult } from "./types";
import { clearPageToasts, pageFail, pageOk, useGroupBusy } from "./ops";
import { Toasts } from "./screens/Toasts";

const Catalog = lazy(() => import("./screens/Catalog").then((m) => ({ default: m.Catalog })));
const Projects = lazy(() => import("./screens/Projects").then((m) => ({ default: m.Projects })));
const DataSettings = lazy(() => import("./screens/DataSettings").then((m) => ({ default: m.DataSettings })));
const Audit = lazy(() => import("./screens/Audit").then((m) => ({ default: m.Audit })));
const ImportScreen = lazy(() => import("./screens/Import").then((m) => ({ default: m.ImportScreen })));
const Tasks = lazy(() => import("./screens/Tasks").then((m) => ({ default: m.Tasks })));
const Sources = lazy(() => import("./screens/Sources").then((m) => ({ default: m.Sources })));
const Checks = lazy(() => import("./screens/Checks").then((m) => ({ default: m.Checks })));
const Builder = lazy(() => import("./screens/Builder").then((m) => ({ default: m.Builder })));
const Installed = lazy(() => import("./screens/Installed").then((m) => ({ default: m.Installed })));
const Brain = lazy(() => import("./screens/Brain").then((m) => ({ default: m.Brain })));
const Programs = lazy(() => import("./screens/Programs").then((m) => ({ default: m.Programs })));
const Collections = lazy(() => import("./screens/Collections").then((m) => ({ default: m.Collections })));
const Automations = lazy(() => import("./screens/Automations").then((m) => ({ default: m.Automations })));
const Setup = lazy(() => import("./screens/Setup").then((m) => ({ default: m.Setup })));
const EcosystemPanel = lazy(() => import("./screens/EcosystemPanel").then((m) => ({ default: m.EcosystemPanel })));
const Diagnostics = lazy(() => import("./screens/Diagnostics").then((m) => ({ default: m.Diagnostics })));
const ClaudeTabs = lazy(() => import("./screens/ClaudeTabs").then((m) => ({ default: m.ClaudeTab })));

/** Destinazioni interne: quelle della 0.9.0, più le schede della 1.8.0. */
export type Screen =
  | "home" | "setup" | "builder" | "import" | "sources" | "catalog" | "installed" | "programs" | "collections" | "checks"
  | "projects" | "tasks" | "automations" | "brain" | "data" | "audit" | "computers"
  | "modules" | "hooks" | "space" | "cleanup" | "reset" | "base" | "diagnostics";
export type Notice = { kind: "ok" | "error"; text: string } | null;

export interface Shell {
  go: (s: Screen) => void;
  say: (text: string) => void;
  fail: (e: unknown) => void;
}

/** Le sezioni del menu (1.8.0 §1.3). */
export type Section = "home" | "claude" | "library" | "orchestrator" | "brain" | "checks" | "settings";
const SECTIONS: { id: Section; icon: IconName }[] = [
  { id: "home", icon: "home" },
  { id: "claude", icon: "rocket" },
  { id: "library", icon: "layers" },
  { id: "orchestrator", icon: "flow" },
  { id: "brain", icon: "brain" },
  { id: "checks", icon: "shield" },
  { id: "settings", icon: "gear" },
];

/** Schede di ogni sezione. */
const TABS: Record<Section, { id: Screen; label: string }[]> = {
  home: [],
  claude: [
    { id: "setup", label: "Configurazione" }, { id: "installed", label: "Installati" }, { id: "modules", label: "Moduli" },
    { id: "hooks", label: "Hook" }, { id: "space", label: "Spazio" }, { id: "cleanup", label: "Pulizia" }, { id: "reset", label: "Ripristina" }, { id: "base", label: "Base e inventario" },
  ],
  library: [
    { id: "catalog", label: "Catalogo" }, { id: "import", label: "Importa" }, { id: "sources", label: "Fonti" },
    { id: "collections", label: "Raccolte" }, { id: "builder", label: "Crea con Claude" },
  ],
  orchestrator: [{ id: "tasks", label: "Compiti" }, { id: "automations", label: "Controlli automatici" }, { id: "programs", label: "Altri programmi" }],
  brain: [],
  checks: [],
  settings: [
    { id: "data", label: "Generali e copie di sicurezza" }, { id: "computers", label: "Computer collegati" }, { id: "projects", label: "Progetti" },
    { id: "audit", label: "Registro attività" }, { id: "diagnostics", label: "Diagnostica" },
  ],
};

/** Da destinazione a sezione. */
export function sectionOf(s: Screen): Section {
  switch (s) {
    case "home": return "home";
    case "setup": case "installed": case "modules": case "hooks": case "space": case "cleanup": case "reset": case "base": return "claude";
    case "builder": case "import": case "collections": case "catalog": case "sources": return "library";
    case "tasks": case "automations": case "programs": return "orchestrator";
    case "checks": return "checks";
    case "brain": return "brain";
    default: return "settings";
  }
}

const TICK_OUTCOME: Record<string, string> = {
  ok: "fatta", failed: "non riuscita", stopped_budget: "fermata: ha raggiunto il limite di spesa", stopped_plan_changed: "fermata perché il piano è cambiato: guarda «Orchestratore › Controlli automatici»",
  stopped_offline: "fermata: manca la connessione a Internet", running: "partita",
};

const LAST_SCREEN = "plutonio.screen";

export function App() {
  const [screen, setScreen] = useState<Screen>("home");
  const [catalogSource, setCatalogSource] = useState<string>("");
  const [catalogOutcome, setCatalogOutcome] = useState<string>("");
  const [openSource, setOpenSource] = useState<string | null>(null);

  const say = useCallback((text: string) => pageOk(text), []);
  const fail = useCallback((e: unknown) => pageFail(e), []);
  const go = useCallback((s: Screen) => {
    clearPageToasts();
    if (s === "catalog") setCatalogOutcome("");
    setScreen(s);
    try { sessionStorage.setItem(LAST_SCREEN, s); } catch { /* nessuna memoria: pazienza */ }
    document.querySelector(".stage")?.scrollTo({ top: 0 });
  }, []);
  // Automazioni (Fase 8): processo interno, solo mentre l'app è aperta; un giro all'avvio e poi ogni minuto.
  // Un giro alla volta: se il precedente non ha ancora risposto, il successivo si salta.
  useEffect(() => {
    let inFlight = false;
    const tick = () => {
      if (inFlight) return;
      inFlight = true;
      call<TickResult>("automation_tick")
        .then((r) => {
          const n = r.notices[0];
          if (!n) return;
          const text = `Controllo automatico «${n.label ?? n.kind}»: ${TICK_OUTCOME[n.outcome] ?? n.outcome}${r.notices.length > 1 ? ` (e altri ${r.notices.length - 1})` : ""}.`;
          if (n.outcome === "ok" || n.outcome === "running") pageOk(text); else pageFail({ code: "internal", message: text, details: { notices: r.notices }, retryable: false });
        })
        .catch(() => {})
        .finally(() => { inFlight = false; });
    };
    tick();
    const id = window.setInterval(tick, 60_000);
    return () => window.clearInterval(id);
  }, []);
  const shell: Shell = { go, say, fail };
  const showSource = useCallback((id: string | null) => {
    setOpenSource(id);
    if (id) go("sources");
  }, [go]);
  const showCatalog = useCallback((sourceId: string) => {
    setCatalogSource(sourceId);
    setCatalogOutcome("");
    clearPageToasts();
    setScreen("catalog");
  }, []);
  const showOutcome = useCallback((outcome: string) => {
    setCatalogSource("");
    setCatalogOutcome(outcome);
    clearPageToasts();
    setScreen("catalog");
  }, []);

  const section = sectionOf(screen);
  const tabs = TABS[section];
  const firstOf = (s: Section): Screen => (s === "home" ? "home" : (TABS[s][0]?.id ?? s) as Screen);

  let body: ReactNode = null;
  switch (screen) {
    case "home": body = <Dashboard shell={shell} />; break;
    case "setup": body = <Setup shell={shell} />; break;
    case "builder": body = <Builder shell={shell} />; break;
    case "import": body = <ImportScreen shell={shell} onOpenSource={showSource} onOpenCatalog={showCatalog} />; break;
    case "collections": body = <Collections shell={shell} />; break;
    case "catalog": body = <Catalog key={catalogOutcome} shell={shell} source={catalogSource} outcome={catalogOutcome} onSource={setCatalogSource} onOpenSource={showSource} />; break;
    case "installed": body = <Installed shell={shell} />; break;
    case "sources": body = <Sources shell={shell} openId={openSource} onOpen={setOpenSource} onOpenCatalog={showCatalog} />; break;
    case "checks": body = <Checks shell={shell} onOpenCatalog={showOutcome} onOpenSource={showSource} />; break;
    case "brain": body = <Brain shell={shell} />; break;
    case "data": body = <DataSettings shell={shell} />; break;
    case "computers": body = <section aria-labelledby="computers-title"><h1 id="computers-title">Computer collegati</h1><EcosystemPanel shell={shell} /></section>; break;
    case "projects": body = <Projects shell={shell} />; break;
    case "audit": body = <Audit shell={shell} />; break;
    case "diagnostics": body = <Diagnostics shell={shell} />; break;
    case "tasks": body = <Tasks shell={shell} />; break;
    case "automations": body = <Automations shell={shell} />; break;
    case "programs": body = <Programs shell={shell} />; break;
    case "modules": case "hooks": case "space": case "cleanup": case "reset": case "base": body = <ClaudeTabs shell={shell} tab={screen} />; break;
  }

  return (
    <div className="shell">
      <div className="aura" aria-hidden="true" />
      <header className="topbar">
        <button type="button" className="brand" onClick={() => go("home")} aria-current={screen === "home" ? "page" : undefined} title="Torna alla panoramica" aria-label="Torna alla panoramica">
          <img className="brand-mark" src={brandMark} alt="" aria-hidden="true" width={38} height={38} />
          <span className="brand-name">Plutonio</span>
        </button>
        <nav className="pills" aria-label="Sezioni">
          <ul data-testid="menu">
            {SECTIONS.map((s) => (
              <li key={s.id}>
                <button type="button" className="pill" aria-current={section === s.id ? "page" : undefined} onClick={() => go(firstOf(s.id))} title={t.nav[s.id]}>
                  <Icon name={s.icon} size={16} />
                  <span className="pill-label">{t.nav[s.id]}</span>
                </button>
              </li>
            ))}
          </ul>
        </nav>
        <TopActions shell={shell} />
      </header>
      <main className="stage" id="stage">
        {tabs.length > 0 && (
          <div className="tabs" role="tablist" aria-label={t.nav[section]}>
            {tabs.map((tab) => (
              <button key={tab.id} type="button" role="tab" className="tab" aria-selected={screen === tab.id} onClick={() => go(tab.id)}>{tab.label}</button>
            ))}
          </div>
        )}
        <Suspense fallback={<p className="loading" role="status"><span className="spinner" aria-hidden="true" /> Apro la sezione…</p>}>
          <div className="screen" key={screen}>{body}</div>
        </Suspense>
      </main>
      <Toasts />
    </div>
  );
}

/** In alto a destra: stato in una parola, «Ripara» quando serve, Diagnostica. Sempre a portata di mano. */
function TopActions({ shell }: { shell: Shell }) {
  const h = useHealth(shell, false);
  const claudeBusy = useGroupBusy("claude");
  const s = h.report?.status ?? "unchecked";
  const word = { working: "Tutto funziona", warning: "Da sistemare", broken: "Non funziona", unchecked: "Da controllare" }[s];
  return (
    <div className="top-actions">
      {claudeBusy && <span className="busy-chip" data-testid="busy-claude" title="Operazione in corso su Claude Code"><span className="spinner" aria-hidden="true" />{claudeBusy}</span>}
      <button type="button" className={`round status-${s}`} onClick={() => shell.go("home")} title={word} aria-label={`Stato: ${word}`}>
        <Icon name={s === "working" ? "check" : s === "unchecked" ? "dot" : "alert"} size={16} />
      </button>
      <button type="button" className="round" onClick={() => shell.go("diagnostics")} title="Diagnostica" aria-label="Apri la Diagnostica">
        <Icon name="pulse" size={16} />
      </button>
      <button type="button" className="round" onClick={() => shell.go("data")} title="Impostazioni" aria-label="Apri le Impostazioni">
        <Icon name="gear" size={16} />
      </button>
    </div>
  );
}
