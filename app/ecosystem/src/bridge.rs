//! Il ponte con Claude Code (blueprint Fase 9 §5-ter, D-38, D-40; tappa 9.9).
//!
//! Plutonio genera da sé un plugin `plutonio` senza codice eseguibile: la skill `orchestratore` (come
//! smistare un lavoro, con l'elenco dei soli componenti **pronti** su questo PC) e due agenti,
//! `pianificatore` e `controllore`. Il plugin si importa dalla cartella dei dati di Plutonio, si verifica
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
        "description": "Plugin generato da Plutonio: la skill orchestratore e gli agenti pianificatore e controllore, con l'elenco dei componenti pronti su questo computer.",
        "install_mode": "plutonio_bridge", "license": "unknown", "readiness": "da_installare",
        "readiness_reason": "Lo genera e lo installa Plutonio con «Prepara tutto».", "manual_ref": "richiesta di Valerio 2026-12-08",
        "source": {"kind": "unknown", "url": "https://code.claude.com/docs/en/plugins-reference", "commit": "unknown", "checked_at": "2026-12-08"}
    });
    let now = now_utc(store.conn())?;
    store
        .conn()
        .execute(
            "INSERT INTO expected_component (id, origin, entry_json, updated_at) VALUES (?1, 'base', ?2, ?3) ON CONFLICT(id) DO NOTHING",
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
    let group_of = |url: &str, names: [&str; 2]| -> String {
        let u = norm_url(url);
        let same: Vec<&Value> = entries.iter().filter(|e| !u.is_empty() && norm_url(e["source"]["url"].as_str().unwrap_or("")) == u).collect();
        let by_name = same.iter().find(|e| {
            let n = e["name"].as_str().unwrap_or("").to_lowercase();
            names.iter().any(|x| !x.is_empty() && (n == x.to_lowercase() || format!("plutonio-{n}") == x.to_lowercase()))
        });
        by_name
            .or(same.first())
            .and_then(|e| e["category"].as_str())
            .filter(|c| !c.is_empty())
            .unwrap_or("Altro")
            .to_string()
    };
    Ok(rows
        .into_iter()
        .map(|(name, kind, description, plugin, url)| {
            let group = group_of(&url, [plugin.as_str(), name.as_str()]);
            Ready { name, kind, description, plugin, group }
        })
        .collect())
}

fn one_line(s: &str, max: usize) -> String {
    let t: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let t = t.replace(['<', '>'], "");
    if t.chars().count() > max {
        format!("{}…", t.chars().take(max - 1).collect::<String>())
    } else {
        t
    }
}

/// Per che cosa serve un gruppo: una riga, per scegliere in fretta (D-49, punto 2).
fn group_hint(group: &str) -> &'static str {
    match group {
        "Engineering" => "scrivere, rivedere e semplificare codice; nuove funzioni; controlli di qualità del codice",
        "Design" => "interfacce, siti, grafica e file di Figma",
        "Video" => "montare, tagliare, convertire e creare video",
        "Contenuti per social" => "video brevi, animazioni e B-roll per i social",
        "Social" => "pubblicare e gestire profili social",
        "Marketing" | "Strategia" => "testi di marketing, piani di contenuti, prezzi",
        "Audio" => "voce, trascrizione e dettatura",
        "Sicurezza" => "controlli di sicurezza su codice e agenti",
        "Test" | "Qualità" => "provare siti e programmi, controlli di qualità",
        "Documenti" => "documenti Word, PDF, fogli di calcolo e presentazioni",
        "Database" => "database e Supabase",
        "Conoscenza" => "mappe di conoscenza di un progetto",
        "Browser" => "usare un browser in automatico",
        "Hosting" => "siti e domini su Hostinger",
        "Claude Code" => "creare o sistemare plugin, skill e agenti",
        "Integrazioni" => "collegare programmi da riga di comando",
        "Efficienza" => "risparmiare spazio di contesto nei comandi",
        _ => "altro",
    }
}

/// Come si chiama in Claude Code: `plugin:nome` per skill, agenti e comandi; il nome del plugin per un plugin.
fn handle(r: &Ready) -> String {
    match r.kind.as_str() {
        "skill" | "agent" | "command" if !r.plugin.is_empty() && r.plugin != r.name => format!("`{}:{}`", r.plugin, r.name),
        _ if !r.plugin.is_empty() => format!("plugin `{}`", r.plugin),
        _ => format!("`{}`", r.name),
    }
}

