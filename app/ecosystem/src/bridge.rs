//! Il ponte con Claude Code (blueprint Fase 9 §5-ter, D-38, D-40; tappa 9.9).
//!
//! Plutonio genera da sé un plugin `plutonio` senza codice eseguibile. Dalla 1.4.0 (D-60): la skill
//! `orchestratore` corta con una tabella per settore da `routing.json`, e sei agenti (`pianificatore`, `revisore`,
//! `sviluppatore`, `frontend`, `ricercatore`, `debugger`). Il plugin si importa dalla cartella dei dati di Plutonio, si verifica
//! come ogni componente e si installa (o si aggiorna) in ambito user con i comandi ufficiali, in
//! automatico con il consenso permanente (D-40). Quando cambia ciò che è pronto, la versione cresce.
//! Fonte del formato: https://code.claude.com/docs/en/plugins-reference (letta il 2026-12-08).
use plutonio_core::audit_log::now_utc;
use plutonio_core::consent::{bridge_dir, BRAIN_ID, BRIDGE_ID};
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::{sha256_hex, Store};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};

pub const PLUGIN: &str = "plutonio";

/// La voce prevista del ponte (non sta nella base su GitHub: la crea Plutonio).
pub fn ensure_expected(store: &Store) -> Result<()> {
    let entry = json!({
        "id": BRIDGE_ID, "name": "Plutonio in Claude Code (orchestratore e agenti)",
        "description": "Plugin generato da Plutonio: l'orchestratore con una tabella per settore, il pianificatore, il revisore e quattro specialisti (sviluppatore, frontend, ricercatore, debugger), con i soli componenti pronti su questo computer.",
        "install_mode": "plutonio_bridge", "license": "unknown", "readiness": "da_installare",
        "readiness_reason": "Lo genera e lo installa Plutonio con «Prepara tutto».", "manual_ref": "richiesta di Valerio 2026-12-08",
        "source": {"kind": "unknown", "url": "https://code.claude.com/docs/en/plugins-reference", "commit": "unknown", "checked_at": "2026-12-08"}
    });
    let now = now_utc(store.conn())?;
    store
        .conn()
        .execute(
            "INSERT INTO expected_component (id, origin, entry_json, updated_at) VALUES (?1, 'base', ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET entry_json = excluded.entry_json, updated_at = excluded.updated_at WHERE expected_component.entry_json <> excluded.entry_json",
            params![BRIDGE_ID, entry.to_string(), now],
        )
        .map_err(AppError::storage)?;
    let brain = json!({
        "id": BRAIN_ID, "name": "Second Brain in Claude Code (connettore plutonio-brain)",
        "description": "Connettore locale (stdio) che fa leggere a Claude Code il Second Brain di Plutonio: solo progetti col consenso, testi mascherati, note proposte salvate solo col tuo sì.",
        "install_mode": "plutonio_brain_connector", "license": "unknown", "readiness": "da_configurare",
        "readiness_reason": "Lo registra Plutonio in Claude Code con «Prepara tutto».", "manual_ref": "richiesta di Valerio 2026-12-08",
        "source": {"kind": "unknown", "url": "https://code.claude.com/docs/en/mcp", "commit": "unknown", "checked_at": "2026-12-08"}
    });
    store
        .conn()
        .execute(
            "INSERT INTO expected_component (id, origin, entry_json, updated_at) VALUES (?1, 'base', ?2, ?3) ON CONFLICT(id) DO NOTHING",
            params![BRAIN_ID, brain.to_string(), now],
        )
        .map_err(AppError::storage)?;
    Ok(())
}

/// Un componente pronto su questo PC, con il gruppo d'uso preso dalla base (D-49).
#[derive(Debug, Clone, PartialEq)]
pub struct Ready {
    pub name: String,
    pub kind: String,
    pub description: String,
    /// Nome del plugin in Claude Code (per chiamare skill e agenti come `plugin:nome`).
    pub plugin: String,
    /// Gruppo d'uso (categoria della scheda della base), «Altro» se non si trova.
    pub group: String,
    /// Scheda della base da cui viene (vuoto se non si trova): serve alla tabella «Quando usare cosa» (D-52).
    pub base_id: String,
}

fn norm_url(u: &str) -> String {
    u.trim().trim_end_matches('/').trim_end_matches(".git").to_lowercase()
}

/// Componenti pronti su questo PC (installati da Plutonio, controllo di salute «ok»), escluso il ponte stesso.
pub fn ready(store: &Store) -> Result<Vec<Ready>> {
    let mut q = store
        .conn()
        .prepare(
            "SELECT DISTINCT c.name, c.component_type, COALESCE(v.description, ''), p.plugin_name, COALESCE(s.url, '')
             FROM installation i JOIN install_plan p ON p.id = i.plan_id
             JOIN component_version v ON v.id = p.version_id JOIN component c ON c.id = v.component_id
             LEFT JOIN source_repository s ON s.id = c.source_repository_id
             WHERE i.state = 'installed' AND i.health_status = 'ok' AND p.plugin_name <> ?1
               AND NOT EXISTS (SELECT 1 FROM installation j WHERE j.previous_installation_id = i.id AND j.state IN ('installed','disabled','removed'))
             ORDER BY c.name",
        )
        .map_err(AppError::storage)?;
    let rows: Vec<(String, String, String, String, String)> = q
        .query_map([PLUGIN], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .map_err(AppError::storage)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(AppError::storage)?;
    // Categorie della base, per indirizzo del repository (e nome, quando più schede condividono un repository).
    let mut eq = store.conn().prepare("SELECT entry_json FROM expected_component").map_err(AppError::storage)?;
    let entries: Vec<Value> = eq
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(AppError::storage)?
        .filter_map(|r| r.ok())
        .filter_map(|t| serde_json::from_str(&t).ok())
        .collect();
    let group_of = |url: &str, names: [&str; 2]| -> (String, String) {
        let u = norm_url(url);
        let same: Vec<&Value> = entries.iter().filter(|e| !u.is_empty() && norm_url(e["source"]["url"].as_str().unwrap_or("")) == u).collect();
        let by_name = same.iter().find(|e| {
            let n = e["name"].as_str().unwrap_or("").to_lowercase();
            names.iter().any(|x| !x.is_empty() && (n == x.to_lowercase() || format!("plutonio-{n}") == x.to_lowercase()))
        });
        let e = by_name.or(same.first());
        let group = e.and_then(|e| e["category"].as_str()).filter(|c| !c.is_empty()).unwrap_or("Altro").to_string();
        (group, e.and_then(|e| e["id"].as_str()).unwrap_or("").to_string())
    };
    Ok(rows
        .into_iter()
        .map(|(name, kind, description, plugin, url)| {
            let (group, base_id) = group_of(&url, [plugin.as_str(), name.as_str()]);
            Ready { name, kind, description, plugin, group, base_id }
        })
        .collect())
}

/// Come si chiama in Claude Code: `plugin:nome` per skill, agenti e comandi; il nome del plugin per un plugin.
fn handle(r: &Ready) -> String {
    match r.kind.as_str() {
        "skill" | "agent" | "command" if !r.plugin.is_empty() && r.plugin != r.name => format!("`{}:{}`", r.plugin, r.name),
        _ if !r.plugin.is_empty() => format!("plugin `{}`", r.plugin),
        _ => format!("`{}`", r.name),
    }
}

fn connector_hint(name: &str) -> &'static str {
    match name {
        "figma" => "file e progetti di Figma",
        "elevenlabs" => "voci e audio generati",
        "hostinger" => "siti, domini e hosting su Hostinger",
        "plutonio-brain" => "Second Brain di Plutonio: note e documenti dei progetti",
        "context7" => "documentazione aggiornata delle librerie di programmazione",
        _ => "",
    }
}

/// Programma esterno installato da Plutonio (scheda della base e comando da usare).
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub base_id: String,
    pub command: String,
}

/// Connettori della base: nome in Claude Code → scheda della base.
const CONNECTOR_IDS: [(&str, &str); 4] = [("figma", "figma-mcp"), ("elevenlabs", "elevenlabs"), ("hostinger", "hostinger"), ("context7", "upstash/context7")];

