//! «Prepara tutto» (D-40, blueprint della Fase 9 §5-quinquies, tappa 9.5).
//!
//! Un solo gesto della persona registra il consenso permanente; poi l'app aperta chiama
//! `setup_prepare_tick` (circa ogni secondo) e ogni chiamata fa avanzare il lavoro di un passo:
//! prendere da GitHub le voci previste (sola lettura, commit fissato), verificarle (Fase 3),
//! approvarle col consenso (solo se la verifica non le blocca), installarle in Claude Code.
//! Niente servizi in sottofondo: se l'app si chiude, si riprende dal piano alla prossima volta.
//! Connettori e programmi esterni arrivano con le tappe 9.6 e 9.7: per ora sono elencati come «in attesa».
use crate::bridge;
use plutonio_core::consent;
use plutonio_core::store::Store;
use plutonio_core::{AppError, ErrorCode};
use plutonio_multipc::align;
use serde_json::{json, Value};
use rusqlite::OptionalExtension;

type Result<T> = std::result::Result<T, AppError>;

/// Il lavoro in corso, tenuto in memoria dall'host.
#[derive(Debug, Clone, Default)]
pub struct Prepare {
    phase: Phase,
    imports: Vec<Import>,
    audit_run: Option<String>,
    queue: Vec<(String, String, String)>, // (scheda prevista, versione, nome)
    connectors: Vec<(String, String)>,     // (scheda prevista, nome)
    programs: Vec<(String, String)>,       // (scheda prevista, nome), dipendenze prima
    bridge: Bridge,
    hooks_done: bool,
    repair: bool,
    pub log: Vec<Value>,
}

#[derive(Debug, Clone, Default, PartialEq)]
enum Phase {
    #[default]
    Start,
    Importing,
    Auditing,
    Approving,
    Installing,
    Done,
}

/// Il plugin `plutonio` (tappa 9.9): si genera per ultimo, così elenca tutto ciò che è pronto.
#[derive(Debug, Clone, Default, PartialEq)]
enum Bridge {
    #[default]
    Pending,
    Importing(String),
    Auditing(String),
    Done,
}

#[derive(Debug, Clone)]
struct Import {
    expected: String,
    job: String,
    done: bool,
}

/// Le operazioni che servono all'host: chiamare i comandi che esistono già e leggere il database.
pub trait Ops {
    fn call(&mut self, command: &str, args: Value) -> Result<Value>;
    fn store(&self) -> &Store;
    fn store_mut(&mut self) -> &mut Store;
}

fn item(log: &mut Vec<Value>, expected: &str, name: &str, what: &str, outcome: &str, detail: impl Into<String>) {
    log.push(json!({"expected_id": expected, "name": name, "what": what, "outcome": outcome, "detail": detail.into()}));
}

