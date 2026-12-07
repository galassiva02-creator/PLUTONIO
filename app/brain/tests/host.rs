//! Tappa 7.6: comandi `brain_*` attraverso l'host, con il modello finto (P7-06 / T-16 e parte di P7-16).
use plutonio_brain::host::{BrainHost, EmbedSource, Inner};
use plutonio_core::{AppError, ErrorCode, Store};
use plutonio_model::{ModelProvider, ScriptedProvider};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

const T: &str = "2026-12-07T22:30:00Z";
const A: &str = "01JG7PRJA00000000000000000";
const B: &str = "01JG7PRJB00000000000000000";

struct Fake(Store);
impl Inner for Fake {
    fn handle(&mut self, r: &Value) -> Result<Value, AppError> {
        Ok(json!({"passed_down": r["command"]}))
    }
    fn store(&self) -> &Store {
        &self.0
    }
    fn store_mut(&mut self) -> &mut Store {
        &mut self.0
    }
    fn log(&self, _: &str, _: &str) {}
}

struct Shared(ScriptedProvider);
// Le prove girano in un filo solo per richiesta: basta per il finto.
unsafe impl Sync for Shared {}
unsafe impl Send for Shared {}
impl ModelProvider for Shared {
    fn name(&self) -> &'static str { "scripted" }
    fn preflight(&self) -> Result<plutonio_model::RuntimeInfo, plutonio_model::ModelError> { self.0.preflight() }
    fn call(&self, r: &plutonio_model::ModelRequest) -> Result<plutonio_model::ModelReply, plutonio_model::ModelError> { self.0.call(r) }
}

fn host(model: Option<Arc<dyn ModelProvider + Send + Sync>>) -> (tempfile::TempDir, BrainHost<Fake>) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    for (id, n) in [(A, "A"), (B, "B")] {
        store.conn().execute("INSERT INTO project (id, name, created_at) VALUES (?1, ?2, ?3)", [id, n, T]).unwrap();
    }
    (dir, BrainHost::new(Fake(store), model, None, EmbedSource::TestHashing))
}

fn call(h: &mut BrainHost<Fake>, command: &str, args: Value) -> Result<Value, AppError> {
    h.handle(&json!({"command": command, "args": args}))
}

#[test]
fn p7_06_versions_sections_lines_and_open() {
    let (_d, mut h) = host(None);
    assert_eq!(call(&mut h, "project_list", json!({})).unwrap()["passed_down"], "project_list");
    call(&mut h, "brain_add_text", json!({"project_id": A, "name": "guida.md", "text": "# Guida\n\n## Installare\nPrima si fa il backup.\n"})).unwrap();
    let v2 = "# Guida\n\n## Installare\nPrima si fa il backup.\n\n## Rimuovere\nPer togliere un plugin si usa rimozione e ripristino.\n";
    let a = call(&mut h, "brain_add_text", json!({"project_id": A, "name": "guida.md", "text": v2})).unwrap();
    assert_eq!(a["version"], 2);
    let r = call(&mut h, "brain_search", json!({"project_id": A, "query": "ripristino"})).unwrap();
    assert_eq!(r["semantic"]["active"], true, "{r}");
    let hit = &r["results"][0];
    assert_eq!((hit["version"].clone(), hit["section"].clone(), hit["line_start"].clone(), hit["line_end"].clone()), (json!(2), json!("Rimuovere"), json!(6), json!(7)), "{hit}");
    let open = call(&mut h, "brain_open", json!({"project_id": A, "version_id": hit["version_id"]})).unwrap();
    assert_eq!(open["text"], v2);
    // un altro progetto non apre la versione
    assert_eq!(call(&mut h, "brain_open", json!({"project_id": B, "version_id": hit["version_id"]})).unwrap_err().code, ErrorCode::NotFound);
    let item = call(&mut h, "brain_item", json!({"project_id": A, "item_id": hit["item_id"]})).unwrap();
    assert_eq!(item["versions"].as_array().unwrap().len(), 2);
    // richieste fuori schema: rifiutate
    assert_eq!(call(&mut h, "brain_model_download", json!({})).unwrap_err().code, ErrorCode::ValidationFailed);
    assert_eq!(call(&mut h, "brain_settings_set", json!({"project_id": A, "use_in_tasks": true})).unwrap_err().code, ErrorCode::ValidationFailed);
    assert_eq!(call(&mut h, "brain_add_text", json!({"project_id": A, "name": "../x.md", "text": "x"})).unwrap_err().code, ErrorCode::ValidationFailed);
}

#[test]
fn ask_share_and_settings_through_host() {
    let model = Arc::new(Shared(ScriptedProvider::default()));
    let (_d, mut h) = host(Some(model.clone()));
    call(&mut h, "brain_add_text", json!({"project_id": A, "name": "fornitori.md", "text": "Il fornitore della carta è Rossi."})).unwrap();
    assert_eq!(call(&mut h, "brain_ask", json!({"project_id": A, "question": "chi è il fornitore?"})).unwrap_err().code, ErrorCode::ApprovalRequired);
    h.inner().store().conn().execute("INSERT INTO project_consent (project_id, granted_at) VALUES (?1, ?2)", [A, T]).unwrap();
    let chunk: String = h.inner().store().conn().query_row("SELECT id FROM chunk", [], |r| r.get(0)).unwrap();
    model.0.push(Ok(json!({"parts": [{"text": "È Rossi.", "citations": [chunk]}]})));
    call(&mut h, "brain_ask", json!({"project_id": A, "question": "chi è il fornitore della carta?"})).unwrap();
    assert!(h.wait(Duration::from_secs(10)));
    let j = call(&mut h, "brain_job", json!({})).unwrap();
    assert_eq!(j["result"]["answer"]["parts"][0]["supported"], true, "{j}");
    assert_eq!(call(&mut h, "brain_questions", json!({"project_id": A})).unwrap()["questions"].as_array().unwrap().len(), 1);

    // condivisione con conferma, poi ritiro
    let item: String = h.inner().store().conn().query_row("SELECT id FROM knowledge_item", [], |r| r.get(0)).unwrap();
    assert!(call(&mut h, "brain_search", json!({"project_id": B, "query": "Rossi"})).unwrap()["results"].as_array().unwrap().is_empty());
    call(&mut h, "brain_share", json!({"project_id": A, "item_id": item, "to_project_id": B, "share": true, "confirmed": true})).unwrap();
    assert_eq!(call(&mut h, "brain_search", json!({"project_id": B, "query": "Rossi"})).unwrap()["results"][0]["shared"], true);
    call(&mut h, "brain_share", json!({"project_id": A, "item_id": item, "to_project_id": B, "share": false, "confirmed": true})).unwrap();
    assert!(call(&mut h, "brain_search", json!({"project_id": B, "query": "Rossi"})).unwrap()["results"].as_array().unwrap().is_empty());
    // B non può condividere una voce di A
    assert_eq!(call(&mut h, "brain_share", json!({"project_id": B, "item_id": item, "to_project_id": A, "share": true, "confirmed": true})).unwrap_err().code, ErrorCode::NotFound);

    call(&mut h, "brain_settings_set", json!({"project_id": A, "use_in_tasks": true, "confirmed": true})).unwrap();
    let st = call(&mut h, "brain_status", json!({"project_id": A})).unwrap();
    assert_eq!((st["project"]["use_in_tasks"].clone(), st["project"]["consent"].clone(), st["semantic_active"].clone()), (json!(true), json!(true), json!(true)));
    assert_eq!(st["can_download"], false);
}