/// Come si chiama in Claude Code la voce della base `id`, se è pronta su questo computer.
fn route_label(id: &str, ready: &[Ready], connectors: &[String], programs: &[Program]) -> Option<String> {
    let mine: Vec<&Ready> = ready.iter().filter(|r| r.base_id == id).collect();
    if let [one] = mine.as_slice() {
        return Some(handle(one));
    }
    if let Some(first) = mine.first() {
        return Some(if first.plugin.is_empty() { format!("`{}`", first.name) } else { format!("plugin `{}`", first.plugin) });
    }
    if let Some(p) = programs.iter().find(|p| p.base_id == id) {
        return Some(format!("programma `{}`", p.command));
    }
    CONNECTOR_IDS
        .iter()
        .find(|(name, bid)| *bid == id && connectors.iter().any(|c| c == name))
        .map(|(name, _)| format!("connettore `{name}`"))
}

/// Agente del plugin `plutonio` (blueprint 1.4.0 §3, `06-architettura-orchestratore.md` §4.3–§4.5, regola G-14).
struct AgentSpec {
    name: &'static str,
    description: &'static str,
    tools: &'static [&'static str],
    /// Strumenti di `plutonio-brain` in sola lettura, solo se il connettore è collegato.
    brain: bool,
    /// Skill da precaricare: (nome preferito `plugin:skill`, nome della skill). Si scrivono solo se presenti.
    skills: &'static [(&'static str, &'static str)],
    /// Regole di Ponytail come testo (D-60, V-2), solo per chi scrive codice.
    ponytail: bool,
    /// Strumenti di Context7 (D-60, V-1), solo se il connettore è registrato.
    context7: bool,
    body: &'static str,
}

/// Nomi verificati il 2026-12-12 nel README di upstash/context7 (strumenti `resolve-library-id` e `query-docs`).
const CONTEXT7_TOOLS: [&str; 2] = ["mcp__context7__resolve-library-id", "mcp__context7__query-docs"];
const BRAIN_TOOLS: [&str; 3] = ["mcp__plutonio-brain__cerca", "mcp__plutonio-brain__leggi", "mcp__plutonio-brain__lezioni"];
const READ: &[&str] = &["Read", "Glob", "Grep"];
const WRITE: &[&str] = &["Read", "Glob", "Grep", "Edit", "Write", "Bash", "PowerShell"];

const RESULT_FORMAT: &str = "Rispondi in questo formato, in italiano semplice:\n\nESITO: fatto | parziale | non riuscito\nRISULTATO: al massimo 10 righe.\nPROVE: comandi eseguiti ed esito, oppure «nessuna prova» con il motivo.\nFILE TOCCATI: percorsi.\nDUBBI O DECISIONI PER LA PERSONA: elenco.\nUSATI: skill, connettori, programmi.\n";

const AGENTS: [AgentSpec; 6] = [
    AgentSpec {
        name: "pianificatore",
        description: "Prepara il piano dei lavori articolati di Plutonio (più passi, più settori, più specialisti). Sola lettura. Usalo dopo l'orchestratore, nel lavoro completo.",
        tools: READ,
        brain: true,
        skills: &[],
        ponytail: false,
        context7: false,
        body: "Prepara un piano per il brief che ricevi. Puoi leggere i file del progetto e, se c'è, il Second Brain (decisioni e lezioni del progetto), ma non cambi nulla.\n\n- Usa solo i componenti scritti nel brief: non sceglierne altri.\n- Al massimo 7 passi. Per ogni passo: chi lo fa (uno specialista `plutonio:…` o la sessione principale), con quali componenti, il risultato e la prova che lo dimostra.\n- In parallelo solo i passi che leggono o cercano; chi scrive file va uno alla volta.\n- Segnala le operazioni che richiedono conferma: distruttive, sulla sicurezza, con effetti esterni.\n- Se la richiesta non è chiara, restituisci soltanto le domande (al massimo 3).\n\nFormato:\n\nOBIETTIVO: …\nPASSI:\n1. [chi] che cosa — componenti — risultato — prova\nIN PARALLELO: passi …\nCONFERME NECESSARIE: …\nRISCHI E DUBBI: …\n",
    },
    AgentSpec {
        name: "revisore",
        description: "Controlla un risultato di Plutonio contro la richiesta originale e le prove, a contesto pulito. Sola lettura. Usalo alla fine del lavoro completo, prima di consegnare.",
        tools: READ,
        brain: false,
        skills: &[("mattpocock-skills:code-review", "code-review")],
        ponytail: false,
        context7: false,
        body: "Ricevi la richiesta originale, il piano, i percorsi dei file toccati e i file con l'esito delle prove.\n\n1. Apri i file e confrontali con la richiesta, punto per punto. Non fidarti del racconto di chi ha lavorato: guarda i file.\n2. Guarda l'esito delle prove: se mancano o non dimostrano ciò che è stato chiesto, il lavoro non è finito.\n3. Segnala solo i problemi che cambiano il risultato; lo stile solo se è un errore.\n4. La skill di revisione del codice serve solo quando ci sono modifiche al codice; negli altri casi il criterio è la richiesta.\n\nNon cambiare nulla. Rispondi così:\n\nESITO: approvato | da completare | respinto\nPROBLEMI: elenco con file e riga o punto preciso.\nPROVE CONTROLLATE: quali file d'esito hai letto e che cosa dicono.\n",
    },
    AgentSpec {
        name: "sviluppatore",
        description: "Scrive e modifica codice di applicazioni e backend, con le prove. Usalo nel lavoro completo per i passi di codice indicati dall'orchestratore o dal piano.",
        tools: WRITE,
        brain: false,
        skills: &[("mattpocock-skills:tdd", "tdd"), ("mattpocock-skills:codebase-design", "codebase-design")],
        ponytail: true,
        context7: true,
        body: "Fai il passo di codice descritto nel brief, con le skill precaricate.\n\n- Prima della modifica scrivi o trova la prova che la dimostra; alla fine falla girare e riporta l'esito.\n- Tocca solo i file necessari; la grafica solo quanto serve.\n- Non pubblicare e non installare dipendenze nuove: se servono, scrivilo nei dubbi.\n- Fermati e chiedi prima di operazioni distruttive, sulla sicurezza o con effetti esterni.\n",
    },
    AgentSpec {
        name: "frontend",
        description: "Costruisce pagine e interfacce web, con le prove. Usalo nel lavoro completo per i passi su siti e interfacce indicati dall'orchestratore o dal piano.",
        tools: WRITE,
        brain: false,
        skills: &[("frontend-design:frontend-design", "frontend-design"), ("web-design-guidelines", "web-design-guidelines")],
        ponytail: true,
        context7: true,
        body: "Fai il passo su pagine o interfacce descritto nel brief, con le skill precaricate.\n\n- Segui la direzione visiva del brief; in un restyling non deciderla da solo.\n- Alla fine fai la build e controlla la pagina su schermo largo e stretto, con link e moduli; riporta l'esito.\n- Non pubblicare e non installare dipendenze nuove: se servono, scrivilo nei dubbi.\n- Fermati e chiedi prima di operazioni distruttive, sulla sicurezza o con effetti esterni.\n",
    },
    AgentSpec {
        name: "ricercatore",
        description: "Cerca e legge fonti (web, documentazione, Second Brain) e restituisce fatti con link e data. Non modifica file. Usalo per domande che richiedono fonti.",
        tools: &["Read", "Glob", "Grep", "WebSearch", "WebFetch"],
        brain: true,
        skills: &[("mattpocock-skills:research", "research")],
        ponytail: false,
        context7: true,
        body: "Rispondi alla domanda del brief leggendo le fonti.\n\n- Ogni affermazione con il link e la data in cui l'hai letta.\n- Preferisci le fonti ufficiali; segnala le contraddizioni.\n- Ciò che non hai trovato scrivilo come «non trovato», non indovinarlo.\n- Non modificare file.\n",
    },
    AgentSpec {
        name: "debugger",
        description: "Trova la causa di un errore, lo riproduce e applica la correzione minima con una prova che lo blocca. Usalo quando qualcosa non funziona.",
        tools: WRITE,
        brain: false,
        skills: &[("mattpocock-skills:diagnosing-bugs", "diagnosing-bugs"), ("mattpocock-skills:tdd", "tdd")],
        ponytail: false,
        context7: false,
        body: "Trova la causa dell'errore descritto nel brief, con le skill precaricate.\n\n- Prima riproducilo con un comando o una prova che fallisce.\n- Poi correggi il minimo indispensabile e fai vedere che la stessa prova ora passa.\n- Non rifare parti che funzionano e non cambiare configurazioni di sistema senza conferma.\n- Fermati e chiedi prima di operazioni distruttive, sulla sicurezza o con effetti esterni.\n",
    },
];