impl Prepare {
    pub fn phase(&self) -> &'static str {
        match self.phase {
            Phase::Start => "start",
            Phase::Importing => "importing",
            Phase::Auditing => "auditing",
            Phase::Approving => "approving",
            Phase::Installing => "installing",
            Phase::Done => "done",
        }
    }

    pub fn done(&self) -> bool {
        self.phase == Phase::Done
    }

    pub fn status(&self) -> Value {
        let count = |o: &str| self.log.iter().filter(|l| l["outcome"] == o).count();
        json!({
            "phase": self.phase(),
            "mode": if self.repair { "repair" } else { "prepare" },
            "done": self.done(),
            "pending_imports": self.imports.iter().filter(|i| !i.done).count(),
            "queue": self.queue.len() + self.connectors.len() + self.programs.len(),
            "ok": count("ok"), "skipped": count("skipped"), "waiting": count("waiting"), "failed": count("failed"), "blocked": count("blocked"),
            "log": self.log,
        })
    }

    /// Un passo. Non lancia mai errori per una singola voce: li annota e prosegue.
    /// «Ripara» 1.1.0 (D-55): connettori (anche la nuova registrazione di `plutonio-brain`), nuova verifica
    /// del catalogo con le regole in vigore, nessuna installazione di plugin, skill o programmi.
    pub fn repair() -> Prepare {
        Prepare { repair: true, ..Default::default() }
    }

    pub fn tick(&mut self, ops: &mut dyn Ops) -> Result<Value> {
        if consent::active(ops.store().conn())?.is_none() {
            return Err(AppError::new(ErrorCode::ApprovalRequired, "La configurazione automatica è stata fermata: premi di nuovo «Prepara tutto» per riprenderla."));
        }
        match self.phase {
            Phase::Start => self.start(ops)?,
            Phase::Importing => self.importing(ops)?,
            Phase::Auditing => self.auditing(ops)?,
            Phase::Approving => self.approving(ops)?,
            Phase::Installing => self.installing(ops)?,
            Phase::Done => {}
        }
        Ok(self.status())
    }

    fn start(&mut self, ops: &mut dyn Ops) -> Result<()> {
        align::seed_base(ops.store())?;
        bridge::ensure_expected(ops.store())?;
        let plan = align::plan(ops.store())?;
        for it in plan["items"].as_array().cloned().unwrap_or_default() {
            let id = it["id"].as_str().unwrap_or_default().to_string();
            let name = it["name"].as_str().unwrap_or(&id).to_string();
            let action = it["action"].as_str().unwrap_or("none");
            // «Ripara» prende anche i testi dei moduli (1.6.1, D-63): solo nel catalogo, non si installano.
            if self.repair && !matches!(action, "add_connector" | "configure_connector" | "brain_connector" | "connector_url") && !(action == "import" && (new_in_this_release(ops.store(), &id) || it["gate"] == "module")) {
                continue;
            }
            match action {
                "import" => {
                    let entry: Value = ops
                        .store()
                        .conn()
                        .query_row("SELECT entry_json FROM expected_component WHERE id = ?1", [&id], |r| r.get::<_, String>(0))
                        .ok()
                        .and_then(|t| serde_json::from_str(&t).ok())
                        .unwrap_or(Value::Null);
                    let Some(repo) = entry["source"]["url"].as_str().and_then(align::repo_key) else {
                        item(&mut self.log, &id, &name, "import", "waiting", "Fonte non su GitHub: da controllare a mano.");
                        continue;
                    };
                    let mut source = json!({"kind": "github", "repo": repo});
                    if let Some(c) = entry["source"]["commit"].as_str().filter(|c| *c != "unknown") {
                        source["ref"] = json!(c);
                    }
                    let started = ops
                        .call("import_preview", json!({"source": source}))
                        .and_then(|p| {
                            let job = p["job_id"].as_str().unwrap_or_default().to_string();
                            ops.call("import_start", json!({"job_id": job})).map(|_| job)
                        });
                    match started {
                        Ok(job) => self.imports.push(Import { expected: id, job, done: false }),
                        Err(e) => item(&mut self.log, &id, &name, "import", "failed", e.message),
                    }
                }
                "add_connector" | "configure_connector" | "brain_connector" => self.connectors.push((id.clone(), name.clone())),
                "connector_url" => item(&mut self.log, &id, &name, "connector", "waiting", it["reason"].as_str().unwrap_or("Serve l'indirizzo del servizio.")),
                "install_program" => self.programs.push((id.clone(), name.clone())),
                "manual" => item(&mut self.log, &id, &name, "manual", "waiting", it["reason"].as_str().unwrap_or("Da controllare a mano.")),
                _ => {}
            }
        }
        // «Ripara»: il connettore del Second Brain si ricontrolla sempre (nuova registrazione se gli argomenti
        // sono vecchi, blueprint 1.1.0 §6.4), anche quando il piano lo dà per pronto.
        if self.repair && !self.connectors.iter().any(|(id, _)| id == consent::BRAIN_ID) {
            let excluded: bool = ops.store().conn().query_row("SELECT excluded FROM expected_component WHERE id = ?1", [consent::BRAIN_ID], |r| r.get::<_, i64>(0)).map(|e| e == 1).unwrap_or(true);
            if !excluded {
                self.connectors.push((consent::BRAIN_ID.to_string(), "Second Brain in Claude Code (connettore plutonio-brain)".to_string()));
            }
        }
        // Prima le dipendenze (uv, FFmpeg), poi chi le usa.
        let required: std::collections::BTreeSet<String> = plan["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|it| it["id"].as_str())
            .filter_map(|id| ops.store().conn().query_row("SELECT entry_json FROM expected_component WHERE id = ?1", [id], |r| r.get::<_, String>(0)).ok())
            .filter_map(|t| serde_json::from_str::<Value>(&t).ok())
            .flat_map(|e| e["program"]["requires"].as_array().cloned().unwrap_or_default())
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        self.programs.sort_by_key(|(id, _)| !required.contains(id));
        self.phase = if self.imports.is_empty() { Phase::Auditing } else { Phase::Importing };
        Ok(())
    }

    fn importing(&mut self, ops: &mut dyn Ops) -> Result<()> {
        for imp in self.imports.iter_mut().filter(|i| !i.done) {
            let s = ops.call("import_status", json!({"job_id": imp.job}))?;
            match s["status"].as_str() {
                Some("running") | Some("pending") | Some("queued") => {}
                Some("completed") => {
                    imp.done = true;
                    item(&mut self.log, &imp.expected, &imp.expected, "import", "ok", "Preso da GitHub in sola lettura.");
                }
                other => {
                    imp.done = true;
                    let why = s["error"]["message"].as_str().map(str::to_string).unwrap_or_else(|| format!("stato {}", other.unwrap_or("?")));
                    item(&mut self.log, &imp.expected, &imp.expected, "import", "failed", why);
                }
            }
        }
        if self.imports.iter().all(|i| i.done) {
            self.phase = Phase::Auditing;
        }
        Ok(())
    }

    fn auditing(&mut self, ops: &mut dyn Ops) -> Result<()> {
        match &self.audit_run {
            None => {
                let r = ops.call("audit_start", json!({"scope": {"kind": "all"}}))?;
                self.audit_run = r["id"].as_str().map(str::to_string);
            }
            Some(run) => {
                let s = ops.call("audit_status", json!({"run_id": run}))?;
                match s["status"].as_str() {
                    Some("running") => {}
                    Some("completed") => self.phase = Phase::Approving,
                    _ => {
                        item(&mut self.log, "", "verifica", "audit", "failed", s["error"]["message"].as_str().unwrap_or("La verifica non è finita."));
                        self.phase = Phase::Approving;
                    }
                }
            }
        }
        Ok(())
    }

    fn approving(&mut self, ops: &mut dyn Ops) -> Result<()> {
        // «Ripara» (D-55 fino alla 1.3.0; dalla 1.4.0, blueprint §4): nessun plugin, skill o programma nuovo, salvo le
        // voci della base che entrano con questa versione (`rollout`), per completare lo Standard con un solo avvio.

        // Versioni più recenti dei componenti importati, raggruppate per scheda prevista.
        let rows: Vec<(String, String, String)> = {
            let mut stmt = ops.store().conn().prepare(
                "SELECT v.id, c.name, c.component_type FROM component c JOIN component_version v ON v.component_id = c.id
                 WHERE c.archived_at IS NULL AND v.created_at = (SELECT MAX(created_at) FROM component_version w WHERE w.component_id = c.id)
                 ORDER BY c.name",
            )?;
            let r = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<Vec<_>, _>>()?;
            r
        };
        // Che cosa c'è già in Claude Code fuori da Plutonio (D-39): un plugin con lo stesso nome preso da un
        // altro elenco non si installa una seconda volta (doppione visto sul PC di Valerio il 2026-12-08, «ecc»).
        let _ = ops.call("install_existing_scan", json!({"plugins_only": true}));
        let mut by_expected: std::collections::BTreeMap<String, Vec<(String, String, String)>> = Default::default();
        for (vid, name, kind) in rows {
            match consent::expected_match(ops.store().conn(), &vid)? {
                // Il plugin del ponte ha il suo giro, alla fine (bridge_step).
                Some(consent::Match::Named(exp)) if exp != consent::BRIDGE_ID => by_expected.entry(exp).or_default().push((vid, name, kind)),
                // Solo i componenti nominati uno per uno nella base (D-54 punto 4, blueprint 1.1.0 §4).
                Some(consent::Match::Unnamed(exp)) if matches!(kind.as_str(), "plugin" | "skill") => {
                    item(&mut self.log, &exp, &name, "install", "skipped", "Non nominato nella base: resta nel catalogo, non si installa.");
                }
                _ => {}
            }
        }
        if self.repair {
            by_expected.retain(|exp, _| new_in_this_release(ops.store(), exp));
        }
        for (exp, parts) in by_expected {
            let named_list = ops
                .store()
                .conn()
                .query_row("SELECT entry_json FROM expected_component WHERE id = ?1", [&exp], |r| r.get::<_, String>(0))
                .ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                .is_some_and(|e| e["components"].is_array());
            let mut plugins: Vec<&(String, String, String)> = vec![];
            // Due plugin con lo stesso nome nella stessa fonte (un plugin.json nella radice e uno in una
            // sottocartella, come `impeccable` e `hallmark`): Claude Code ne tiene uno solo. Si installa
            // quello già in salute, altrimenti il primo; l'altro si segna come doppione.
            for p in parts.iter().filter(|p| p.2 == "plugin") {
                match plugins.iter().position(|q| q.1 == p.1) {
                    None => plugins.push(p),
                    Some(i) => {
                        let (keep, drop) = if installed_ok(ops.store(), &p.0)? && !installed_ok(ops.store(), &plugins[i].0)? { (p, plugins[i]) } else { (plugins[i], p) };
                        plugins[i] = keep;
                        item(&mut self.log, &exp, &drop.1, "install", "skipped", "Doppione: la stessa fonte ha un altro plugin con questo nome, si installa uno solo.");
                    }
                }
            }
            // Scheda con `components`: tutti e soli i nominati. Scheda su una sottocartella: come prima,
            // il plugin di quella cartella (le sue skill viaggiano dentro), altrimenti le skill sciolte.
            let loose = || parts.iter().filter(|p| matches!(p.2.as_str(), "skill" | "agent" | "command"));
            let chosen: Vec<&(String, String, String)> = if named_list {
                plugins.into_iter().chain(loose()).collect()
            } else if plugins.is_empty() {
                loose().collect()
            } else {
                plugins
            };
            for (vid, name, kind) in chosen {
                if installed_ok(ops.store(), vid)? {
                    item(&mut self.log, &exp, name, "install", "skipped", "Già installato e in salute: non si reinstalla.");
                    continue;
                }
                if kind == "plugin" {
                    if let Some(m) = elsewhere(ops.store(), name)? {
                        item(&mut self.log, &exp, name, "install", "skipped", format!("Già in Claude Code dall'elenco «{m}», installato fuori da Plutonio: non si installa un doppione."));
                        continue;
                    }
                }
                // 1.6.1 (D-63): le voci dei moduli si accendono dalla scheda Moduli; per «Ripara» non sono un errore.
                if matches!(consent::gate_for_version(ops.store().conn(), vid, consent::PLUTONIO_VERSION)?, Some((_, "module", _))) {
                    item(&mut self.log, &exp, name, "install", "skipped", "Nei moduli: si accende dalla scheda «Moduli», solo dove serve.");
                    continue;
                }
                // D-56: un componente con parti che eseguono programmi resta «in attesa» del registro degli hook.
                let exec = executable_parts(ops.store(), vid)?;
                if !exec.is_empty() {
                    item(&mut self.log, &exp, name, "install", "waiting", format!(
                        "In attesa: contiene parti che eseguono programmi ({}); si potrà accettare plugin per plugin con il registro degli hook, versione 1.5.0.",
                        exec.join("; ")
                    ));
                    continue;
                }
                let r = consent::auto_approve(ops.store_mut(), vid)?;
                if r["approved"] == true {
                    self.queue.push((exp.clone(), vid.clone(), name.clone()));
                } else {
                    let why = r["message"].as_str().or(r["reason"].as_str()).unwrap_or("non approvato").to_string();
                    let outcome = if r["reason"] == "no_pinned_commit" { "waiting" } else { "blocked" };
                    item(&mut self.log, &exp, name, "approve", outcome, why);
                }
            }
        }
        self.phase = Phase::Installing;
        Ok(())
    }

    fn installing(&mut self, ops: &mut dyn Ops) -> Result<()> {
        let Some((exp, vid, name)) = self.queue.first().cloned() else {
            // Dopo i plugin e le skill, i connettori: uno per passo (D-40, tappa 9.6).
            if let Some((exp, name)) = self.connectors.first().cloned() {
                self.connectors.remove(0);
                let call = if exp == consent::BRAIN_ID {
                    ops.call("install_connector_brain", json!({}))
                } else {
                    ops.call("install_connector_add", json!({"expected_id": exp}))
                };
                match call {
                    Ok(v) => {
                        let (outcome, why) = match v["state"].as_str().unwrap_or("") {
                            "added" if v["reregistered"] == true => ("ok", "Registrato di nuovo in Claude Code con la cartella dei dati giusta.".to_string()),
                            "added" if v["already"] == true => ("skipped", "Già presente in Claude Code: non si aggiunge di nuovo.".to_string()),
                            "added" if exp == consent::BRAIN_ID => ("ok", "Registrato in Claude Code: Claude può leggere il Second Brain dei progetti a cui hai dato il consenso.".to_string()),
                            "added" => ("ok", connector_note(&v)),
                            "present" => ("skipped", "In Claude Code c'era già lo stesso connettore: lasciato com'è.".to_string()),
                            "conflict" => ("blocked", "In Claude Code c'è già un connettore con questo nome e un altro indirizzo: Plutonio non lo sovrascrive.".to_string()),
                            "needs_url" => ("waiting", "Serve l'indirizzo del tuo servizio.".to_string()),
                            "skipped" => ("skipped", "Tolto dai componenti previsti.".to_string()),
                            _ => ("failed", v["detail"].as_str().unwrap_or("Claude Code non ha aggiunto il connettore.").to_string()),
                        };
                        item(&mut self.log, &exp, &name, "connector", outcome, why);
                    }
                    Err(e) if exp == consent::BRAIN_ID => item(&mut self.log, &exp, &name, "connector", "waiting", e.message),
                    Err(e) => item(&mut self.log, &exp, &name, "connector", "failed", e.message),
                }
            }
            else if let Some((exp, name)) = self.programs.first().cloned() {
                // Programmi esterni (tappa 9.7): uno alla volta, in sottofondo; si richiama finché lavora.
                match ops.call("install_program_install", json!({"expected_id": exp})) {
                    Ok(v) if matches!(v["state"].as_str(), Some("running" | "busy")) => {}
                    Ok(v) => {
                        self.programs.remove(0);
                        let (outcome, why) = match v["state"].as_str().unwrap_or("") {
                            "installed" if v["already"] == true => ("skipped", "Già installato: non si reinstalla.".to_string()),
                            "installed" => ("ok", format!("Installato ({}).", v["command"].as_str().unwrap_or(""))),
                            "present" => ("skipped", format!("C'era già su questo computer (versione {}).", v["version"].as_str().unwrap_or("?"))),
                            "not_installable" => ("waiting", v["reason"].as_str().unwrap_or("Nessun canale ufficiale.").to_string()),
                            "waiting" if v["reason"] == "requires" => ("waiting", format!("Aspetta prima «{}».", v["requires"].as_str().unwrap_or("?"))),
                            "waiting" => ("waiting", v["message"].as_str().unwrap_or("Manca un programma che serve.").to_string()),
                            "skipped" => ("skipped", "Tolto dai componenti previsti.".to_string()),
                            _ => ("failed", v["detail"].as_str().unwrap_or("Installazione non riuscita.").to_string()),
                        };
                        item(&mut self.log, &exp, &name, "program", outcome, why);
                    }
                    Err(e) => {
                        self.programs.remove(0);
                        item(&mut self.log, &exp, &name, "program", "waiting", e.message);
                    }
                }
            }
            else if self.bridge != Bridge::Done {
                self.bridge_step(ops)?;
            }
            if self.connectors.is_empty() && self.programs.is_empty() && self.bridge == Bridge::Done {
                self.phase = Phase::Done;
            }
            return Ok(());
        };
        self.queue.remove(0);
        let r = ops
            .call("install_prepare", json!({"action": "install", "version_id": vid, "scope": "user"}))
            .and_then(|p| ops.call("install_run", json!({"installation_id": p["installation_id"]})));
        match r {
            Ok(v) if v["installation"]["state"] == "installed" => item(&mut self.log, &exp, &name, "install", "ok", "Installato in Claude Code (per tutti i progetti)."),
            Ok(v) => item(&mut self.log, &exp, &name, "install", "failed", v["result"]["error"]["message"].as_str().unwrap_or("Installazione non riuscita.")),
            Err(e) if e.details["duplicate"] == true => item(&mut self.log, &exp, &name, "install", "skipped", e.message),
            // Stesso testo di `plutonio_adapter_claude::plan::ALREADY_INSTALLED` (crate non visibile da qui).
            Err(e) if e.message == "Il plugin è già installato in questo posto." => {
                item(&mut self.log, &exp, &name, "install", "skipped", "In Claude Code c'è già un plugin con questo nome, installato da Plutonio da un'altra voce della stessa fonte.")
            }
            Err(e) => item(&mut self.log, &exp, &name, "install", "failed", e.message),
        }
        // Finiti plugin e skill, il turno successivo passa a connettori, programmi e ponte.
        Ok(())
    }
}