/// L'elenco per gruppi, uguale nella skill e nel pianificatore (che non vede la skill: D-49, punto 1).
fn grouped_list(ready: &[Ready]) -> String {
    if ready.is_empty() {
        return "Nessun componente è ancora pronto su questo computer: lavora con gli strumenti normali di Claude Code.".to_string();
    }
    let mut groups: std::collections::BTreeMap<&str, Vec<&Ready>> = std::collections::BTreeMap::new();
    for r in ready {
        groups.entry(r.group.as_str()).or_default().push(r);
    }
    let mut out = String::new();
    for (g, items) in groups {
        out.push_str(&format!("### {g}: {}\n\n", group_hint(g)));
        for r in items {
            let d = one_line(&r.description, 140);
            out.push_str(&format!("- **{}** ({}), {}{}\n", r.name, r.kind, handle(r), if d.is_empty() { String::new() } else { format!(": {d}") }));
        }
        out.push('\n');
    }
    out.trim_end().to_string()
}

fn connector_hint(name: &str) -> &'static str {
    match name {
        "figma" => "file e progetti di Figma",
        "elevenlabs" => "voci e audio generati",
        "hostinger" => "siti, domini e hosting su Hostinger",
        "plutonio-brain" => "Second Brain di Plutonio: note e documenti dei progetti",
        _ => "",
    }
}