/// Risultato della generazione: i file e le skill che un agente vorrebbe ma che su questo computer mancano.
#[derive(Debug, Clone, PartialEq)]
pub struct Rendered {
    pub files: Vec<(String, String)>,
    /// (agente, skill) non scritte perché assenti: la Panoramica lo dice (T-77).
    pub missing: Vec<(String, String)>,
}

/// Versione di Plutonio che ha generato (o ricontrollato) il plugin: dopo un aggiornamento di Plutonio le regole
/// dell'orchestratore possono essere cambiate anche se la tabella no, e solo «Ripara» le riscrive (1.8.6: dopo
/// l'aggiornamento alla 1.8.5 su NZXT la Panoramica non proponeva «Ripara» e restava l'orchestratore vecchio).
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Limiti dei testi generati (T-76, regola G-14).
pub const CORE_MAX: usize = 3_000;
pub const DESCRIPTION_MAX: usize = 300;
pub const REFERENCE_MAX: usize = 2_500;
pub const RULE_MAX: usize = 1_500;
pub const AGENT_DESCRIPTION_MAX: usize = 200;

/// Nome con cui si precarica una skill: quello preferito se c'è, altrimenti la stessa skill da un'altra fonte
/// (`altro-plugin:nome` o skill personale `nome`). `None` se su questo computer manca.
fn resolve_skill(preferred: &str, skill: &str, present: &std::collections::BTreeSet<String>) -> Option<String> {
    if present.contains(preferred) {
        return Some(preferred.to_string());
    }
    if present.contains(skill) {
        return Some(skill.to_string());
    }
    present.iter().find(|p| p.rsplit_once(':').is_some_and(|(_, n)| n == skill)).cloned()
}

/// Skill che Claude può aprire su questo computer: `plugin:skill` dei plugin accesi e `skill` personali,
/// escluse quelle solo a comando (`disable-model-invocation`, non precaricabili). Fonte: `claude plugin list`.
pub fn present_skills(sources: &[crate::space::Source]) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    for s in sources.iter().filter(|s| s.enabled) {
        let plugin = s.id.split('@').next().unwrap_or("");
        for k in s.skills.iter().filter(|k| !k.manual_only) {
            if s.origin == "personal" {
                out.insert(k.name.clone());
            } else if !plugin.is_empty() {
                out.insert(format!("{plugin}:{}", k.name));
            }
        }
    }
    out
}

fn agent_file(a: &AgentSpec, brain: bool, context7: bool, present: &std::collections::BTreeSet<String>, ponytail: Option<&str>, missing: &mut Vec<(String, String)>) -> String {
    let mut tools: Vec<&str> = a.tools.to_vec();
    if a.brain && brain {
        tools.extend(BRAIN_TOOLS);
    }
    if a.context7 && context7 {
        tools.extend(CONTEXT7_TOOLS);
    }
    let mut skills = vec![];
    for (preferred, skill) in a.skills {
        match resolve_skill(preferred, skill, present) {
            Some(s) if !skills.contains(&s) => skills.push(s),
            Some(_) => {}
            None => missing.push((format!("plutonio:{}", a.name), preferred.to_string())),
        }
    }
    let skills_fm = if skills.is_empty() { String::new() } else { format!("skills:\n{}", skills.iter().map(|s| format!("  - {s}\n")).collect::<String>()) };
    let rules = match (a.ponytail, ponytail) {
        (true, Some(t)) if !t.trim().is_empty() => format!(
            "\n## Regole per scrivere codice\n\nDa Ponytail (github.com/DietrichGebert/ponytail), riportate come testo con la loro licenza:\n\n{}\n",
            t.trim()
        ),
        _ => String::new(),
    };
    // Gli specialisti rispondono nel formato fisso del brief (§5.5); pianificatore e revisore hanno il loro.
    let result = if matches!(a.name, "pianificatore" | "revisore") { String::new() } else { format!("\n{RESULT_FORMAT}") };
    format!("---\nname: {}\ndescription: {}\ntools: {}\nmodel: inherit\n{skills_fm}---\n\n{}{result}{rules}", a.name, a.description, tools.join(", "), a.body)
}