impl Prepare {
    /// Ponte (D-38; di nuovo attivo dalla 1.4.0, D-60): aggiorna `routing.json`, scrive la regola, genera il
    /// plugin `plutonio`, lo importa dalla cartella dei dati, lo verifica, passa il controllo delle impronte
    /// (percorso dedicato), lo approva con il consenso permanente e lo installa o lo aggiorna. Se nulla è
    /// cambiato, non fa nulla. Vale per «Prepara tutto» e per «Ripara».
    fn bridge_step(&mut self, ops: &mut dyn Ops) -> Result<()> {
        if self.bridge == Bridge::Pending {
            // `routing.json` (blueprint 1.2.0 §5): solo nella cartella dei dati di Plutonio.
            match crate::routing::write(ops.store()) {
                Ok(r) => item(&mut self.log, "plutonio/routing", "Tabella «quando usare cosa» (routing.json)", "routing", "ok", format!(
                    "Aggiornata nei dati di Plutonio: {} settori, {} righe con componenti pronti, {} voci non ancora pronte.",
                    r["sectors"], r["rows"], r["omitted"]
                )),
                Err(e) => item(&mut self.log, "plutonio/routing", "Tabella «quando usare cosa» (routing.json)", "routing", "failed", e.message),
            }
        }
        self.bridge_step_inner(ops)?;
        if self.bridge == Bridge::Done && !self.hooks_done {
            self.hooks_done = true;
            self.hooks_step(ops);
        }
        Ok(())
    }

