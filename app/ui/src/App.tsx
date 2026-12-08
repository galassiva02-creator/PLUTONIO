// Guscio dell'app (piano R.UI, D-42): dashboard all'avvio e sei sezioni nel menu, ognuna con le sue schede.
// Le destinazioni di prima («catalog», «tasks», «projects»…) restano valide: portano alla sezione e alla scheda giuste.
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { t } from "./it";
import type { AppError } from "./types";
import { Dashboard } from "./screens/Dashboard";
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
import { EcosystemPanel } from "./screens/EcosystemPanel";
import { Icon, type IconName } from "./screens/ui";
import { call } from "./api";
import type { TickResult } from "./types";

/** Destinazioni interne (le stesse della 0.9.0, più la dashboard e i computer collegati). */
export type Screen = "home" | "setup" | "builder" | "import" | "sources" | "catalog" | "installed" | "programs" | "collections" | "checks" | "projects" | "tasks" | "automations" | "brain" | "data" | "audit" | "computers";
export type Notice = { kind: "ok" | "error"; text: string } | null;

export interface Shell {
  go: (s: Screen) => void;
  say: (text: string) => void;
  fail: (e: unknown) => void;
}

/** Le sei sezioni del menu, nell'ordine chiesto da Valerio. */
export type Section = "setup" | "create" | "library" | "checks" | "brain" | "settings";
const SECTIONS: { id: Section; icon: IconName }[] = [
  { id: "setup", icon: "rocket" },
  { id: "create", icon: "plus" },
  { id: "library", icon: "layers" },
  { id: "checks", icon: "shield" },
  { id: "brain", icon: "brain" },
  { id: "settings", icon: "gear" },
];

/** Schede di ogni sezione. */
const TABS: Record<Section, { id: Screen; label: string }[]> = {
  setup: [],
  create: [{ id: "builder", label: "Descrivi che cosa ti serve" }, { id: "import", label: "Importa" }, { id: "collections", label: "Raccolte" }],
  library: [{ id: "catalog", label: "Catalogo" }, { id: "installed", label: "Installati" }, { id: "sources", label: "Fonti" }],
  checks: [],
  brain: [],
  settings: [
    { id: "data", label: "Generali e copie di sicurezza" }, { id: "computers", label: "Computer collegati" }, { id: "projects", label: "Progetti" },
    { id: "audit", label: "Registro attività" }, { id: "tasks", label: "Processi interni" },
  ],
};

/** Da destinazione a sezione (e scheda). Compiti, automazioni e altri programmi stanno in «Processi interni». */
export function sectionOf(s: Screen): Section | null {
  switch (s) {
    case "home": return null;
    case "setup": return "setup";
    case "builder": case "import": case "collections": return "create";
    case "catalog": case "installed": case "sources": return "library";
    case "checks": return "checks";
    case "brain": return "brain";
    default: return "settings";
  }
}

const TICK_OUTCOME: Record<string, string> = {
  ok: "fatta", failed: "non riuscita", stopped_budget: "fermata: ha raggiunto il limite di spesa", stopped_plan_changed: "fermata perché il piano è cambiato: guarda «Impostazioni e dati › Processi interni»",
  stopped_offline: "fermata: manca la connessione a Internet", running: "partita",
};