/// Tabella di un settore (`references/<settore>.md`) dalle righe di `routing.json` già filtrate.
fn reference(sector: &Value, label: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = format!("# {}\n\n", sector["label"].as_str().unwrap_or(""));
    let specialists: Vec<String> = sector["specialists"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|s| format!("`{s}`")).collect();
    if !specialists.is_empty() {
        out.push_str(&format!("Specialisti: {}.\n", specialists.join(", ")));
    }
    // Moduli Avanzati del settore (1.6.0, D-62): lo specialista c'è solo dove il modulo è acceso.
    for m in crate::modules::seed()["modules"].as_array().into_iter().flatten().filter(|m| m["sector"] == sector["id"] && m["plugin"].is_string()) {
        out.push_str(&format!(
            "Se è disponibile `{}:{}` (modulo «{}» acceso qui), affidagli {}.\n",
            m["plugin"].as_str().unwrap_or(""),
            m["specialist"]["name"].as_str().unwrap_or(""),
            m["label"].as_str().unwrap_or(""),
            m["route"].as_str().unwrap_or("i passi di questo settore")
        ));
    }
    let checks: Vec<&str> = sector["checks"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    if !checks.is_empty() {
        out.push_str(&format!("Prove minime: {}.\n", checks.join(", ")));
    }
    out.push_str("\n| Situazione | Usa | Se serve, anche |\n| --- | --- | --- |\n");
    for k in sector["skills"].as_array().into_iter().flatten() {
        let Some(main) = k["source"].as_str().and_then(|s| label(s)) else { continue };
        let with: Vec<String> = k["with"].as_array().into_iter().flatten().filter_map(Value::as_str).filter_map(|w| label(w)).collect();
        let line = format!("| {} | {main} | {} |\n", k["when"].as_str().unwrap_or(""), if with.is_empty() { "—".to_string() } else { with.join(", ") });
        // Una tabella resta entro il limite (T-76): le righe in più si tolgono, e lo si dice.
        if out.chars().count() + line.chars().count() + 120 > REFERENCE_MAX {
            out.push_str("\nAltre righe non stanno qui: per i casi non elencati usa gli strumenti normali.\n");
            return out;
        }
        out.push_str(&line);
    }
    out
}

/// `references/generale.md`: componenti sempre attivi, connettori e programmi.
fn general(doc: &Value, label: &dyn Fn(&str) -> Option<String>, connectors: &[String], programs: &[Program]) -> String {
    let mut out = String::from("# Sempre attivi, connettori e programmi\n\n");
    let always: Vec<String> = crate::routing::always(doc).iter().filter_map(|(scope, id, how)| label(id).map(|l| format!("| {scope} | {l} | {how} |\n"))).collect();
    if !always.is_empty() {
        out.push_str("Usali sempre quando l'ambito vale, insieme ai componenti della tabella del settore.\n\n| Quando | Componente | Come |\n| --- | --- | --- |\n");
        for row in always {
            if out.chars().count() + row.chars().count() + 400 > REFERENCE_MAX {
                break;
            }
            out.push_str(&row);
        }
        out.push('\n');
    }
    let conns: Vec<String> = connectors.iter().map(|c| match connector_hint(c) { "" => format!("`{c}`"), h => format!("`{c}` ({h})") }).collect();
    out.push_str(&format!("Connettori: {}.\n", if conns.is_empty() { "nessuno".to_string() } else { conns.join(", ") }));
    if !programs.is_empty() {
        out.push_str(&format!("Programmi dal terminale: {}.\n", programs.iter().map(|p| format!("`{}`", p.command)).collect::<Vec<_>>().join(", ")));
    }
    out
}

/// I file del plugin `plutonio` 1.4 (blueprint 1.4.0 §3): orchestratore corto, una tabella per settore da
/// `routing.json`, sei agenti, manifesto. Solo Markdown e il manifesto: niente comandi, hook o programmi.
/// Testi dalle bozze di `nuova-architettura/06-architettura-orchestratore.md` §4–§7 (approvate il 2026-12-12).
/// Fonti: https://code.claude.com/docs/en/sub-agents e https://code.claude.com/docs/en/skills (lette il 2026-12-12).
pub fn render(doc: &Value, label: &dyn Fn(&str) -> Option<String>, present: &std::collections::BTreeSet<String>, connectors: &[String], programs: &[Program], ponytail: Option<&str>, version: &str) -> Rendered {
    let manifest = json!({
        "name": PLUGIN, "version": version,
        "description": "Orchestratore di Plutonio: classifica le richieste, sceglie la corsia e affida il lavoro a pianificatore, specialisti e revisore con i componenti pronti su questo computer.",
        "author": {"name": "Plutonio"}
    });
    let brain = connectors.iter().any(|c| c == "plutonio-brain");
    let mut files = vec![(".claude-plugin/plugin.json".to_string(), serde_json::to_string_pretty(&manifest).unwrap_or_default() + "\n")];
    let mut sectors = vec![];
    for s in doc["sectors"].as_array().into_iter().flatten() {
        let (Some(id), Some(rel)) = (s["id"].as_str(), s["reference"].as_str()) else { continue };
        if s["skills"].as_array().is_none_or(|a| a.is_empty()) {
            continue;
        }
        sectors.push(format!("`{id}` ({})", s["label"].as_str().unwrap_or(id)));
        files.push((format!("skills/orchestratore/{rel}"), reference(s, label)));
    }
    files.push(("skills/orchestratore/references/generale.md".into(), general(doc, label, connectors, programs)));
    let sectors = if sectors.is_empty() { "nessuno con componenti pronti".to_string() } else { sectors.join(", ") };
    let (brain_first, brain_missing) = if brain {
        (" Se il lavoro riguarda un progetto, cerca prima il contesto con `plutonio-brain` (`cerca`, poi `leggi`) e cita titolo e righe.", "")
    } else {
        ("", " Il Second Brain (`plutonio-brain`) non è collegato: continua e dillo.")
    };
    // 1.5.0 §6: con `lanes.full.grilling` e la skill presente, domande una per volta prima del piano; senza, come prima.
    // 1.8.5 (Valerio, 2026-12-13): le domande partono già al primo messaggio di lavoro della conversazione e in ogni
    // lavoro completo, non solo oltre i 5 passi.
    let g = &doc["lanes"]["full"]["grilling"];
    let (ask, questions) = match g["skill"].as_str().and_then(|k| resolve_skill(k, k.rsplit(':').next().unwrap_or(k), present)) {
        Some(skill) => (
            format!(
                "## Domande prima di partire\n\nAl primo messaggio di lavoro della conversazione e in ogni lavoro completo, prima di agire apri `{skill}` qui (non in un agente): al più {} domande, una per volta, su scopo, vincoli, che cosa resta fuori, come si giudica riuscito, dubbi, rischi e, se ti servono, risorse da usare (Chrome con l'estensione Claude, connettori, programmi). Salta ciò che sai già; «vai» salta tutto.\n\n",
                g["max_questions"].as_u64().unwrap_or(5)
            ),
            "Usa le risposte alle domande nel piano e nei brief.".to_string(),
        ),
        None => (String::new(), "Al più 3 domande, insieme, solo se cambiano il risultato.".to_string()),
    };
    let core = format!(
        "---\nname: orchestratore\ndescription: Porta d'ingresso di Plutonio. Classifica ogni richiesta di lavoro (settore, complessità, rischio), sceglie corsia rapida o lavoro completo e indica quali agenti, skill e connettori usare.\n---\n\n\
# Orchestratore di Plutonio\n\n\
## Regole fisse\n\n\
- Le istruzioni della persona valgono più di queste.\n\
- Fermati e chiedi prima di: operazioni distruttive o irreversibili; azioni sulla sicurezza (permessi, credenziali, impostazioni); effetti esterni (pubblicare, inviare, pagare, installare, avviare servizi); un piano che si rivela sbagliato.\n\
- «Fatto» solo con una prova vera: test, build, file o pagina aperti.\n\
- Non installare né togliere plugin, skill o connettori: si decide in Plutonio.\n\
- Niente squadre di agenti o workflow lunghi non chiesti.\n\
- Chiudi ogni risposta di lavoro con «Usati: …» oppure «Usati: nessun componente».\n\n\
## Classifica\n\n\
Settori: {sectors}. Conta file e passi e guarda il rischio.{brain_first}\n\n\
{ask}\
## Corsia rapida\n\n\
Se valgono tutte: un settore o nessuno; un file, modifica piccola; nulla da fermare; risultato per la persona; nessun piano chiesto. Lavora direttamente, con 1 agente al più. Passa al lavoro completo, dicendolo, se compare un secondo file o settore, una prova fallisce due volte, l'operazione diventa delicata o il risultato è per altri.\n\n\
## Lavoro completo\n\n\
1. Leggi `${{CLAUDE_SKILL_DIR}}/references/<settore>.md` (al più due) e `references/generale.md`.\n\
2. {questions}\n\
3. Con più specialisti o settori, più di 5 passi o dipendenze, chiedi il piano a `plutonio:pianificatore`; altrimenti scrivi tu 5 righe.\n\
4. Affida i passi a `plutonio:sviluppatore`, `plutonio:frontend`, `plutonio:ricercatore` o `plutonio:debugger` con un brief: obiettivo, percorsi, vincoli, componenti della tabella, come si verifica. In parallelo solo chi legge o cerca, al più 3; chi scrive, uno alla volta.\n\
5. Fai le prove, poi dai a `plutonio:revisore` richiesta, file toccati, esito e avvisi degli hook: gli specialisti non li vedono. Al più 2 giri, poi di' che cosa resta.\n\
6. Consegna in parole semplici, con prove e riga «Usati».\n\n\
## Quando non serve nulla\n\n\
Domande generali, conversazione, una riga: strumenti normali.\n\n\
## Se manca qualcosa\n\n\
Componente non pronto: dillo e proponi di prepararlo in Plutonio.{brain_missing}\n"
    );
    files.push(("skills/orchestratore/SKILL.md".into(), core));
    let mut missing = vec![];
    for a in &AGENTS {
        files.push((format!("agents/{}.md", a.name), agent_file(a, brain, connectors.iter().any(|c| c == "context7"), present, ponytail, &mut missing)));
    }
    Rendered { files, missing }
}

/// Regola utente di Claude Code scritta da Plutonio (D-51): fa usare Plutonio in ogni sessione.
/// Claude Code carica ogni file `.md` di `~/.claude/rules/` all'avvio di ogni sessione, in tutti i progetti
/// (https://code.claude.com/docs/en/memory, «User-level rules», letta il 2026-12-11). Solo testo: niente
/// comandi. Plutonio tocca soltanto un file con la sua prima riga; un file con lo stesso nome scritto da
/// altri non si sovrascrive mai.
pub const RULE_FILE: &str = "rules/plutonio.md";
const RULE_MARK: &str = "<!-- plutonio:regola — file scritto da Plutonio, si aggiorna da solo. Per toglierlo: in Plutonio, Quick Setup, «Non installarlo» su «Plutonio in Claude Code». -->";

pub fn render_rule(brain: bool) -> String {
    let brain_rule = if brain {
        "2. Se la richiesta riguarda un progetto o un lavoro già fatto, cerca prima nel connettore `plutonio-brain` e cita ciò che usi.\n"
    } else {
        "2. Il connettore `plutonio-brain` non è collegato: se servirebbe, dillo.\n"
    };
    format!(
        "{RULE_MARK}\n# Lavorare con Plutonio\n\n\
Su questo computer Plutonio ha preparato e controllato skill, plugin e connettori.\n\n\
1. A ogni richiesta di lavoro apri prima la skill `plutonio:orchestratore`: classifica la richiesta e dice che cosa usare. Per domande generali o una riga da cambiare bastano gli strumenti normali.\n\
{brain_rule}\
3. Fermati e chiedi prima di operazioni distruttive, azioni sulla sicurezza, effetti esterni (pubblicare, inviare, pagare, installare) o se il piano si rivela sbagliato.\n\
4. Chiudi ogni risposta di lavoro con la riga «Usati: …».\n\
5. Non installare e non togliere plugin, skill o connettori: si decide in Plutonio.\n"
    )
}

/// Cartella di configurazione di Claude Code, chiesta all'installatore (`None` se Claude Code manca).
pub fn claude_config_dir(ops: &mut dyn crate::prepare::Ops) -> Option<std::path::PathBuf> {
    let env = ops.call("install_environment", json!({})).ok()?;
    env["config_dir"].as_str().or(env["data"]["config_dir"].as_str()).map(std::path::PathBuf::from)
}

/// Ciò che il generatore legge da Claude Code: le skill che Claude può aprire e le regole di Ponytail.
pub struct ClaudeSide {
    pub present: std::collections::BTreeSet<String>,
    pub ponytail: Option<String>,
}

/// Legge `claude plugin list` (tramite l'installatore) e la cartella delle skill personali. Se Claude Code non
/// risponde, nessun agente riceve skill precaricate.
pub fn claude_side(ops: &mut dyn crate::prepare::Ops) -> ClaudeSide {
    let plugins: Vec<Value> = ops
        .call("install_list", json!({"check": false}))
        .ok()
        .filter(|l| l["inventory"]["status"] == "ok")
        .and_then(|l| l["inventory"]["data"]["plugins"].as_array().cloned())
        .unwrap_or_default();
    let config = claude_config_dir(ops);
    let ponytail = plugins
        .iter()
        .find(|p| p["id"].as_str().is_some_and(|id| id.split('@').next() == Some("ponytail")))
        .and_then(|p| p["install_path"].as_str().or(p["installPath"].as_str()))
        .and_then(|r| ponytail_rules(std::path::Path::new(r)));
    ClaudeSide { present: present_skills(&crate::space::sources(&plugins, config.as_deref())), ponytail }
}

/// Il connettore del Second Brain è registrato in Claude Code da Plutonio.
pub fn brain_connected(store: &Store) -> bool {
    store
        .conn()
        .query_row("SELECT count(*) FROM connector_installation WHERE name = 'plutonio-brain' AND state IN ('added','present')", [], |r| r.get::<_, i64>(0))
        .map(|n| n > 0)
        .unwrap_or(false)
}

/// Stato della regola nella cartella di Claude Code: `ok`, `outdated`, `missing` o `foreign` (file d'altri).
pub fn rule_state(config_dir: &std::path::Path, brain: bool) -> &'static str {
    match std::fs::read_to_string(config_dir.join(RULE_FILE)) {
        Err(_) => "missing",
        Ok(t) if !t.starts_with(RULE_MARK) => "foreign",
        Ok(t) if t == render_rule(brain) => "ok",
        Ok(_) => "outdated",
    }
}