    /// Hook di Plutonio (1.5.0, D-61): dopo il ponte, scrive `hooks-context.json` e, se cambiato, genera e installa
    /// il plugin `plutonio-hooks` con il percorso dedicato dell'installatore. Se il ponte è escluso, lo toglie.
    fn hooks_step(&mut self, ops: &mut dyn Ops) {
        const NAME: &str = "Hook di Plutonio in Claude Code";
        let id = "plutonio/hook";
        let excluded: bool = ops.store().conn().query_row("SELECT excluded FROM expected_component WHERE id = ?1", [plutonio_core::consent::BRIDGE_ID], |r| r.get::<_, i64>(0)).map(|e| e == 1).unwrap_or(false);
        let env = ops.call("install_environment", json!({})).unwrap_or(json!({}));
        let exe = env["hook_exe"].as_str().or(env["data"]["hook_exe"].as_str()).map(std::path::PathBuf::from);
        let config = env["config_dir"].as_str().or(env["data"]["config_dir"].as_str()).map(std::path::PathBuf::from);
        let Some(exe) = exe else {
            item(&mut self.log, id, NAME, "install", "skipped", "Gli hook si installano solo dall'app installata.");
            return;
        };
        // Regole di permesso approvate (risposta 11, D-61): solo quelle che mancano, dopo una copia del file.
        if let Some(c) = config.as_deref() {
            const PNAME: &str = "Regole di permesso in Claude Code";
            let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
            match crate::permissions::apply(c, ops.store().data_dir(), ms) {
                Ok(v) if v["changed"] == true => item(&mut self.log, "plutonio/permessi", PNAME, "install", "ok", format!(
                    "Aggiunte {} regole: niente lettura o modifica di ~/.ssh e ~/.aws, conferma prima di git push. Copia del file salvata.", v["added"].as_array().map_or(0, Vec::len)
                )),
                Ok(_) => item(&mut self.log, "plutonio/permessi", PNAME, "install", "skipped", "Già presenti."),
                Err(e) => item(&mut self.log, "plutonio/permessi", PNAME, "install", "failed", e.message),
            }
        }
        if excluded {
            if let Ok(v) = ops.call("install_hooks_remove", json!({"confirmed": true})) {
                if v["was_installed"] == true {
                    item(&mut self.log, id, NAME, "remove", "ok", "Tolti, perché hai tolto Plutonio da Claude Code.");
                }
            }
            return;
        }
        let generated = match crate::hooks::generate(ops.store(), &exe, config.as_deref()) {
            Ok(g) => g,
            Err(e) => {
                item(&mut self.log, id, NAME, "install", "failed", e.message);
                return;
            }
        };
        let status = ops.call("install_hooks_status", json!({})).unwrap_or(Value::Null);
        let installed = status["installed"].as_str().map(str::to_string);
        // 1.7.2: se la cartella nell'elenco plutonio-local manca (Pulizia del 13 dicembre), si rimette anche a parità di versione.
        let in_marketplace = status["in_marketplace"] != false;
        self.modules_restage(ops);
        if installed.as_deref() == Some(generated.version.as_str()) && in_marketplace {
            item(&mut self.log, id, NAME, "install", "skipped", "Già installati e aggiornati (stato aggiornato per l'avvio).");
            return;
        }
        match ops.call("install_hooks_deploy", json!({})) {
            Ok(v) if v["state"] == "installed" => item(&mut self.log, id, NAME, "install", "ok", format!(
                "Installati in Claude Code (versione {}): avvio, custode, memoria nella compattazione, registro d'uso, indizio a ogni richiesta. Valgono dalle sessioni nuove.", generated.version
            )),
            Ok(v) => item(&mut self.log, id, NAME, "install", "failed", v["message"].as_str().unwrap_or("Installazione non riuscita.")),
            Err(e) => item(&mut self.log, id, NAME, "install", "failed", e.message),
        }
    }

