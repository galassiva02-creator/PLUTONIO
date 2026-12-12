//! Connettore locale `plutonio-brain` (blueprint Fase 9 §5-ter, D-38; tappa 9.9).
//!
//! Server MCP su stdio (un messaggio JSON-RPC per riga; i log vanno solo su stderr). Lo avvia Claude Code
//! a inizio sessione e lo chiude alla fine: nessuna porta, nessun servizio sempre acceso, nessuna rete.
//!
//! Protocollo: revisioni «legacy» con la stretta di mano `initialize` (2025-11-25, 2025-06-18, 2025-03-26),
//! verificate il 2026-12-08 su https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning.md:
//! un client «dual-era» prova `server/discover` e, a un errore non moderno, torna a `initialize`.
//! Qui `server/discover` risponde «metodo non trovato» (-32601), che è un errore non moderno.
//!
//! Regole: solo l'area «Generale» e i progetti con il consenso della Fase 7; testi passati dal
//! mascheratore dei segreti; il database si legge soltanto, tranne la coda delle note proposte
//! (`brain_proposal`), che entrano nel Second Brain solo dopo il sì della persona in Plutonio.
use plutonio_brain::semantic;
use plutonio_brain::sources::GENERAL_PROJECT_ID;
use plutonio_core::store::Store;
use plutonio_embed::EmbeddingProvider;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::path::PathBuf;

pub const SERVER_NAME: &str = "plutonio-brain";
pub const SUPPORTED: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];
/// Note in attesa per progetto: oltre, Claude deve aspettare che la persona decida.
pub const MAX_PENDING: i64 = 50;

pub struct Server {
    /// I dati di Plutonio; `None` nel modo ridotto (blueprint 1.1.0 §6.4 punto 2).
    store: Option<Store>,
    runtime: Option<PathBuf>,
    embedder: Option<Box<dyn EmbeddingProvider>>,
    embed_tried: bool,
    /// Cartella dei dati, per riprovare ad aprirli nel modo ridotto.
    data_dir: Option<PathBuf>,
    /// Perché i dati non si aprono (diagnosi completa), nel modo ridotto.
    unavailable: Option<Value>,
    last_try: Option<std::time::Instant>,
    /// Intervallo minimo fra due tentativi di riapertura.
    pub retry_every: std::time::Duration,
}

/// Tempo massimo di attesa all'avvio se i dati sono a una versione minore (l'app li sta aggiornando).
pub const STARTUP_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// Frase per la persona e per Claude quando il Second Brain non si apre (blueprint 1.1.0 §6.4, ER-04).
pub fn unavailable_text(d: &Value) -> String {
    let found = &d["found"];
    let supported = &d["supported"];
    let path = d["path"].as_str().unwrap_or("?");
    let what = match (found.as_u64(), supported.as_u64()) {
        (Some(f), Some(s)) if f < s => format!("i dati sono alla versione {f}, questo programma vuole la {s}: aspetta che Plutonio aggiorni i dati (apri Plutonio)"),
        (Some(f), Some(s)) if f > s => format!("i dati sono alla versione {f}, questo programma conosce fino alla {s}: aggiorna Plutonio"),
        _ if d["files"]["db"]["exists"] == false => "Plutonio non ha ancora dati in questa cartella".to_string(),
        _ => d["message"].as_str().unwrap_or("i dati non si aprono").to_string(),
    };
    format!("Il Second Brain non è disponibile: {what} (versione trovata {}, attesa {}, file {path}). Apri Plutonio e premi «Ripara».",
        if found.is_null() { "nessuna".to_string() } else { found.to_string() }, supported)
}

/// Apre i dati (aspettando fino a `wait` se l'app li sta aggiornando) oppure parte nel modo ridotto.
/// Restituisce il server e, se ridotto, la diagnosi (da scrivere su stderr).
pub fn open_or_reduced(data_dir: &std::path::Path, runtime: Option<PathBuf>, wait: std::time::Duration) -> (Server, Option<Value>) {
    match Store::open_existing_wait(data_dir, wait) {
        Ok(store) => (Server::new(store, runtime), None),
        Err(e) => {
            let mut d = if e.details.is_object() { e.details.clone() } else { plutonio_core::store::diagnose(data_dir) };
            d["message"] = json!(e.message);
            (Server::reduced(data_dir.to_path_buf(), runtime, d.clone()), Some(d))
        }
    }
}