/// I file del plugin. Solo Markdown e il manifesto: niente comandi, hook o programmi.
/// Regole dell'orchestratore riviste con Valerio il 2026-12-08 (D-49), dalle guide ufficiali:
/// https://anthropic.com/engineering/building-effective-agents, https://code.claude.com/docs/en/sub-agents,
/// https://code.claude.com/docs/en/skills (lette il 2026-12-08).
pub fn render(ready: &[Ready], connectors: &[String], version: &str) -> Vec<(String, String)> {
    let manifest = json!({
        "name": PLUGIN, "version": version,
        "description": "Orchestratore di Plutonio: smista il lavoro sui componenti pronti su questo computer e usa il Second Brain.",
        "author": {"name": "Plutonio"}
    });
    let list = grouped_list(ready);
    let conns = if connectors.is_empty() {
        "nessuno".to_string()
    } else {
        connectors
            .iter()
            .map(|c| match connector_hint(c) {
                "" => format!("`{c}`"),
                h => format!("`{c}` ({h})"),
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let skill = format!(
        "---\nname: orchestratore\ndescription: Usa questa skill quando Valerio chiede un lavoro con 3 o più passi, oppure non è chiaro quale componente installato usare: sceglie i componenti pronti su questo computer, fa un piano e controlla il risultato con prove. Per una richiesta semplice di un solo passo non serve.\n---\n\n# Orchestratore di Plutonio\n\n\
Lavori per Valerio, che non è uno sviluppatore: spiega in italiano semplice, una cosa alla volta.\n\n\
## Regole\n\n\
1. **Prima capisci l'obiettivo.** Se manca un'informazione che cambia il risultato, fai **una** domanda. Se il lavoro riguarda un progetto e c'è il connettore `plutonio-brain`, cerca prima lì il contesto (`cerca`, poi `leggi`).\n\
2. **Semplice resta semplice.** Per un lavoro di uno o due passi lavora direttamente, con il componente giusto o con gli strumenti normali: niente piano, niente agenti. Costa meno e sbaglia meno.\n\
3. **Da 3 passi in su, un piano.** Chiedi all'agente `plutonio:pianificatore` un piano breve: nella richiesta scrivi l'obiettivo, i vincoli e ciò che hai già trovato. Il pianificatore conosce già l'elenco dei componenti.\n\
4. **Un componente per bisogno.** Scegli il più specifico dell'elenco qui sotto, guardando il gruppo e la riga «usalo per». Non usare insieme due componenti che fanno la stessa cosa. Una skill si chiama con il suo nome (`plugin:skill`).\n\
5. **In parallelo ciò che è indipendente.** Passi che non dipendono l'uno dall'altro (per esempio cercare in tre posti diversi) affidali a sottoagenti nello stesso momento; quelli che dipendono, uno dopo l'altro.\n\
6. **Controlla con prove vere.** Prima di dire «fatto», fai girare ciò che dimostra il risultato: le prove, la build, l'apertura del file o della pagina. Poi passa all'agente `plutonio:controllore` la richiesta, ciò che hai fatto e l'esito delle prove. Se risponde «non ancora», correggi e ricontrolla: al massimo 2 giri, poi spiega a Valerio che cosa resta.\n\
7. **Niente installazioni né rimozioni.** Se serve un componente che **non** è nell'elenco, non installarlo: spiega a Valerio che cos'è e che cosa aggiungerebbe; lo decide lui in Plutonio. Non togliere mai plugin, skill o connettori.\n\
8. **Alla fine, che cosa ricordare.** Se dal lavoro esce una lezione utile per il futuro, proponila con `proponi_nota`: si salva solo se Valerio la approva in Plutonio. Cita sempre titolo e righe di ciò che prendi dal Second Brain.\n\n\
## Componenti pronti su questo computer, per uso\n\n{list}\n\n\
## Connettori\n\n{conns}.\n\n\
Elenco generato da Plutonio (versione del plugin {version}): se non corrisponde a quello che vedi, apri Plutonio e premi «Prepara tutto».\n"
    );
    let planner = format!(
        "---\nname: pianificatore\ndescription: Prepara un piano breve a passi per un lavoro di Valerio con 3 o più passi, scegliendo per ogni passo un componente pronto oppure gli strumenti normali. Non esegue nulla.\ntools: Read, Glob, Grep, mcp__plutonio-brain__cerca, mcp__plutonio-brain__leggi, mcp__plutonio-brain__lezioni\nmodel: inherit\n---\n\n\
Prepara un piano di al massimo 7 passi per la richiesta che ricevi. Puoi leggere i file del progetto e il Second Brain, ma non cambi nulla.\n\n\
Per ogni passo scrivi:\n\
- che cosa si fa;\n\
- con quale componente (uno solo, il più specifico, dall'elenco qui sotto) oppure «strumenti normali»;\n\
- se può andare in parallelo con altri passi;\n\
- come si dimostra che è fatto (una prova concreta: un comando, un file, una pagina da aprire).\n\n\
Non scegliere due componenti che fanno la stessa cosa. Se un passo ha bisogno di un componente che non è nell'elenco, scrivilo come «manca: …» senza inventarlo.\n\
Se la richiesta non è chiara, restituisci soltanto la domanda da fare a Valerio.\n\n\
## Componenti pronti su questo computer, per uso\n\n{list}\n\n\
## Connettori\n\n{conns}.\n"
    );
    let checker = "---\nname: controllore\ndescription: Controlla se il risultato di un lavoro corrisponde alla richiesta di Valerio, guardando i file e l'esito delle prove, e dice che cosa manca. Non cambia nulla.\ntools: Read, Glob, Grep\nmodel: sonnet\n---\n\n\
Ricevi la richiesta di Valerio, che cosa è stato fatto e l'esito delle prove (comandi eseguiti e risultato).\n\n\
1. Apri i file cambiati o prodotti e confrontali con la richiesta, punto per punto.\n\
2. Guarda l'esito delle prove: se mancano, o non dimostrano ciò che è stato chiesto, il lavoro non è finito.\n\
3. Rispondi con «fatto» oppure «non ancora», poi un elenco breve di che cosa manca o è sbagliato, con il file e la riga o il punto preciso.\n\n\
Non cambiare nulla e non fidarti di ciò che dice il riassunto: controlli soltanto, sui file.\n".to_string();
    vec![
        (".claude-plugin/plugin.json".into(), serde_json::to_string_pretty(&manifest).unwrap_or_default() + "\n"),
        ("skills/orchestratore/SKILL.md".into(), skill),
        ("agents/pianificatore.md".into(), planner),
        ("agents/controllore.md".into(), checker),
    ]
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
        "2. **Second Brain.** Se la richiesta riguarda un progetto, un cliente o un lavoro già fatto, cerca prima nel connettore `plutonio-brain` (`cerca`, poi `leggi`) e cita titolo e righe di ciò che usi.\n"
    } else {
        "2. **Second Brain.** Il connettore `plutonio-brain` non è ancora collegato: se servirebbe, dillo a Valerio.\n"
    };
    format!(
        "{RULE_MARK}\n# Lavorare con Plutonio\n\n\
Su questo computer Claude Code è collegato a Plutonio, che ha installato e controllato skill, plugin e connettori. Valerio vuole che li usi in ogni sessione.\n\n\
1. **A ogni richiesta di lavoro**, prima di cominciare, apri la skill `plutonio:orchestratore`: contiene l'elenco dei componenti pronti su questo computer e come sceglierli. Se la richiesta è semplice, scegli il componente adatto o gli strumenti normali e procedi.\n\
{brain_rule}\
3. **Dillo sempre.** Alla fine di ogni risposta di lavoro scrivi in una riga che cosa hai usato, per esempio «Usati: plutonio:orchestratore, plutonio-brain», oppure «Nessun componente: bastavano gli strumenti normali».\n\
4. Se Valerio chiede che cosa stai usando, rispondi con ciò che hai davvero aperto o chiamato in questa sessione e con ciò che è disponibile (l'elenco nella skill orchestratore).\n\
5. Non installare e non togliere plugin, skill o connettori: lo decide Valerio in Plutonio.\n"
    )
}

/// Cartella di configurazione di Claude Code, chiesta all'installatore (`None` se Claude Code manca).
pub fn claude_config_dir(ops: &mut dyn crate::prepare::Ops) -> Option<std::path::PathBuf> {
    let env = ops.call("install_environment", json!({})).ok()?;
    env["config_dir"].as_str().or(env["data"]["config_dir"].as_str()).map(std::path::PathBuf::from)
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

/// Rigenera il plugin se ciò che è pronto è cambiato. Restituisce la versione e se è cambiata.
pub fn generate(store: &Store) -> Result<(String, bool)> {
    let ready = ready(store)?;
    let connectors: Vec<String> = {
        let mut q = store
            .conn()
            .prepare("SELECT name FROM connector_installation WHERE state IN ('added','present') ORDER BY name")
            .map_err(AppError::storage)?;
        let v = q.query_map([], |r| r.get(0)).map_err(AppError::storage)?.filter_map(|r| r.ok()).collect();
        v
    };
    // Impronta del contenuto senza la versione: cambia solo se cambia l'elenco.
    let probe = render(&ready, &connectors, "0.0.0");
    let hash = sha256_hex(probe.iter().map(|(p, c)| format!("{p}\n{c}")).collect::<Vec<_>>().join("\n--\n").as_bytes());
    let state: Value = std::fs::read_to_string(state_path(store)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
    let dir = bridge_dir(store.data_dir());
    let n = state["n"].as_u64().unwrap_or(0);
    if state["hash"].as_str() == Some(hash.as_str()) && dir.join(".claude-plugin/plugin.json").is_file() {
        return Ok((format!("1.0.{n}"), false));
    }
    let n = n + 1;
    let version = format!("1.0.{n}");
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(AppError::io)?;
    }
    for (rel, content) in render(&ready, &connectors, &version) {
        let p = dir.join(&rel);
        std::fs::create_dir_all(p.parent().unwrap_or(&dir)).map_err(AppError::io)?;
        std::fs::write(&p, content).map_err(AppError::io)?;
    }
    std::fs::write(state_path(store), json!({"n": n, "hash": hash}).to_string()).map_err(AppError::io)?;
    Ok((version, true))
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

    fn r(name: &str, kind: &str, plugin: &str, group: &str) -> Ready {
        Ready { name: name.into(), kind: kind.into(), description: "Descrizione".into(), plugin: plugin.into(), group: group.into() }
    }

    /// D-49: elenco per uso nella skill **e** nel pianificatore; agenti in sola lettura; regole chiave presenti.
    #[test]
    fn rules_d49() {
        let ready = vec![r("frontend-design", "plugin", "frontend-design", "Design"), r("remotion", "skill", "plutonio-remotion", "Video"), r("x", "plugin", "x", "Sconosciuto")];
        let files = render(&ready, &["figma".into(), "plutonio-brain".into()], "1.0.9");
        let get = |p: &str| files.iter().find(|(f, _)| f == p).unwrap().1.clone();
        let (skill, planner, checker) = (get("skills/orchestratore/SKILL.md"), get("agents/pianificatore.md"), get("agents/controllore.md"));
        for doc in [&skill, &planner] {
            assert!(doc.contains("### Design: interfacce") && doc.contains("### Video:") && doc.contains("### Sconosciuto: altro"), "{doc}");
            assert!(doc.contains("`plutonio-remotion:remotion`") && doc.contains("`figma` (file e progetti di Figma)"), "{doc}");
        }
        assert!(skill.contains("Semplice resta semplice") && skill.contains("al massimo 2 giri") && skill.contains("In parallelo"));
        assert!(planner.contains("\ntools: Read, Glob, Grep, mcp__plutonio-brain__cerca"), "{planner}");
        assert!(checker.contains("\ntools: Read, Glob, Grep\nmodel: sonnet\n"), "{checker}");
        assert!(!checker.contains("Bash") && !planner.contains("Write") && !planner.contains("Edit"));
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
        assert!(text.contains("plutonio:orchestratore") && text.contains("`plutonio-brain`") && text.contains("Dillo sempre"), "{text}");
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
}