    /// 1.7.2: plugin dei moduli che Claude Code ha installati ma che mancano dall'elenco plutonio-local
    /// (Pulizia del 13 dicembre): si rimettono dalla cartella generata, senza cambiare dove sono accesi.
    fn modules_restage(&mut self, ops: &mut dyn Ops) {
        modules_restage(ops, &mut self.log);
    }

    fn bridge_step_inner(&mut self, ops: &mut dyn Ops) -> Result<()> {
        const NAME: &str = "Plutonio in Claude Code";
        let id = plutonio_core::consent::BRIDGE_ID;
        match self.bridge.clone() {
            Bridge::Pending => {
                let excluded: bool = ops.store().conn().query_row("SELECT excluded FROM expected_component WHERE id = ?1", [id], |r| r.get::<_, i64>(0)).map(|e| e == 1).unwrap_or(false);
                self.rule_step(ops, excluded);
                if excluded {
                    item(&mut self.log, id, NAME, "install", "skipped", "Tolto da te dai componenti previsti.");
                    self.bridge = Bridge::Done;
                    return Ok(());
                }
                let side = bridge::claude_side(ops);
                let version = bridge::generate(ops.store(), &side.present, side.ponytail.as_deref())?.version;
                if bridge::installed(ops.store())?.is_some_and(|(_, v)| v == version) {
                    item(&mut self.log, id, NAME, "install", "skipped", "Già installato e aggiornato.");
                    self.bridge = Bridge::Done;
                    return Ok(());
                }
                let path = plutonio_core::consent::bridge_dir(ops.store().data_dir()).to_string_lossy().to_string();
                let started = ops.call("import_preview", json!({"source": {"kind": "local_dir", "path": path}})).and_then(|p| {
                    let job = p["job_id"].as_str().unwrap_or_default().to_string();
                    ops.call("import_start", json!({"job_id": job})).map(|_| job)
                });
                match started {
                    Ok(job) => self.bridge = Bridge::Importing(job),
                    Err(e) => {
                        item(&mut self.log, id, NAME, "import", "failed", e.message);
                        self.bridge = Bridge::Done;
                    }
                }
            }
            Bridge::Importing(job) => {
                let s = ops.call("import_status", json!({"job_id": job}))?;
                match s["status"].as_str() {
                    Some("running" | "pending" | "queued") => {}
                    Some("completed") => {
                        let r = ops.call("audit_start", json!({"scope": {"kind": "unverified"}}))?;
                        self.bridge = Bridge::Auditing(r["id"].as_str().unwrap_or_default().to_string());
                    }
                    _ => {
                        item(&mut self.log, id, NAME, "import", "failed", s["error"]["message"].as_str().unwrap_or("Il plugin non si è importato."));
                        self.bridge = Bridge::Done;
                    }
                }
            }
            Bridge::Auditing(run) => {
                let s = ops.call("audit_status", json!({"run_id": run}))?;
                if s["status"] == "running" {
                    return Ok(());
                }
                self.bridge = Bridge::Done;
                let Some(vid) = bridge::latest_version_id(ops.store())? else {
                    item(&mut self.log, id, NAME, "import", "failed", "Il plugin generato non è nel catalogo.");
                    return Ok(());
                };
                // Percorso dedicato (1.4.0): i file importati devono essere esattamente quelli generati.
                let problems = bridge::self_check(ops.store(), &vid)?;
                if !problems.is_empty() {
                    item(&mut self.log, id, NAME, "approve", "blocked", format!("Il plugin generato non corrisponde a ciò che Plutonio ha scritto: {}", problems.join("; ")));
                    return Ok(());
                }
                let a = consent::auto_approve(ops.store_mut(), &vid)?;
                if a["approved"] != true {
                    let why = a["message"].as_str().or(a["reason"].as_str()).unwrap_or("non approvato").to_string();
                    item(&mut self.log, id, NAME, "approve", "blocked", why);
                    return Ok(());
                }
                let prep = match bridge::installed(ops.store())? {
                    Some((current, _)) => ops.call("install_prepare", json!({"action": "update", "installation_id": current, "version_id": vid})),
                    None => ops.call("install_prepare", json!({"action": "install", "version_id": vid, "scope": "user"})),
                };
                match prep.and_then(|p| ops.call("install_run", json!({"installation_id": p["installation_id"]}))) {
                    Ok(v) if v["installation"]["state"] == "installed" => item(&mut self.log, id, NAME, "install", "ok", "Installato in Claude Code: orchestratore, tabelle per settore, pianificatore, revisore e quattro specialisti (vale dalle sessioni nuove)."),
                    Ok(v) => item(&mut self.log, id, NAME, "install", "failed", v["result"]["error"]["message"].as_str().unwrap_or("Installazione non riuscita.")),
                    Err(e) => item(&mut self.log, id, NAME, "install", "failed", e.message),
                }
            }
            Bridge::Done => {}
        }
        Ok(())
    }
}

