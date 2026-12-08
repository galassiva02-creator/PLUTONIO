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

/// Componenti pronti su questo PC (installati da Plutonio, controllo di salute «ok»), escluso il ponte stesso.
pub fn ready(store: &Store) -> Result<Vec<(String, String, String)>> {
    let mut q = store
        .conn()
        .prepare(
            "SELECT DISTINCT c.name, c.component_type, COALESCE(v.description, '') FROM installation i JOIN install_plan p ON p.id = i.plan_id
             JOIN component_version v ON v.id = p.version_id JOIN component c ON c.id = v.component_id
             WHERE i.state = 'installed' AND i.health_status = 'ok' AND p.plugin_name <> ?1
               AND NOT EXISTS (SELECT 1 FROM installation j WHERE j.previous_installation_id = i.id AND j.state IN ('installed','disabled','removed'))
             ORDER BY c.name",
        )
        .map_err(AppError::storage)?;
    let rows = q
        .query_map([PLUGIN], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(AppError::storage)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(AppError::storage)?;
    Ok(rows)
}

fn one_line(s: &str) -> String {
    let t: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let t = t.replace(['<', '>'], "");
    if t.chars().count() > 160 {
        format!("{}…", t.chars().take(159).collect::<String>())
    } else {
        t
    }
}

/// I file del plugin. Solo Markdown e il manifesto: niente comandi, hook o programmi.
pub fn render(ready: &[(String, String, String)], connectors: &[String], version: &str) -> Vec<(String, String)> {
    let manifest = json!({
        "name": PLUGIN, "version": version,
        "description": "Orchestratore di Plutonio: smista il lavoro sui componenti pronti su questo computer e usa il Second Brain.",
        "author": {"name": "Plutonio"}
    });
    let list = if ready.is_empty() {
        "Nessun componente è ancora pronto su questo computer: lavora con gli strumenti normali di Claude Code.".to_string()
    } else {
        ready.iter().map(|(n, k, d)| format!("- **{n}** ({k}){}", if d.is_empty() { String::new() } else { format!(": {}", one_line(d)) })).collect::<Vec<_>>().join("\n")
    };
    let conns = if connectors.is_empty() { "nessuno".to_string() } else { connectors.join(", ") };
    let skill = format!(
        "---\nname: orchestratore\ndescription: Usa questa skill quando Valerio chiede un lavoro con più passi o non è chiaro quale componente usare: sceglie i componenti pronti su questo computer, fa un piano e lo controlla.\n---\n\n# Orchestratore di Plutonio\n\n\
Lavori per Valerio, che non è uno sviluppatore: spiega in italiano semplice, una cosa alla volta.\n\n\
## Come lavorare\n\n\
1. Capisci che cosa vuole ottenere. Se manca un'informazione che cambia il risultato, fai **una** domanda.\n\
2. Per un lavoro con più passi chiedi all'agente `plutonio:pianificatore` un piano breve, con il componente da usare per ogni passo.\n\
3. Esegui i passi usando solo i componenti dell'elenco qui sotto, oppure gli strumenti normali di Claude Code.\n\
4. Alla fine chiedi all'agente `plutonio:controllore` di controllare il risultato rispetto alla richiesta.\n\
5. Se serve un componente che **non** è nell'elenco, non installarlo: spiega a Valerio che cos'è e che cosa aggiungerebbe; lo decide lui in Plutonio.\n\
6. Non togliere mai plugin, skill o connettori: anche questo lo decide Valerio in Plutonio.\n\n\
## Second Brain\n\n\
Se è disponibile il connettore `plutonio-brain`, usalo per cercare nelle note dei progetti (strumenti `cerca`, `leggi`, `lezioni`) e cita sempre titolo e righe. \
Per ricordare qualcosa usa `proponi_nota`: la nota non si salva finché Valerio non la approva in Plutonio.\n\n\
## Componenti pronti su questo computer\n\n{list}\n\nConnettori aggiunti da Plutonio: {conns}.\n\n\
Elenco generato da Plutonio (versione del plugin {version}): se non corrisponde a quello che vedi, apri Plutonio e premi «Prepara tutto».\n"
    );
    let planner = "---\nname: pianificatore\ndescription: Prepara un piano breve a passi per un lavoro di Valerio, scegliendo per ogni passo un componente pronto oppure gli strumenti normali.\n---\n\n\
Prepara un piano di al massimo 7 passi. Per ogni passo scrivi: che cosa si fa, con quale componente (solo tra quelli pronti indicati dalla skill orchestratore) e come si capisce che è fatto.\n\
Non eseguire nulla: restituisci solo il piano. Se la richiesta non è chiara, restituisci la domanda da fare a Valerio.\n".to_string();
    let checker = "---\nname: controllore\ndescription: Controlla se il risultato di un lavoro corrisponde alla richiesta di Valerio e dice che cosa manca.\n---\n\n\
Confronta il risultato con la richiesta. Rispondi con: «fatto» oppure «non ancora», poi un elenco breve di che cosa manca o è sbagliato, con il file o il punto preciso.\n\
Non cambiare nulla: controlli soltanto.\n".to_string();
    vec![
        (".claude-plugin/plugin.json".into(), serde_json::to_string_pretty(&manifest).unwrap_or_default() + "\n"),
        ("skills/orchestratore/SKILL.md".into(), skill),
        ("agents/pianificatore.md".into(), planner),
        ("agents/controllore.md".into(), checker),
    ]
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