export function App() {
  const [screen, setScreen] = useState<Screen>("home");
  const [notice, setNotice] = useState<Notice>(null);
  const [compact, setCompact] = useState<boolean>(() => localStorage.getItem("plutonio.menu") === "compact");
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
    if (s === "catalog") setCatalogOutcome("");
    setScreen(s);
  }, []);
  // Automazioni (Fase 8): processo interno, solo mentre l'app è aperta; un giro all'avvio e poi ogni minuto.
  useEffect(() => {
    const tick = () =>
      call<TickResult>("automation_tick")
        .then((r) => {
          const n = r.notices[0];
          if (n) setNotice({ kind: n.outcome === "ok" ? "ok" : "error", text: `Controllo automatico «${n.label ?? n.kind}»: ${TICK_OUTCOME[n.outcome] ?? n.outcome}${r.notices.length > 1 ? ` (e altri ${r.notices.length - 1})` : ""}.` });
        })
        .catch(() => {});
    tick();
    const id = window.setInterval(tick, 60_000);
    return () => window.clearInterval(id);
  }, []);
  const toggleMenu = () => {
    setCompact((c) => {
      localStorage.setItem("plutonio.menu", c ? "full" : "compact");
      return !c;
    });
  };
  const shell: Shell = { go, say, fail };
  const showSource = useCallback((id: string | null) => {
    setOpenSource(id);
    if (id) go("sources");
  }, [go]);
  const showCatalog = useCallback((sourceId: string) => {
    setCatalogSource(sourceId);
    setCatalogOutcome("");
    setNotice(null);
    setScreen("catalog");
  }, []);
  const showOutcome = useCallback((outcome: string) => {
    setCatalogSource("");
    setCatalogOutcome(outcome);
    setNotice(null);
    setScreen("catalog");
  }, []);

  const section = sectionOf(screen);
  const tabs = section ? TABS[section] : [];
  const firstOf = (s: Section): Screen => (TABS[s][0]?.id ?? s) as Screen;
  // Le tre schermate dei processi interni condividono una scheda.
  const tabOf = (s: Screen): Screen => (s === "automations" || s === "programs" ? "tasks" : s);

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
    case "tasks": case "automations": case "programs": body = <Internal shell={shell} screen={screen} />; break;
  }

  return (
    <div className={`shell${compact ? " shell-compact" : ""}`}>
      <nav className="rail" aria-label="Sezioni">
        <button type="button" className="brand" onClick={() => go("home")} aria-current={screen === "home" ? "page" : undefined} title="Torna alla panoramica" aria-label="Torna alla panoramica">
          <span className="brand-mark" aria-hidden="true">Pu</span>
          <span className="brand-name">Plutonio<span className="brand-sub">Panoramica</span></span>
        </button>
        <ul data-testid="menu">
          {SECTIONS.map((s) => (
            <li key={s.id}>
              <button type="button" className="rail-link" aria-current={section === s.id ? "page" : undefined} onClick={() => go(firstOf(s.id))} title={t.nav[s.id]}>
                <Icon name={s.icon} />
                <span className="rail-label">{t.nav[s.id]}</span>
              </button>
            </li>
          ))}
        </ul>
        <button type="button" className="rail-toggle" onClick={toggleMenu} aria-expanded={!compact} data-testid="menu-toggle">
          <Icon name={compact ? "expand" : "collapse"} />
          <span className="rail-label">{compact ? "Allarga il menu" : "Riduci il menu"}</span>
        </button>
        <p className="rail-foot">I tuoi dati restano su questo computer. Plutonio installa da solo ciò che è previsto e ti chiede il permesso solo per aggiungere qualcosa di nuovo o per togliere qualcosa.</p>
      </nav>
      <main className="stage">
        {section && tabs.length > 0 && (
          <div className="tabs" role="tablist" aria-label={t.nav[section]}>
            {tabs.map((tab) => (
              <button key={tab.id} type="button" role="tab" className="tab" aria-selected={tabOf(screen) === tab.id} onClick={() => go(tab.id)}>{tab.label}</button>
            ))}
          </div>
        )}
        {notice && (
          <div className={`notice notice-${notice.kind}`} role={notice.kind === "error" ? "alert" : "status"}>
            <span>{notice.text}</span>
            <button type="button" className="quiet" onClick={() => setNotice(null)}>Chiudi</button>
          </div>
        )}
        {body}
      </main>
    </div>
  );
}

/** «Processi interni»: compiti e automazioni li gestisce l'orchestratore; qui si guardano e si decide solo quando serve. */
function Internal({ shell, screen }: { shell: Shell; screen: Screen }) {
  const parts: { id: Screen; label: string }[] = [{ id: "tasks", label: "Compiti" }, { id: "automations", label: "Controlli automatici" }, { id: "programs", label: "Altri programmi" }];
  return (
    <div>
      <p className="lead">Questi lavori li svolge Plutonio da solo con l'orchestratore. Di solito non serve aprirli: la panoramica ti avvisa quando qualcosa aspetta una tua decisione.</p>
      <div className="segmented" role="tablist" aria-label="Processi interni">
        {parts.map((p) => (
          <button key={p.id} type="button" role="tab" aria-selected={screen === p.id} onClick={() => shell.go(p.id)}>{p.label}</button>
        ))}
      </div>
      {screen === "tasks" && <Tasks shell={shell} />}
      {screen === "automations" && <Automations shell={shell} />}
      {screen === "programs" && <Programs shell={shell} />}
    </div>
  );
}