impl Prepare {
    /// Regola sempre attiva in Claude Code (D-51): si scrive o si aggiorna con il ponte, si toglie se il ponte è escluso.
    fn rule_step(&mut self, ops: &mut dyn Ops, excluded: bool) {
        const NAME: &str = "Regola «Lavorare con Plutonio» in Claude Code";
        let id = "plutonio/regola";
        let Some(dir) = bridge::claude_config_dir(ops) else {
            item(&mut self.log, id, NAME, "install", "skipped", "Claude Code non trovato: la regola si scrive quando c'è.");
            return;
        };
        if excluded {
            if let Ok(true) = bridge::remove_rule(&dir) {
                item(&mut self.log, id, NAME, "remove", "ok", "Tolta, perché hai tolto Plutonio da Claude Code.");
            }
            return;
        }
        match bridge::write_rule(&dir, bridge::brain_connected(ops.store())) {
            Ok("ok") => item(&mut self.log, id, NAME, "install", "skipped", "Già presente e aggiornata."),
            Ok("foreign") => item(&mut self.log, id, NAME, "install", "blocked", format!("C'è già un file {} non scritto da Plutonio: non lo tocco.", bridge::RULE_FILE)),
            Ok(_) => item(&mut self.log, id, NAME, "install", "ok", "Scritta: Claude Code userà Plutonio in ogni sessione (vale dalle sessioni nuove)."),
            Err(e) => item(&mut self.log, id, NAME, "install", "failed", e.message),
        }
    }
}