fn tool_error(msg: &str) -> Value {
    json!({"content": [{"type": "text", "text": msg}], "isError": true})
}

fn rpc_error(id: &Value, code: i64, msg: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": msg}})
}

/// Elenco degli strumenti (nomi in italiano, come nel blueprint §5-ter).
pub fn tools() -> Value {
    let progetto = json!({"type": "string", "description": "Nome o identificativo del progetto. Se manca: area «Generale»."});
    json!([
        {"name": "progetti", "description": "Elenca i progetti di Plutonio che Claude può consultare (area «Generale» e progetti con il consenso).",
         "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false}},
        {"name": "cerca", "description": "Cerca nel Second Brain di Plutonio, per parole e (se il modello locale è pronto) per significato. Restituisce pezzi con citazione (titolo, versione, righe).",
         "inputSchema": {"type": "object", "properties": {"domanda": {"type": "string", "minLength": 1, "maxLength": 1000}, "progetto": progetto, "quanti": {"type": "integer", "minimum": 1, "maximum": 30}}, "required": ["domanda"], "additionalProperties": false}},
        {"name": "leggi", "description": "Legge un documento del Second Brain (una versione) o le righe citate da «cerca».",
         "inputSchema": {"type": "object", "properties": {"versione": {"type": "string", "minLength": 1, "maxLength": 64}, "progetto": progetto, "da_riga": {"type": "integer", "minimum": 1}, "a_riga": {"type": "integer", "minimum": 1}}, "required": ["versione"], "additionalProperties": false}},
        {"name": "lezioni", "description": "Le lezioni approvate da Valerio per un progetto.",
         "inputSchema": {"type": "object", "properties": {"progetto": progetto}, "additionalProperties": false}},
        {"name": "componenti", "description": "Che cosa è pronto su questo computer: plugin e skill installati da Plutonio con controllo superato, connettori e programmi.",
         "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false}},
        {"name": "proponi_nota", "description": "Propone una nota per il Second Brain. NON la salva: Valerio la vede in Plutonio e decide se tenerla.",
         "inputSchema": {"type": "object", "properties": {"titolo": {"type": "string", "minLength": 1, "maxLength": 200}, "testo": {"type": "string", "minLength": 1, "maxLength": 20000}, "progetto": progetto}, "required": ["titolo", "testo"], "additionalProperties": false}}
    ])
}

impl Server {
    pub fn new(store: Store, runtime: Option<PathBuf>) -> Server {
        let data_dir = Some(store.data_dir().to_path_buf());
        Server { store: Some(store), runtime, embedder: None, embed_tried: false, data_dir, unavailable: None, last_try: None, retry_every: std::time::Duration::from_secs(5) }
    }

    /// Modo ridotto: risponde a `initialize` e `tools/list`; ogni strumento dà un errore chiaro e riprova ad
    /// aprire i dati (al massimo una volta ogni `retry_every`), così torna a funzionare senza riavviare Claude.
    pub fn reduced(data_dir: PathBuf, runtime: Option<PathBuf>, why: Value) -> Server {
        Server { store: None, runtime, embedder: None, embed_tried: false, data_dir: Some(data_dir), unavailable: Some(why), last_try: Some(std::time::Instant::now()), retry_every: std::time::Duration::from_secs(5) }
    }

    /// Vero se il server lavora sui dati (non nel modo ridotto).
    pub fn is_ready(&self) -> bool {
        self.store.is_some()
    }

    /// Nel modo ridotto riprova ad aprire i dati; mai scritture finché la versione non è quella giusta.
    fn ensure_open(&mut self) -> Result<(), String> {
        if self.store.is_some() {
            return Ok(());
        }
        let due = self.last_try.is_none_or(|t| t.elapsed() >= self.retry_every);
        if due {
            self.last_try = Some(std::time::Instant::now());
            if let Some(dir) = self.data_dir.clone() {
                match Store::open_existing(&dir) {
                    Ok(st) => {
                        self.store = Some(st);
                        self.unavailable = None;
                        self.embed_tried = false;
                        return Ok(());
                    }
                    Err(e) => {
                        let mut d = if e.details.is_object() { e.details.clone() } else { plutonio_core::store::diagnose(&dir) };
                        d["message"] = json!(e.message);
                        self.unavailable = Some(d);
                    }
                }
            }
        }
        Err(unavailable_text(self.unavailable.as_ref().unwrap_or(&Value::Null)))
    }

    /// Solo per le prove: un calcolatore di vettori già pronto.
    pub fn with_embedder(mut self, e: Box<dyn EmbeddingProvider>) -> Server {
        self.embedder = Some(e);
        self.embed_tried = true;
        self
    }

    fn mask(&self, s: &str) -> String {
        match &self.store {
            Some(st) => st.masker().mask_text(s),
            None => plutonio_core::mask::Masker::default().mask_text(s),
        }
    }

    /// Una riga in ingresso, al massimo una riga in uscita (le notifiche non hanno risposta).
    pub fn handle_line(&mut self, line: &str) -> Option<String> {
        let line = line.trim();
        if line.is_empty() {
            return None;
        }
        let msg: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => return Some(rpc_error(&Value::Null, -32700, "Parse error").to_string()),
        };
        let id = msg.get("id").cloned();
        let method = msg["method"].as_str().unwrap_or("");
        let Some(id) = id.filter(|i| !i.is_null()) else {
            // Notifica (per esempio notifications/initialized): nessuna risposta.
            return None;
        };
        let out = match method {
            "initialize" => {
                let asked = msg["params"]["protocolVersion"].as_str().unwrap_or("");
                let version = if SUPPORTED.contains(&asked) { asked } else { SUPPORTED[0] };
                json!({"jsonrpc": "2.0", "id": id, "result": {
                    "protocolVersion": version,
                    "capabilities": {"tools": {"listChanged": false}},
                    "serverInfo": {"name": SERVER_NAME, "title": "Second Brain di Plutonio", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": "Second Brain di Plutonio in sola lettura. Cita sempre titolo e righe. Per salvare qualcosa usa proponi_nota: Valerio decide in Plutonio."
                }})
            }
            "ping" => json!({"jsonrpc": "2.0", "id": id, "result": {}}),
            "tools/list" => json!({"jsonrpc": "2.0", "id": id, "result": {"tools": tools()}}),
            "tools/call" => {
                let name = msg["params"]["name"].as_str().unwrap_or("");
                let args = msg["params"].get("arguments").cloned().unwrap_or(json!({}));
                match self.call(name, &args) {
                    Some(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
                    None => rpc_error(&id, -32602, &format!("Strumento sconosciuto: {name}")),
                }
            }
            _ => rpc_error(&id, -32601, "Method not found"),
        };
        Some(out.to_string())
    }

    /// Progetti visibili: «Generale» più quelli con consenso attivo (Fase 7).
    fn allowed(&self) -> rusqlite::Result<Vec<(String, String)>> {
        let mut q = self.store.as_ref().expect("dati aperti").conn().prepare(
            "SELECT p.id, p.name FROM project p
             WHERE p.archived_at IS NULL AND (p.id = ?1 OR EXISTS (SELECT 1 FROM project_consent c WHERE c.project_id = p.id AND c.revoked_at IS NULL))
             ORDER BY p.id = ?1 DESC, p.name",
        )?;
        let rows = q.query_map([GENERAL_PROJECT_ID], |r| Ok((r.get(0)?, r.get(1)?)))?.collect();
        rows
    }

    fn project(&self, args: &Value) -> Result<String, String> {
        let allowed = self.allowed().map_err(|e| e.to_string())?;
        let want = args["progetto"].as_str().map(str::trim).unwrap_or("");
        if want.is_empty() {
            return Ok(GENERAL_PROJECT_ID.into());
        }
        allowed
            .iter()
            .find(|(id, name)| id == want || name.eq_ignore_ascii_case(want))
            .map(|(id, _)| id.clone())
            .ok_or_else(|| "Progetto non disponibile: non esiste oppure Valerio non ha dato il consenso a mandarlo a Claude.".to_string())
    }

    fn ensure_embedder(&mut self) {
        if self.embed_tried {
            return;
        }
        self.embed_tried = true;
        let Some(lib) = &self.runtime else { return };
        let ready = semantic::status(self.store.as_ref().expect("dati aperti").conn()).map(|s| s.state == "ready").unwrap_or(false);
        if !ready || plutonio_embed::init_runtime(lib).is_err() {
            return;
        }
        if let Ok(m) = plutonio_embed::OnnxE5::load(&semantic::model_dir(self.store.as_ref().expect("dati aperti"), &plutonio_embed::E5_SMALL), plutonio_embed::E5_SMALL, plutonio_embed::E5_SMALL.revision) {
            self.embedder = Some(Box::new(m));
        }
    }

    fn call(&mut self, name: &str, args: &Value) -> Option<Value> {
        if !tools().as_array().is_some_and(|t| t.iter().any(|x| x["name"] == name)) {
            return None;
        }
        if let Err(m) = self.ensure_open() {
            return Some(tool_error(&self.mask(&m)));
        }
        let r = match name {
            "progetti" => self.allowed().map(|v| json!({"progetti": v.into_iter().map(|(id, name)| json!({"id": id, "nome": name})).collect::<Vec<_>>()})).map_err(|e| e.to_string()),
            "cerca" => self.cerca(args),
            "leggi" => self.leggi(args),
            "lezioni" => self.lezioni(args),
            "componenti" => self.componenti().map_err(|e| e.to_string()),
            "proponi_nota" => self.proponi(args),
            _ => return None,
        };
        Some(match r {
            Ok(v) => {
                // Ultimo filtro: ogni testo che esce passa dal mascheratore.
                let t = self.mask(&serde_json::to_string_pretty(&v).unwrap_or_default());
                json!({"content": [{"type": "text", "text": t}], "isError": false})
            }
            Err(m) => tool_error(&self.mask(&m)),
        })
    }

    fn cerca(&mut self, args: &Value) -> Result<Value, String> {
        let pid = self.project(args)?;
        let q = args["domanda"].as_str().unwrap_or("").trim().to_string();
        if q.is_empty() {
            return Err("Scrivi che cosa cercare.".into());
        }
        let limit = args["quanti"].as_u64().unwrap_or(8).clamp(1, 30) as usize;
        self.ensure_embedder();
        let conn = self.store.as_ref().expect("dati aperti").conn();
        let p: Option<&mut dyn EmbeddingProvider> = match self.embedder.as_mut() {
            Some(b) => Some(b.as_mut()),
            None => None,
        };
        let r = semantic::search(conn, p, &pid, &q, limit).map_err(|e| e.message)?;
        let hits: Vec<Value> = r
            .results
            .iter()
            .map(|h| json!({"titolo": h.title, "versione": h.version_id, "numero_versione": h.version, "sezione": h.section,
                "righe": format!("{}-{}", h.line_start, h.line_end), "testo": h.snippet, "stato": h.epistemic_status, "trovato_per": h.matched_by}))
            .collect();
        Ok(json!({"progetto": pid, "per_significato": r.semantic.active, "nota": r.semantic.reason, "risultati": hits}))
    }

    fn leggi(&self, args: &Value) -> Result<Value, String> {
        let pid = self.project(args)?;
        let vid = args["versione"].as_str().unwrap_or("");
        let visible = format!("SELECT id FROM ({})", plutonio_brain::search::VISIBLE_CHUNKS);
        let mut q = self
            .store
            .as_ref()
            .expect("dati aperti")
            .conn()
            .prepare(&format!("SELECT c.line_start, c.line_end, c.section, c.text FROM chunk c WHERE c.version_id = ?2 AND c.id IN ({visible}) ORDER BY c.ordinal"))
            .map_err(|e| e.to_string())?;
        let from = args["da_riga"].as_i64().unwrap_or(1);
        let to = args["a_riga"].as_i64().unwrap_or(i64::MAX);
        let parts: Vec<Value> = q
            .query_map(params![pid, vid], |r| Ok((r.get::<_, Option<i64>>(0)?.unwrap_or(1), r.get::<_, Option<i64>>(1)?.unwrap_or(1), r.get::<_, Option<String>>(2)?, r.get::<_, String>(3)?)))
            .map_err(|e| e.to_string())?
            .filter_map(|r| r.ok())
            .filter(|(s, e, _, _)| *e >= from && *s <= to)
            .map(|(s, e, sec, t)| json!({"righe": format!("{s}-{e}"), "sezione": sec, "testo": t}))
            .collect();
        if parts.is_empty() {
            return Err("Documento non trovato in questo progetto (o non visibile a Claude).".into());
        }
        let title: Option<String> = self
            .store
            .as_ref()
            .expect("dati aperti")
            .conn()
            .query_row("SELECT ki.title FROM knowledge_version kv JOIN knowledge_item ki ON ki.id = kv.item_id WHERE kv.id = ?1", [vid], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        Ok(json!({"titolo": title, "versione": vid, "parti": parts}))
    }

    fn lezioni(&self, args: &Value) -> Result<Value, String> {
        let pid = self.project(args)?;
        let mut q = self
            .store
            .as_ref()
            .expect("dati aperti")
            .conn()
            .prepare(
                "SELECT ki.title, (SELECT group_concat(c.text, char(10)) FROM chunk c WHERE c.version_id = kv.id) FROM knowledge_item ki
                 JOIN lesson_review lr ON lr.item_id = ki.id
                 JOIN knowledge_version kv ON kv.item_id = ki.id AND kv.version = (SELECT max(version) FROM knowledge_version WHERE item_id = ki.id)
                 WHERE ki.project_id = ?1 AND lr.stage IN ('approved','published') AND ki.state <> 'archived' ORDER BY lr.approved_at",
            )
            .map_err(|e| e.to_string())?;
        let rows: Vec<Value> = q
            .query_map([&pid], |r| Ok(json!({"titolo": r.get::<_, String>(0)?, "testo": r.get::<_, Option<String>>(1)?})))
            .map_err(|e| e.to_string())?
            .filter_map(|r| r.ok())
            .collect();
        Ok(json!({"progetto": pid, "lezioni": rows}))
    }

    fn componenti(&self) -> rusqlite::Result<Value> {
        let conn = self.store.as_ref().expect("dati aperti").conn();
        let mut q = conn.prepare(
            "SELECT DISTINCT c.name, c.component_type FROM installation i JOIN install_plan p ON p.id = i.plan_id
             JOIN component_version v ON v.id = p.version_id JOIN component c ON c.id = v.component_id
             WHERE i.state = 'installed' AND i.health_status = 'ok'
               AND NOT EXISTS (SELECT 1 FROM installation j WHERE j.previous_installation_id = i.id AND j.state IN ('installed','disabled','removed'))
             ORDER BY c.name",
        )?;
        let parts: Vec<Value> = q.query_map([], |r| Ok(json!({"nome": r.get::<_, String>(0)?, "tipo": r.get::<_, String>(1)?})))?.filter_map(|r| r.ok()).collect();
        let mut q = conn.prepare("SELECT name, status FROM connector_installation WHERE state IN ('added','present') ORDER BY name")?;
        let conns: Vec<Value> = q.query_map([], |r| Ok(json!({"nome": r.get::<_, String>(0)?, "stato": r.get::<_, String>(1)?})))?.filter_map(|r| r.ok()).collect();
        let mut q = conn.prepare(
            "SELECT json_extract(e.entry_json, '$.name'), json_extract(e.entry_json, '$.program.command'), p.version FROM program_installation p
             JOIN expected_component e ON e.id = p.expected_id WHERE p.state IN ('installed','present') ORDER BY 1",
        )?;
        let progs: Vec<Value> = q
            .query_map([], |r| Ok(json!({"nome": r.get::<_, Option<String>>(0)?, "comando": r.get::<_, Option<String>>(1)?, "versione": r.get::<_, String>(2)?})))?
            .filter_map(|r| r.ok())
            .collect();
        Ok(json!({"plugin_e_skill": parts, "connettori": conns, "programmi": progs}))
    }

    fn proponi(&self, args: &Value) -> Result<Value, String> {
        let pid = self.project(args)?;
        let title = args["titolo"].as_str().unwrap_or("").trim();
        let body = args["testo"].as_str().unwrap_or("").trim();
        if title.is_empty() || body.is_empty() || title.chars().count() > 200 || body.chars().count() > 20000 {
            return Err("Servono un titolo (fino a 200 caratteri) e un testo (fino a 20.000).".into());
        }
        let conn = self.store.as_ref().expect("dati aperti").conn();
        let pending: i64 = conn
            .query_row("SELECT count(*) FROM brain_proposal WHERE project_id = ?1 AND decision IS NULL", [&pid], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if pending >= MAX_PENDING {
            return Err("Ci sono già molte note in attesa: Valerio deve prima decidere in Plutonio.".into());
        }
        // Il segreto non entra nemmeno nella coda.
        let (title, body) = (self.mask(title), self.mask(body));
        let id = ulid::Ulid::generate().to_string();
        conn.execute(
            "INSERT INTO brain_proposal (id, project_id, title, body, source, created_at) VALUES (?1, ?2, ?3, ?4, 'claude_code', strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
            params![id, pid, title, body],
        )
        .map_err(|e| e.to_string())?;
        Ok(json!({"proposta": id, "salvata_nel_second_brain": false, "messaggio": "Proposta registrata. Valerio la vede in Plutonio («Second Brain») e decide se tenerla."}))
    }
}