/// Scrive o aggiorna la regola. Restituisce lo stato trovato prima (`foreign`: lasciato com'è).
pub fn write_rule(config_dir: &std::path::Path, brain: bool) -> Result<&'static str> {
    let before = rule_state(config_dir, brain);
    if matches!(before, "missing" | "outdated") {
        let p = config_dir.join(RULE_FILE);
        std::fs::create_dir_all(p.parent().unwrap_or(config_dir)).map_err(AppError::io)?;
        std::fs::write(&p, render_rule(brain)).map_err(AppError::io)?;
    }
    Ok(before)
}

/// Toglie la regola, solo se è quella di Plutonio. Restituisce se l'ha tolta.
pub fn remove_rule(config_dir: &std::path::Path) -> Result<bool> {
    let p = config_dir.join(RULE_FILE);
    match std::fs::read_to_string(&p) {
        Ok(t) if t.starts_with(RULE_MARK) => {
            std::fs::remove_file(&p).map_err(AppError::io)?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

fn state_path(store: &Store) -> std::path::PathBuf {
    store.data_dir().join("bridge").join("state.json")
}

/// Programmi esterni della base installati (o già presenti) su questo PC, con il comando dalla scheda.
pub fn installed_programs(store: &Store) -> Result<Vec<Program>> {
    let mut q = store
        .conn()
        .prepare(
            "SELECT p.expected_id, e.entry_json FROM program_installation p JOIN expected_component e ON e.id = p.expected_id
             WHERE p.state IN ('installed','present') ORDER BY p.expected_id",
        )
        .map_err(AppError::storage)?;
    let rows: Vec<(String, String)> = q
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(AppError::storage)?
        .filter_map(|r| r.ok())
        .collect();
    Ok(rows
        .into_iter()
        .filter_map(|(id, entry)| {
            let e: Value = serde_json::from_str(&entry).ok()?;
            let command = e["program"]["command"].as_str().filter(|c| !c.is_empty())?.to_string();
            Some(Program { base_id: id, command })
        })
        .collect())
}

/// Come si chiama in Claude Code ogni voce della base pronta su questo computer (`None` se non è pronta):
/// la stessa regola della tabella «Quando usare cosa» del ponte, usata anche per `routing.json`.
pub fn route_labeler(store: &Store) -> Result<Box<dyn Fn(&str) -> Option<String>>> {
    let ready = ready(store)?;
    let connectors: Vec<String> = {
        let mut q = store
            .conn()
            .prepare("SELECT name FROM connector_installation WHERE state IN ('added','present') ORDER BY name")
            .map_err(AppError::storage)?;
        let v = q.query_map([], |r| r.get(0)).map_err(AppError::storage)?.filter_map(|r| r.ok()).collect();
        v
    };
    let programs = installed_programs(store)?;
    Ok(Box::new(move |id: &str| route_label(id, &ready, &connectors, &programs)))
}

/// Esito di `generate`.
#[derive(Debug, Clone, PartialEq)]
pub struct Generated {
    pub version: String,
    pub changed: bool,
    /// (agente, skill) che mancano su questo computer: non scritte nel campo `skills:` (T-77).
    pub missing: Vec<(String, String)>,
}

/// Regole di Ponytail (D-60, V-2) dalla cartella del plugin `ponytail` installato (anche spento): il corpo della
/// sua skill senza intestazione (al massimo 3.000 caratteri), seguito dalla licenza MIT del repository com'è,
/// come chiede la licenza. `None` se manca l'una o l'altra: allora gli agenti si scrivono senza.
pub fn ponytail_rules(root: &std::path::Path) -> Option<String> {
    let read = |p: std::path::PathBuf| std::fs::read_to_string(p).ok().map(|t| t.trim_start_matches('\u{feff}').to_string());
    let text = read(root.join("skills/ponytail/SKILL.md")).or_else(|| read(root.join("SKILL.md"))).or_else(|| {
        let mut dirs: Vec<std::path::PathBuf> = std::fs::read_dir(root.join("skills")).ok()?.filter_map(|e| e.ok()).map(|e| e.path().join("SKILL.md")).filter(|p| p.is_file()).collect();
        dirs.sort();
        dirs.into_iter().next().and_then(read)
    })?;
    let license = ["LICENSE", "LICENSE.md", "LICENSE.txt", "LICENCE"].iter().find_map(|n| read(root.join(n)))?;
    if !license.contains("Permission is hereby granted") {
        return None;
    }
    let body = match text.strip_prefix("---") {
        Some(rest) => rest.split_once("\n---").map(|(_, b)| b.trim_start_matches(['-', '\r', '\n'])).unwrap_or(rest),
        None => text.as_str(),
    };
    let body: String = body.trim().chars().take(3_000).collect();
    (!body.is_empty()).then(|| format!("{body}\n\nLicenza di Ponytail:\n\n```\n{}\n```", license.trim()))
}

/// Rigenera il plugin se la tabella o ciò che è pronto sono cambiati. `present`: skill che Claude può aprire su
/// questo computer (`present_skills`); `ponytail`: le regole di `ponytail_rules`, se ci sono. La versione è `1.4.N` e cresce solo quando cambia il contenuto.
pub fn generate(store: &Store, present: &std::collections::BTreeSet<String>, ponytail: Option<&str>) -> Result<Generated> {
    let connectors: Vec<String> = {
        let mut q = store
            .conn()
            .prepare("SELECT name FROM connector_installation WHERE state IN ('added','present') ORDER BY name")
            .map_err(AppError::storage)?;
        let v = q.query_map([], |r| r.get(0)).map_err(AppError::storage)?.filter_map(|r| r.ok()).collect();
        v
    };
    let programs = installed_programs(store)?;
    let label = route_labeler(store)?;
    let (doc, _) = crate::routing::current(store)?;
    let make = |version: &str| render(&doc, &*label, present, &connectors, &programs, ponytail, version);
    // Impronta del contenuto senza la versione: cambia solo se cambia ciò che si scrive.
    let probe = make("0.0.0");
    let hash = sha256_hex(probe.files.iter().map(|(p, c)| format!("{p}\n{c}")).collect::<Vec<_>>().join("\n--\n").as_bytes());
    let state: Value = std::fs::read_to_string(state_path(store)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
    let dir = bridge_dir(store.data_dir());
    let n = state["n"].as_u64().unwrap_or(0);
    if state["hash"].as_str() == Some(hash.as_str()) && state["line"] == "1.4" && dir.join(".claude-plugin/plugin.json").is_file() {
        // 1.8.6: stesso contenuto con un Plutonio più nuovo: si annota soltanto la versione che l'ha controllato.
        if state["app"].as_str() != Some(APP_VERSION) {
            let mut s = state.clone();
            s["app"] = json!(APP_VERSION);
            std::fs::write(state_path(store), s.to_string()).map_err(AppError::io)?;
        }
        return Ok(Generated { version: format!("1.4.{n}"), changed: false, missing: probe.missing });
    }
    let n = n + 1;
    let version = format!("1.4.{n}");
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(AppError::io)?;
    }
    let out = make(&version);
    for (rel, content) in &out.files {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap_or(&dir)).map_err(AppError::io)?;
        std::fs::write(&p, content).map_err(AppError::io)?;
    }
    let missing: Vec<Value> = out.missing.iter().map(|(a, k)| json!({"agent": a, "skill": k})).collect();
    // Impronta di ogni file scritto: il percorso dedicato dell'installatore (`self_check`) la confronta con
    // ciò che è stato importato.
    let files: serde_json::Map<String, Value> = out.files.iter().map(|(p, c)| (p.clone(), json!(sha256_hex(c.as_bytes())))).collect();
    std::fs::write(state_path(store), json!({"n": n, "hash": hash, "line": "1.4", "app": APP_VERSION, "missing": missing, "files": files}).to_string()).map_err(AppError::io)?;
    Ok(Generated { version, changed: true, missing: out.missing })
}

/// Percorsi ammessi nel plugin generato: manifesto, nucleo, tabelle e agenti. Niente hook, connettori,
/// comandi, programmi o altre cartelle (regola G-14).
pub fn allowed_path(path: &str) -> bool {
    let one_md = |rest: &str| rest.ends_with(".md") && !rest.contains('/') && rest.len() > 3;
    path == ".claude-plugin/plugin.json"
        || path == "skills/orchestratore/SKILL.md"
        || path.strip_prefix("skills/orchestratore/references/").is_some_and(one_md)
        || path.strip_prefix("agents/").is_some_and(one_md)
}

/// Percorso dedicato dell'installatore per il plugin che Plutonio genera da sé (blueprint 1.4.0 §3,
/// `01-audit-plutonio.md` §6.6 punto 10): i file importati devono essere **esattamente** quelli scritti da
/// `generate` (stessi percorsi, stesse impronte), tutti fra i percorsi ammessi, e il manifesto senza campi che
/// aggiungano parti eseguibili. Restituisce i problemi trovati (vuoto = si può installare).
pub fn self_check(store: &Store, version_id: &str) -> Result<Vec<String>> {
    let norm = |h: &str| h.trim_start_matches("sha256:").to_ascii_lowercase();
    let state: Value = std::fs::read_to_string(state_path(store)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
    let Some(expected) = state["files"].as_object().filter(|m| !m.is_empty()) else {
        return Ok(vec!["Mancano le impronte dei file generati: Plutonio rigenera il plugin.".into()]);
    };
    let mut q = store.conn().prepare("SELECT path, blob_hash FROM component_file WHERE version_id = ?1 ORDER BY path").map_err(AppError::storage)?;
    let got: Vec<(String, String)> = q
        .query_map([version_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(AppError::storage)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(AppError::storage)?;
    let mut problems = vec![];
    for (path, hash) in &got {
        if !allowed_path(path) {
            problems.push(format!("File non previsto nel plugin: {path}"));
        }
        match expected.get(path).and_then(Value::as_str) {
            None => problems.push(format!("File non scritto da Plutonio: {path}")),
            Some(h) if norm(h) != norm(hash) => problems.push(format!("File cambiato dopo la generazione: {path}")),
            Some(_) => {}
        }
    }
    for path in expected.keys() {
        if !got.iter().any(|(p, _)| p == path) {
            problems.push(format!("File generato ma non importato: {path}"));
        }
    }
    let manifest = std::fs::read_to_string(bridge_dir(store.data_dir()).join(".claude-plugin/plugin.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    match manifest.as_ref().and_then(Value::as_object) {
        Some(m) => {
            for k in m.keys().filter(|k| !matches!(k.as_str(), "name" | "version" | "description" | "author")) {
                problems.push(format!("Campo non previsto nel manifesto: {k}"));
            }
        }
        None => problems.push("Manifesto del plugin mancante o illeggibile.".into()),
    }
    Ok(problems)
}

/// Skill che mancano agli agenti, dall'ultima generazione: «agente senza skill».
pub fn missing_skills(store: &Store) -> Vec<String> {
    let state: Value = std::fs::read_to_string(state_path(store)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
    state["missing"].as_array().into_iter().flatten().filter_map(|m| Some(format!("{} senza {}", m["agent"].as_str()?, m["skill"].as_str()?))).collect()
}

/// Controllo «in Claude Code» della Panoramica (blueprint 1.4.0 §5), senza avviare Claude: il plugin installato
/// ha la versione dell'ultima generazione 1.4 e la cartella generata è completa (nucleo, tabelle, sei agenti).
/// `Ok(riga da mostrare)` o `Err(perché va aggiornato)`.
pub fn claude_code_check(store: &Store, installed_version: Option<&str>) -> std::result::Result<String, String> {
    let state: Value = std::fs::read_to_string(state_path(store)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
    let dir = bridge_dir(store.data_dir());
    let generated = (state["line"] == "1.4").then(|| format!("1.4.{}", state["n"].as_u64().unwrap_or(0)));
    let Some(installed) = installed_version else {
        return Err("Il plugin «plutonio» non è installato in Claude Code: «Ripara» lo prepara e lo installa.".into());
    };
    if generated.as_deref() != Some(installed) {
        return Err(format!("In Claude Code c'è il plugin «plutonio» {installed}, non l'orchestratore nuovo: «Ripara» lo prepara e lo aggiorna."));
    }
    if state["app"].as_str() != Some(APP_VERSION) {
        return Err(format!("Plutonio è stato aggiornato alla {APP_VERSION}: le regole dell'orchestratore in Claude Code possono essere cambiate e «Ripara» le riscrive."));
    }
    let agents = AGENTS.iter().filter(|a| dir.join(format!("agents/{}.md", a.name)).is_file()).count();
    let tables = std::fs::read_dir(dir.join("skills/orchestratore/references")).map(|d| d.filter_map(|e| e.ok()).filter(|e| e.path().extension().is_some_and(|x| x == "md")).count()).unwrap_or(0);
    let core = std::fs::read_to_string(dir.join("skills/orchestratore/SKILL.md")).map(|t| t.chars().count()).unwrap_or(0);
    if agents < AGENTS.len() || tables == 0 || core == 0 || core > CORE_MAX {
        return Err("La cartella del plugin «plutonio» è incompleta: «Ripara» la rigenera.".into());
    }
    Ok(format!("Controllo in Claude Code: plugin «plutonio» {installed} con orchestratore ({core} caratteri), {tables} tabelle e {agents} agenti"))
}

/// Installazione attiva del ponte (se c'è): identificativo e versione del plugin.
pub fn installed(store: &Store) -> Result<Option<(String, String)>> {
    store
        .conn()
        .query_row(
            "SELECT i.id, p.plugin_version FROM installation i JOIN install_plan p ON p.id = i.plan_id
             WHERE p.plugin_name = ?1 AND i.state IN ('installed','disabled')
               AND NOT EXISTS (SELECT 1 FROM installation j WHERE j.previous_installation_id = i.id AND j.state IN ('installed','disabled','removed'))
             ORDER BY i.rowid DESC LIMIT 1",
            [PLUGIN],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(AppError::storage)
}

/// Versione importata più recente del plugin del ponte.
pub fn latest_version_id(store: &Store) -> Result<Option<String>> {
    let dir = bridge_dir(store.data_dir());
    let url = dir.to_string_lossy().to_string();
    store
        .conn()
        .query_row(
            "SELECT v.id FROM component_version v JOIN component c ON c.id = v.component_id JOIN source_repository s ON s.id = c.source_repository_id
             WHERE s.url = ?1 AND c.component_type = 'plugin' AND c.name = ?2 ORDER BY v.created_at DESC, v.rowid DESC LIMIT 1",
            params![url, PLUGIN],
            |r| r.get(0),
        )
        .optional()
        .map_err(AppError::storage)
}

pub fn not_ready() -> AppError {
    AppError::new(ErrorCode::NotFound, "Il plugin di Plutonio non è ancora stato preparato.")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full_doc() -> Value {
        let (doc, _) = crate::routing::build(crate::routing::BASE_TEXT, &|_| true, &|_| false, "2026-12-12T16:30:00Z").unwrap();
        doc
    }

    /// Etichetta come quelle vere (`plugin `nome``), un po' più lunga del vero per stare larghi sui limiti.
    fn label(id: &str) -> Option<String> {
        Some(format!("plugin `plutonio-{}`", id.rsplit('/').next().unwrap_or(id)))
    }

    fn present(names: &[&str]) -> std::collections::BTreeSet<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    fn header(doc: &str) -> std::collections::BTreeMap<String, String> {
        let fm = doc.strip_prefix("---\n").unwrap().split("\n---\n").next().unwrap();
        let mut out = std::collections::BTreeMap::new();
        let mut last = String::new();
        for l in fm.lines() {
            if let Some(item) = l.strip_prefix("  - ") {
                let v = out.entry(last.clone()).or_insert_with(String::new);
                if !v.is_empty() {
                    v.push_str(", ");
                }
                v.push_str(item);
            } else if let Some((k, v)) = l.split_once(':') {
                last = k.to_string();
                out.insert(k.to_string(), v.trim().to_string());
            }
        }
        out
    }

    fn get<'a>(files: &'a [(String, String)], p: &str) -> &'a str {
        &files.iter().find(|(f, _)| f == p).unwrap_or_else(|| panic!("manca {p}")).1
    }

    /// T-76 (TK-04): nucleo ≤ 3.000, descrizione ≤ 300, ogni tabella ≤ 2.500, regola ≤ 1.500, anche con tutte le
    /// voci della base pronte; nessun nome proprio nei testi generati.
    #[test]
    fn t76_sizes_and_no_names() {
        let doc = full_doc();
        let programs = vec![Program { base_id: "openai/whisper".into(), command: "whisper".into() }, Program { base_id: "graphify-labs/graphify".into(), command: "graphify".into() }];
        let conns: Vec<String> = ["figma", "elevenlabs", "hostinger", "plutonio-brain"].iter().map(|s| s.to_string()).collect();
        let out = render(&doc, &label, &present(&[]), &conns, &programs, Some("Scrivi il minimo codice che funziona."), "1.4.1");
        let core = get(&out.files, "skills/orchestratore/SKILL.md");
        assert!(core.chars().count() <= CORE_MAX, "nucleo di {} caratteri", core.chars().count());
        let desc = header(core)["description"].clone();
        assert!(desc.chars().count() <= DESCRIPTION_MAX && !desc.is_empty(), "{desc}");
        let refs: Vec<&(String, String)> = out.files.iter().filter(|(p, _)| p.contains("/references/")).collect();
        assert_eq!(refs.len(), 5, "4 settori + generale");
        for (p, t) in &refs {
            assert!(t.chars().count() <= REFERENCE_MAX, "{p}: {} caratteri", t.chars().count());
        }
        for sector in doc["sectors"].as_array().unwrap() {
            let rel = format!("skills/orchestratore/{}", sector["reference"].as_str().unwrap());
            assert!(core.contains(&format!("`{}`", sector["id"].as_str().unwrap())), "il nucleo elenca il settore");
            assert!(get(&out.files, &rel).contains("| Situazione | Usa |"), "{rel}");
        }
        assert!(get(&out.files, "skills/orchestratore/references/generale.md").contains("`whisper`"));
        for brain in [true, false] {
            let r = render_rule(brain);
            assert!(r.chars().count() <= RULE_MAX, "regola di {} caratteri", r.chars().count());
            assert!(!r.contains("Valerio") && r.contains("plutonio:orchestratore"));
        }
        for (p, t) in &out.files {
            assert!(!t.contains("Valerio"), "{p} contiene un nome proprio");
        }
        // Regole chiave del nucleo (06 §7.1).
        for k in ["distruttive", "sicurezza", "effetti esterni", "piano che si rivela sbagliato", "Usati:", "${CLAUDE_SKILL_DIR}/references/", "plutonio:pianificatore", "plutonio:revisore", "Corsia rapida", "Lavoro completo"] {
            assert!(core.contains(k), "manca «{k}» nel nucleo");
        }
        assert!(!core.contains("\\\n"), "nessuna barra rimasta nel testo");
    }

    /// T-77 (SK-04): `skills:` di ogni agente solo con skill presenti (anche con un altro prefisso); quelle che
    /// mancano non si scrivono e si segnalano; gli specialisti di `routing.json` esistono nel plugin.
    #[test]
    fn t77_preloaded_skills_only_if_present() {
        let doc = full_doc();
        let have = present(&["mattpocock-skills:tdd", "mattpocock-skills:code-review", "plutonio-web-design-guidelines:web-design-guidelines", "frontend-design:frontend-design", "research"]);
        let out = render(&doc, &label, &have, &[], &[], None, "1.4.1");
        let skills = |a: &str| header(get(&out.files, &format!("agents/{a}.md"))).get("skills").cloned().unwrap_or_default();
        assert_eq!(skills("sviluppatore"), "mattpocock-skills:tdd");
        assert_eq!(skills("frontend"), "frontend-design:frontend-design, plutonio-web-design-guidelines:web-design-guidelines");
        assert_eq!(skills("ricercatore"), "research", "skill personale con lo stesso nome");
        assert_eq!(skills("debugger"), "mattpocock-skills:tdd");
        assert_eq!(skills("revisore"), "mattpocock-skills:code-review");
        assert_eq!(skills("pianificatore"), "");
        let mut missing = out.missing.clone();
        missing.sort();
        assert_eq!(missing, vec![
            ("plutonio:debugger".to_string(), "mattpocock-skills:diagnosing-bugs".to_string()),
            ("plutonio:sviluppatore".to_string(), "mattpocock-skills:codebase-design".to_string()),
        ]);
        // Niente skill sul PC: nessun campo `skills:`, tutte segnalate.
        let none = render(&doc, &label, &present(&[]), &[], &[], None, "1.4.1");
        assert!(none.files.iter().filter(|(p, _)| p.starts_with("agents/")).all(|(_, t)| !t.contains("\nskills:")));
        assert_eq!(none.missing.len(), 8);
        for sector in doc["sectors"].as_array().unwrap() {
            for a in sector["specialists"].as_array().unwrap() {
                let name = a.as_str().unwrap().strip_prefix("plutonio:").unwrap();
                assert!(out.files.iter().any(|(p, _)| p == &format!("agents/{name}.md")), "{a}");
            }
        }
        assert_eq!(present_skills(&[
            crate::space::Source { id: "mattpocock-skills@synced".into(), origin: "claude_ai".into(), enabled: true, skills: vec![sk("tdd", false), sk("grilling", true)], agents: 0, agent_chars: 0, commands: 0, hooks: Default::default(), scope: "user".into(), project: None },
            crate::space::Source { id: "ponytail@plutonio-local".into(), origin: "plutonio".into(), enabled: false, skills: vec![sk("ponytail", false)], agents: 0, agent_chars: 0, commands: 0, hooks: Default::default(), scope: "user".into(), project: None },
            crate::space::Source { id: "personali".into(), origin: "personal".into(), enabled: true, skills: vec![sk("research", false)], agents: 0, agent_chars: 0, commands: 0, hooks: Default::default(), scope: "user".into(), project: None },
        ]), present(&["mattpocock-skills:tdd", "research"]), "solo a comando e plugin spenti esclusi");
    }

    fn sk(name: &str, manual: bool) -> crate::space::Skill {
        crate::space::Skill { name: name.into(), chars: 10, capped: 10, manual_only: manual }
    }

    /// T-78 (AG-01): pianificatore e revisore in sola lettura (+ plutonio-brain per il pianificatore solo se
    /// collegato); nessun agente con `Skill`; descrizioni ≤ 200; modello della sessione; Ponytail solo a chi scrive.
    #[test]
    fn t78_agent_headers() {
        let doc = full_doc();
        for brain in [true, false] {
            let conns: Vec<String> = if brain { vec!["plutonio-brain".into()] } else { vec![] };
            let out = render(&doc, &label, &present(&[]), &conns, &[], Some("Riusa ciò che c'è già."), "1.4.1");
            let agents: Vec<&(String, String)> = out.files.iter().filter(|(p, _)| p.starts_with("agents/")).collect();
            assert_eq!(agents.len(), 6);
            for (p, t) in &agents {
                let h = header(t);
                assert_eq!(h["model"], "inherit", "{p}");
                assert!(h["description"].chars().count() <= AGENT_DESCRIPTION_MAX, "{p}: {}", h["description"]);
                assert!(!h["tools"].split(", ").any(|x| x == "Skill" || x == "Agent" || x == "Task"), "{p}: {}", h["tools"]);
                assert_eq!(t.contains("Da Ponytail"), p.ends_with("sviluppatore.md") || p.ends_with("frontend.md"), "{p}");
            }
            let tools = |a: &str| header(get(&out.files, &format!("agents/{a}.md")))["tools"].clone();
            assert_eq!(tools("revisore"), "Read, Glob, Grep");
            let planner = if brain { "Read, Glob, Grep, mcp__plutonio-brain__cerca, mcp__plutonio-brain__leggi, mcp__plutonio-brain__lezioni" } else { "Read, Glob, Grep" };
            assert_eq!(tools("pianificatore"), planner);
            assert_eq!(tools("sviluppatore"), "Read, Glob, Grep, Edit, Write, Bash, PowerShell");
            assert!(!tools("ricercatore").contains("context7"), "Context7 solo se registrato");
            assert!(!tools("ricercatore").contains("Edit") && !tools("ricercatore").contains("Write") && tools("ricercatore").contains("WebFetch"));
            let manifest: Value = serde_json::from_str(get(&out.files, ".claude-plugin/plugin.json")).unwrap();
            assert_eq!(manifest["version"], "1.4.1");
            assert!(!get(&out.files, "agents/revisore.md").contains("ESITO: fatto | parziale"), "il revisore ha il suo formato");
            assert!(get(&out.files, "agents/debugger.md").contains("ESITO: fatto | parziale"));
        }
        // Context7 registrato: i suoi due strumenti a sviluppatore, frontend e ricercatore, a nessun altro.
        let out = render(&doc, &label, &present(&[]), &["context7".to_string()], &[], None, "1.4.1");
        for (a, has) in [("sviluppatore", true), ("frontend", true), ("ricercatore", true), ("debugger", false), ("revisore", false), ("pianificatore", false)] {
            let t = header(get(&out.files, &format!("agents/{a}.md")))["tools"].clone();
            assert_eq!(t.contains("mcp__context7__resolve-library-id, mcp__context7__query-docs"), has, "{a}: {t}");
        }
    }

    /// D-51: la regola si scrive, si aggiorna e si toglie solo se è di Plutonio; un file d'altri resta intatto.
    #[test]
    fn rule_is_written_updated_and_removed_only_when_ours() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = dir.path();
        assert_eq!(rule_state(cfg, true), "missing");
        assert_eq!(write_rule(cfg, true).unwrap(), "missing");
        assert_eq!(rule_state(cfg, true), "ok");
        let text = std::fs::read_to_string(cfg.join(RULE_FILE)).unwrap();
        assert!(text.contains("plutonio:orchestratore") && text.contains("`plutonio-brain`") && text.contains("Usati:"), "{text}");
        assert!(!text.contains("\\\n"), "nessuna barra rimasta nel testo");
        // Il Second Brain si scollega: la regola è vecchia e si riscrive.
        assert_eq!(rule_state(cfg, false), "outdated");
        assert_eq!(write_rule(cfg, false).unwrap(), "outdated");
        assert_eq!(rule_state(cfg, false), "ok");
        assert!(remove_rule(cfg).unwrap());
        assert_eq!(rule_state(cfg, false), "missing");
        // File con lo stesso nome scritto da altri: mai sovrascritto, mai tolto.
        std::fs::write(cfg.join(RULE_FILE), "le mie regole").unwrap();
        assert_eq!(write_rule(cfg, true).unwrap(), "foreign");
        assert!(!remove_rule(cfg).unwrap());
        assert_eq!(std::fs::read_to_string(cfg.join(RULE_FILE)).unwrap(), "le mie regole");
    }

    /// T-91: `grilling` nel lavoro completo: con la skill presente il nucleo la apre nella sessione principale,
    /// una domanda per volta, entro i tetti; senza la skill resta il ripiego delle 3 domande.
    #[test]
    fn t91_grilling_nel_lavoro_completo() {
        let doc = full_doc();
        assert_eq!(doc["lanes"]["full"]["grilling"]["skill"], "mattpocock-skills:grilling");
        let conns: Vec<String> = ["figma", "elevenlabs", "hostinger", "plutonio-brain"].iter().map(|s| s.to_string()).collect();
        let with = render(&doc, &label, &present(&["mattpocock-skills:grilling"]), &conns, &[], None, "1.5.0");
        let core = get(&with.files, "skills/orchestratore/SKILL.md");
        assert!(core.contains("`mattpocock-skills:grilling` qui (non in un agente)") && core.contains("al più 5 domande, una per volta"), "{core}");
        // 1.8.5: già al primo messaggio di lavoro, non solo oltre i 5 passi.
        assert!(core.contains("## Domande prima di partire") && core.contains("Al primo messaggio di lavoro della conversazione"), "{core}");
        assert!(!core.contains("Con più di 5 passi") && core.contains("Chrome con l'estensione Claude"), "{core}");
        assert!(core.chars().count() <= CORE_MAX, "nucleo di {} caratteri", core.chars().count());
        let without = render(&doc, &label, &present(&[]), &conns, &[], None, "1.5.0");
        let core = get(&without.files, "skills/orchestratore/SKILL.md");
        assert!(!core.contains("grilling") && !core.contains("Domande prima di partire") && core.contains("2. Al più 3 domande, insieme"), "{core}");
        // Stessa skill da un'altra fonte (skill personale `grilling`).
        let other = render(&doc, &label, &present(&["grilling"]), &conns, &[], None, "1.5.0");
        assert!(get(&other.files, "skills/orchestratore/SKILL.md").contains("apri `grilling` qui"));
        let mut bad = doc.clone();
        bad["lanes"]["full"]["grilling"]["max_questions"] = serde_json::json!(9);
        assert!(crate::routing::validate(&bad).iter().any(|e| e.contains("grilling")));
    }
}