/// Voce della base che entra proprio con questa versione di Plutonio (`rollout` uguale): «Ripara» la completa.
fn new_in_this_release(store: &Store, id: &str) -> bool {
    store
        .conn()
        .query_row("SELECT entry_json FROM expected_component WHERE id = ?1 AND excluded = 0", [id], |r| r.get::<_, String>(0))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .is_some_and(|e| e["rollout"].as_str() == Some(consent::PLUTONIO_VERSION))
}

fn connector_note(v: &Value) -> String {
    match v["status"].as_str() {
        Some("connected") => "Connettore aggiunto a Claude Code e collegato.".into(),
        Some("needs_auth") => "Connettore aggiunto a Claude Code: fai l'accesso in Claude con /mcp.".into(),
        _ => "Connettore aggiunto a Claude Code: per collegarlo, in Claude scrivi /mcp e fai l'accesso.".into(),
    }
}

/// Già installato da Plutonio, attivo, con controllo di salute «ok» (anche di un'altra versione dello stesso componente).
fn installed_ok(store: &Store, version_id: &str) -> Result<bool> {
    let n: i64 = store.conn().query_row(
        "SELECT count(*) FROM installation i JOIN install_plan p ON p.id = i.plan_id
         JOIN component_version v ON v.id = p.version_id
         WHERE v.component_id = (SELECT component_id FROM component_version WHERE id = ?1)
           AND i.state = 'installed' AND i.health_status = 'ok'
           AND NOT EXISTS (SELECT 1 FROM installation j WHERE j.previous_installation_id = i.id AND j.state IN ('installed','disabled','removed'))",
        [version_id],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

/// L'elenco (marketplace) da cui Claude Code ha già, fuori da Plutonio, un plugin con questo nome
/// (anche con il prefisso `plutonio-` dei nomi riservati). Dall'ultimo controllo di «Altro in Claude Code».
fn elsewhere(store: &Store, name: &str) -> Result<Option<String>> {
    let mut k = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            k.push(c.to_ascii_lowercase());
        } else if !k.ends_with('-') && !k.is_empty() {
            k.push('-');
        }
    }
    let k = k.trim_end_matches('-').to_string();
    for n in [k.clone(), format!("plutonio-{k}")] {
        let m: Option<String> = store
            .conn()
            .query_row(
                "SELECT json_extract(detail_json, '$.marketplace') FROM existing_component
                 WHERE kind = 'plugin' AND present = 1 AND state IN ('present','restored') AND json_extract(detail_json, '$.plugin') = ?1 LIMIT 1",
                [&n],
                |r| r.get(0),
            )
            .optional()?;
        if m.is_some() {
            return Ok(m);
        }
    }
    Ok(None)
}

/// 1.7.3 e 1.7.6: rimette i plugin di modulo installati che mancano dall'elenco `plutonio-local` e aggiorna quelli
/// il cui testo (specialista o kit) è cambiato. Non accende né spegne nulla.
pub fn modules_restage(ops: &mut dyn Ops, log: &mut Vec<Value>) {
    let dir = ops.store().data_dir().join("modules");
    let names: Vec<String> = std::fs::read_dir(&dir).into_iter().flatten().flatten()
        .filter(|e| e.path().join(".claude-plugin/plugin.json").is_file())
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .filter(|n| n.starts_with("plutonio-mod-"))
        .collect();
    for plugin in names {
        let Ok(st) = ops.call("install_module_status", json!({"plugin": plugin})) else { continue };
        if st["installed"].is_null() {
            continue;
        }
        let id = format!("plutonio/{plugin}");
        // 1.7.6: se il testo del modulo è cambiato (specialista o kit), si rigenera e si rimette, come per il ponte.
        let changed = match crate::modules::generate(ops.store(), plugin.trim_start_matches("plutonio-mod-")) {
            Ok(g) => g.changed,
            Err(e) => {
                item(log, &id, &plugin, "install", "failed", e.message);
                continue;
            }
        };
        let stale = st["stale_local"].as_u64().unwrap_or(0);
        if !changed && st["in_marketplace"] != false && stale == 0 {
            continue;
        }
        let done = if changed {
            "Aggiornato: lo specialista o il kit del modulo sono cambiati. Resta acceso solo dove lo era."
        } else if st["in_marketplace"] == false {
            "Rimesso nell'elenco di Plutonio: mancava dopo la Pulizia. Resta acceso solo dove lo era."
        } else {
            "Aggiornate le copie nei progetti, che erano rimaste alla versione di prima. Resta acceso solo dove lo era."
        };
        let cmd = if !changed && st["in_marketplace"] != false { "install_module_update_local" } else { "install_module_deploy" };
        match ops.call(cmd, json!({"plugin": plugin})) {
            Ok(v) if v["state"] == "installed" => item(log, &id, &plugin, "install", "ok", done),
            Ok(v) => item(log, &id, &plugin, "install", "failed", v["message"].as_str().map(str::to_string).unwrap_or_else(|| {
                let n = v["local_failed"].as_array().map_or(0, Vec::len);
                if n > 0 { format!("{} nei progetti non si {} aggiornate: i motivi sono nel registro.", plural_copies(n), if n == 1 { "è" } else { "sono" }) } else { "Non rimesso.".to_string() }
            })),
            Err(e) => item(log, &id, &plugin, "install", "failed", e.message),
        }
    }
}

