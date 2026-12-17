// Sezione «Claude Code» (1.8.0 §1.3): le schede che prima erano tutte nella Panoramica, ognuna nella sua pagina.
import type { Shell } from "../App";
import { useHealth } from "./ui";
import { SpaceCard } from "./SpaceCard";
import { HooksCard } from "./HooksCard";
import { ModulesCard } from "./ModulesCard";
import { BulkCard } from "./BulkCard";
import { BaseCard } from "./BaseCard";
import { CleanupPanel } from "./Cleanup";
import { ResetCard } from "./ResetCard";

type Tab = "modules" | "hooks" | "space" | "cleanup" | "reset" | "base";

const HEAD: Record<Tab, { title: string; lead: string }> = {
  modules: { title: "Moduli", lead: "Gruppi di strumenti per un tipo di lavoro (design, sviluppo, marketing…). Accendili per tutto Claude Code o solo in un progetto." },
  hooks: { title: "Hook", lead: "Le azioni automatiche che Claude Code esegue da solo: quelle di Plutonio e quelle dei plugin, con chi le ha accettate." },
  space: { title: "Spazio in Claude Code", lead: "Quanto spazio occupano skill, agenti e regole all'inizio di ogni conversazione, e che cosa conviene spegnere." },
  cleanup: { title: "Pulizia", lead: "Resti di versioni vecchie e componenti che non servono più. Prima vedi l'elenco; niente si cancella e si può rimettere tutto com'era." },
  reset: { title: "Ripristina", lead: "Riporta Claude Code pulito, come appena installato, togliendo tutti i componenti. Prima fa una copia completa e si può rimettere tutto com'era." },
  base: { title: "Base e inventario", lead: "La base dei componenti standard che Plutonio usa e l'inventario di ciò che c'è in Claude Code, da confrontare fra computer." },
};

export function ClaudeTab({ shell, tab }: { shell: Shell; tab: Tab }) {
  const h = useHealth(shell, false);
  const head = HEAD[tab];
  return (
    <section aria-labelledby={`cc-${tab}`} className="claude-tab">
      <header className="page-head">
        <div>
          <h1 id={`cc-${tab}`}>{head.title}</h1>
          <p className="lead">{head.lead}</p>
        </div>
      </header>
      {tab === "modules" && <ModulesCard shell={shell} />}
      {tab === "hooks" && (h.report?.hooks ? <HooksCard h={h} shell={shell} /> : <Waiting h={h} what="gli hook" />)}
      {tab === "space" && (h.report?.space ? <SpaceCard h={h} shell={shell} /> : <Waiting h={h} what="lo spazio" />)}
      {tab === "cleanup" && (
        <>
          <CleanupPanel shell={shell} />
          <BulkCard shell={shell} />
        </>
      )}
      {tab === "reset" && <ResetCard shell={shell} />}
      {tab === "base" && <BaseCard shell={shell} />}
    </section>
  );
}

/** Spazio e hook arrivano con il controllo dello stato: finché non c'è, si dice e si offre di farlo. */
function Waiting({ h, what }: { h: ReturnType<typeof useHealth>; what: string }) {
  return (
    <div className="empty">
      {h.run ? <p role="status"><span className="spinner" aria-hidden="true" /> Sto controllando {what}…</p> : <p>Per vedere {what} serve un controllo dello stato.</p>}
      {!h.run && <button type="button" onClick={() => h.start(false)}>Controlla adesso</button>}
    </div>
  );
}