fn plural_copies(n: usize) -> String {
    if n == 1 { "Una copia".to_string() } else { format!("{n} copie") }
}

/// Le parti che eseguono programmi (blueprint 1.1.0 §5.3, D-56): superfici del componente, parti eseguibili
/// dei plugin (hook, server MCP e LSP, monitor, `bin/`, script) e file eseguibili o di configurazione attiva,
/// con i percorsi misurati dalla radice del componente. Vuoto se non ce ne sono.
pub fn executable_parts(store: &Store, version_id: &str) -> Result<Vec<String>> {
    let conn = store.conn();
    let (exe, record, path, cid): (i64, String, String, String) = conn.query_row(
        "SELECT v.has_executable_surface, v.record_json, COALESCE(c.path_in_source, ''), c.id FROM component_version v JOIN component c ON c.id = v.component_id WHERE v.id = ?1",
        [version_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    let describe = |s: &Value| -> String {
        let kind = s["kind"].as_str().unwrap_or("parte eseguibile");
        let what = s["command"].as_str().or(s["file_path"].as_str()).unwrap_or("");
        let what: String = what.chars().take(160).collect();
        if what.is_empty() { kind.to_string() } else { format!("{kind}: {what}") }
    };
    let mut out: Vec<String> = vec![];
    let record: Value = serde_json::from_str(&record).unwrap_or(Value::Null);
    for s in record["version"]["executable_surfaces"].as_array().cloned().unwrap_or_default() {
        out.push(describe(&s));
    }
    if exe == 1 && out.is_empty() {
        out.push("parte eseguibile segnata dall'importazione".into());
    }
    // Parti di un plugin: i componenti figli con superfici eseguibili.
    let mut q = conn.prepare(
        "SELECT c.component_type, c.name, v.record_json FROM component c JOIN component_version v ON v.component_id = c.id
         WHERE c.parent_component_id = ?1 AND v.has_executable_surface = 1
           AND v.created_at = (SELECT MAX(created_at) FROM component_version w WHERE w.component_id = c.id) ORDER BY c.name",
    )?;
    let kids: Vec<(String, String, String)> = q.query_map([&cid], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?;
    for (kind, name, rec) in kids {
        let rec: Value = serde_json::from_str(&rec).unwrap_or(Value::Null);
        let surf: Vec<String> = rec["version"]["executable_surfaces"].as_array().cloned().unwrap_or_default().iter().map(describe).collect();
        out.push(if surf.is_empty() { format!("{kind} «{name}»") } else { format!("{kind} «{name}» ({})", surf.join(", ")) });
    }
    // File della versione, misurati dalla radice del componente.
    let root = consent::component_root(&path);
    let prefix = if root.is_empty() { String::new() } else { format!("{root}/") };
    let mut q = conn.prepare("SELECT path FROM component_file WHERE version_id = ?1 ORDER BY path")?;
    let files: Vec<String> = q.query_map([version_id], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
    for f in files {
        let rel = f.strip_prefix(&prefix).unwrap_or(&f);
        if rel.starts_with(".git/") || rel.split('/').any(|d| d == ".github") {
            continue;
        }
        if is_executable_path(rel) && !out.iter().any(|o| o.contains(rel)) {
            out.push(format!("file {rel}"));
        }
    }
    out.dedup();
    out.truncate(20);
    Ok(out)
}

/// Percorso (relativo alla radice del plugin) di una parte che esegue programmi o configura Claude Code.
pub fn is_executable_path(rel: &str) -> bool {
    let lower = rel.to_ascii_lowercase();
    let base = lower.rsplit('/').next().unwrap_or(&lower);
    let first = lower.split('/').next().unwrap_or("");
    matches!(first, "hooks" | "monitors" | "bin")
        || ["hooks.json", ".mcp.json", ".lsp.json", "settings.json", "settings.local.json", "monitors.json"].contains(&base)
        || [".exe", ".dll", ".so", ".dylib", ".bat", ".cmd", ".ps1", ".sh", ".bash", ".zsh", ".py", ".js", ".mjs", ".cjs", ".ts", ".jar", ".msi", ".com", ".scr", ".vbs", ".rb", ".pl"].iter().any(|e| base.ends_with(e))
}
