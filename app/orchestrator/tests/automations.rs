//! Tappa 8.5 del blueprint di Fase 8: automazioni ad app aperta (P8-10), compiti ricorrenti (P8-11),
//! compito ricorrente senza rete (P8-12).
mod common;
use common::task::*;
use common::*;
use plutonio_core::ErrorCode;
use plutonio_model::{ScriptedStep, ScriptedStepRunner};
use plutonio_orchestrator::automation::{self as auto, NewAutomation};
use plutonio_orchestrator::plan::Limits;
use serde_json::{json, Value};
use std::sync::Arc;

const AUTOMATION: &str = include_str!("../../../architecture/schemas/automation.schema.json");

fn check_record(v: &Value) {
    let mut r = v.clone();
    r.as_object_mut().unwrap().remove("status");
    check_against(AUTOMATION, &r);
}

fn set_next(s: &Setup, id: &str, t: &str) {
    s.e.store.conn().execute("UPDATE automation SET next_due_at = ?1 WHERE id = ?2", [t, id]).unwrap();
}

fn count(s: &Setup, sql: &str) -> i64 {
    s.e.store.conn().query_row(sql, [], |r| r.get(0)).unwrap()
}

fn outcomes(s: &Setup, id: &str) -> Vec<String> {
    let r = auto::runs(&s.e.store, id, 100).unwrap();
    let mut v: Vec<String> = r["runs"].as_array().unwrap().iter().map(|x| x["outcome"].as_str().unwrap().to_string()).collect();
    v.reverse();
    v
}

/// P8-10 — controlli ricorrenti con un orologio finto: orari, esecuzioni saltate mostrate e non recuperate,
/// nessuna esecuzione doppia, pausa, nessun cambiamento ai dati.
#[test]
fn p8_10_checks_only_while_open() {
    let s = setup();
    let st = &s.e.store;
    let mk = |kind: &str, every: i64| NewAutomation { kind: kind.into(), label: "Aggiornamenti delle sorgenti".into(), every_minutes: every, ..Default::default() };
    assert_eq!(auto::create(st, &mk("source_updates", 30), false).unwrap_err().code, ErrorCode::ValidationFailed, "meno di un'ora");
    assert_eq!(auto::create(st, &mk("backup_remoto", 60), false).unwrap_err().code, ErrorCode::ValidationFailed);
    let a = auto::create(st, &mk("source_updates", 60), false).unwrap();
    check_record(&a);
    let id = a["id"].as_str().unwrap().to_string();
    let before = (count(&s, "SELECT count(*) FROM approval"), count(&s, "SELECT count(*) FROM component_version WHERE state = 'approved'"), count(&s, "SELECT count(*) FROM task_run"));

    set_next(&s, &id, "2026-12-08T10:00:00.000Z");
    assert!(auto::tick(st, "2026-12-08T09:59:00.000Z").unwrap().is_empty());
    let due = auto::tick(st, "2026-12-08T10:03:00.000Z").unwrap();
    assert_eq!((due.len(), due[0].kind.as_str(), due[0].due_at.as_str()), (1, "source_updates", "2026-12-08T10:00:00.000Z"));
    assert!(auto::tick(st, "2026-12-08T10:04:00.000Z").unwrap().is_empty(), "una volta sola");
    auto::finish_check(st, &due[0].automation_run_id, true, &json!({"updates": 0})).unwrap();
    assert_eq!(auto::get(st, &id).unwrap()["next_due_at"], "2026-12-08T11:00:00.000Z");

    // Plutonio chiuso dalle 10:30 alle 15:30: cinque orari saltati, registrati e non recuperati.
    assert!(auto::tick(st, "2026-12-08T15:30:00.000Z").unwrap().is_empty());
    assert_eq!(outcomes(&s, &id), ["ok", "skipped_missed", "skipped_missed", "skipped_missed", "skipped_missed", "skipped_missed"]);
    let g = auto::get(st, &id).unwrap();
    assert_eq!((g["next_due_at"].as_str(), g["status"]["missed_last_30_days"].as_i64()), (Some("2026-12-08T16:00:00.000Z"), Some(5)));
    assert_eq!(g["status"]["last"]["outcome"], "ok");

    // Un'esecuzione ancora in corso: l'orario dopo non ne apre un'altra.
    let due = auto::tick(st, "2026-12-08T16:05:00.000Z").unwrap();
    assert_eq!(due.len(), 1);
    assert!(auto::tick(st, "2026-12-08T17:02:00.000Z").unwrap().is_empty());
    let r = auto::runs(st, &id, 1).unwrap();
    assert_eq!(r["runs"][0]["summary"]["reason"], "in corso l'esecuzione precedente");
    auto::finish_check(st, &due[0].automation_run_id, false, &json!({"error": "GitHub non risponde"})).unwrap();
    assert_eq!(auto::get(st, &id).unwrap()["status"]["last"]["outcome"], "failed");

    // Pausa: niente esecuzioni; ripresa: si riparte dal prossimo orario, senza recuperi.
    auto::update(st, &id, &json!({"state": "paused"}), false).unwrap();
    assert!(auto::tick(st, "2026-12-09T09:00:00.000Z").unwrap().is_empty());
    let n = outcomes(&s, &id).len();
    auto::update(st, &id, &json!({"state": "active"}), false).unwrap();
    assert_eq!(outcomes(&s, &id).len(), n);

    // Un mese chiuso: righe limitate, conteggio completo.
    let b = auto::create(st, &NewAutomation { kind: "reaudit".into(), label: "Nuova verifica".into(), every_minutes: 60, ..Default::default() }, false).unwrap();
    let bid = b["id"].as_str().unwrap();
    set_next(&s, bid, "2026-11-01T00:00:00.000Z");
    auto::tick(st, "2026-12-01T00:30:00.000Z").unwrap();
    let rows = auto::runs(st, bid, 1000).unwrap()["runs"].as_array().unwrap().len();
    assert_eq!(rows, auto::MAX_MISSED_ROWS);
    assert_eq!(auto::get(st, bid).unwrap()["status"]["missed_last_30_days"].as_i64(), Some(721));

    // Nessun cambiamento ai dati: approvazioni, componenti e compiti come prima.
    let after = (count(&s, "SELECT count(*) FROM approval"), count(&s, "SELECT count(*) FROM component_version WHERE state = 'approved'"), count(&s, "SELECT count(*) FROM task_run"));
    assert_eq!(before, after);
    assert!(auto::tick(st, "domani").is_err());
    check_record(&auto::list(st).unwrap()["automations"][0]);
}

fn result_line(cost: f64, subtype: &str) -> String {
    result(cost, subtype)
}

/// P8-11 e P8-12 — compito ricorrente: parte solo da un compito approvato e riuscito, con conferma e tetti;
/// ogni esecuzione rifà lo stesso piano; si ferma se il piano cambia, se il tetto del mese sarebbe superato,
/// se manca la rete; le modifiche restano nella copia di lavoro.
#[test]
fn p8_11_recurring_task() {
    let s = setup();
    let st = &s.e.store;
    let (template, plan) = approved(&s, vec![step("s1", "read", &[], &[], &[])], Limits::default());
    let new = |run: &str, r: f64, m: f64| NewAutomation {
        kind: "recurring_task".into(), label: "Controllo settimanale".into(), every_minutes: 10080,
        template_run_id: Some(run.into()), max_usd_per_run: Some(r), max_usd_per_month: Some(m),
    };
    // Il modello deve essere un compito riuscito.
    assert_eq!(auto::create(st, &new(&template, 0.5, 1.0), true).unwrap_err().code, ErrorCode::DecisionBlocked);
    let out = exec(&s, &ScriptedStepRunner::new([read_ok()]), &OkIfText, Arc::default()).run(&template).unwrap();
    assert_eq!(out.state, "succeeded");
    // Tetti obbligatori e sensati; conferma sempre richiesta.
    for (r, m) in [(0.0, 1.0), (6.0, 10.0), (2.0, 1.0)] {
        assert_eq!(auto::create(st, &new(&template, r, m), true).unwrap_err().code, ErrorCode::ValidationFailed, "{r} {m}");
    }
    let e = auto::create(st, &new(&template, 0.5, 1.0), false).unwrap_err();
    assert_eq!(e.code, ErrorCode::ApprovalRequired);
    assert_eq!(e.details["preview"]["max_usd_per_run"], 0.5);
    assert_eq!(count(&s, "SELECT count(*) FROM automation"), 0);
    let a = auto::create(st, &new(&template, 0.5, 1.0), true).unwrap();
    check_record(&a);
    assert_eq!((a["state"].as_str(), a["approved_by"].as_str()), (Some("active"), Some("user")));
    assert_ne!(a["plan_hash"], plan["plan_hash"], "il piano approvato ha i limiti ridotti al tetto");
    let id = a["id"].as_str().unwrap().to_string();

    let run_once = |at: &str, step: ScriptedStep| -> (Option<String>, Value) {
        set_next(&s, &id, at);
        let due = auto::tick(st, at).unwrap();
        assert_eq!(due.len(), 1);
        let task = auto::prepare_task(st, &due[0].automation_run_id).unwrap();
        let Some(task) = task else { return (None, auto::runs(st, &id, 1).unwrap()["runs"][0].clone()) };
        let runner = ScriptedStepRunner::new([step]);
        exec(&s, &runner, &OkIfText, Arc::default()).run(&task).unwrap();
        assert!(runner.specs().iter().all(|sp| sp.max_budget_usd <= 0.5), "tetto per esecuzione applicato");
        (Some(task), auto::finish_task(st, &due[0].automation_run_id).unwrap())
    };
    // 1ª esecuzione: stesso piano (stessa impronta approvata), riuscita.
    let (task, r) = run_once("2026-12-08T10:00:00.000Z", read_ok());
    let task = task.unwrap();
    assert_eq!((r["outcome"].as_str(), r["cost_usd"].as_f64()), (Some("ok"), Some(0.02)));
    let (h, cond): (String, String) = st.conn().query_row(
        "SELECT p.plan_hash, a.conditions FROM task_run r JOIN task_plan p ON p.id = r.plan_id JOIN approval a ON a.id = r.approval_id WHERE r.id = ?1", [&task], |x| Ok((x.get(0)?, x.get(1)?))).unwrap();
    assert_eq!(Some(h.as_str()), a["plan_hash"].as_str());
    assert!(cond.starts_with(&format!("automation:{id}:")));
    // 2ª: il passo spende oltre il tetto → fermato per spesa.
    let costly = ScriptedStep { lines: vec![init(&["Read", "Grep", "Glob"], &[], &[], &[]), result_line(0.6, "success")], ..Default::default() };
    let (_, r) = run_once("2026-12-15T10:00:00.000Z", costly);
    assert_eq!(r["outcome"], "stopped_budget");
    // 3ª: spesi 0,62 $ su 1 $: un'altra esecuzione potrebbe superare il tetto del mese → non parte.
    let tasks = count(&s, "SELECT count(*) FROM task_run");
    let (t, r) = run_once("2026-12-22T10:00:00.000Z", read_ok());
    assert!(t.is_none());
    assert_eq!(r["outcome"], "stopped_budget");
    assert_eq!(count(&s, "SELECT count(*) FROM task_run"), tasks, "nessun compito creato");
    assert_eq!(auto::get(st, &id).unwrap()["state"], "active", "il mese dopo si riparte");

    // Mese nuovo, niente rete: si ferma subito con il motivo giusto.
    let retry = json!({"type": "system", "subtype": "api_retry", "attempt": 1, "max_retries": 10, "retry_delay_ms": 500, "error_status": null, "error": "unknown"}).to_string();
    let offline = ScriptedStep { lines: vec![init(&["Read", "Grep", "Glob"], &[], &[], &[]), retry.clone(), retry], ..Default::default() };
    let (_, r) = run_once("2027-01-05T10:00:00.000Z", offline);
    assert_eq!(r["outcome"], "stopped_offline", "{r}");

    // Piano cambiato (impronta diversa da quella approvata): si ferma e aspetta Valerio.
    st.conn().execute("UPDATE automation SET plan_hash = ?1 WHERE id = ?2", [format!("sha256:{}", "0".repeat(64)), id.clone()]).unwrap();
    let (t, r) = run_once("2027-01-12T10:00:00.000Z", read_ok());
    assert!(t.is_none());
    assert_eq!(r["outcome"], "stopped_plan_changed");
    assert_eq!(auto::get(st, &id).unwrap()["state"], "needs_approval");
    assert!(auto::tick(st, "2027-01-30T10:00:00.000Z").unwrap().is_empty(), "in attesa: niente esecuzioni");
    // Ripresa: solo con conferma, con una nuova approvazione.
    assert_eq!(auto::update(st, &id, &json!({"state": "active"}), false).unwrap_err().code, ErrorCode::ApprovalRequired);
    let g = auto::update(st, &id, &json!({"state": "active"}), true).unwrap();
    assert_eq!((g["state"].as_str(), g["plan_hash"].as_str()), (Some("active"), a["plan_hash"].as_str()));
    // Cambiare il tetto chiede conferma.
    assert_eq!(auto::update(st, &id, &json!({"max_usd_per_run": 0.3}), false).unwrap_err().code, ErrorCode::ApprovalRequired);

    // Consenso ritirato: il piano non si può più ripetere.
    st.conn().execute("UPDATE project_consent SET revoked_at = '2027-01-31T00:00:00.000Z'", []).unwrap();
    let (t, r) = run_once("2027-02-01T10:00:00.000Z", read_ok());
    assert!(t.is_none());
    assert_eq!(r["outcome"], "stopped_plan_changed");
    assert!(r["summary"]["reason"].as_str().unwrap().contains("consenso"));
    // Nessuna modifica applicata da sola al progetto vero.
    assert_eq!(count(&s, "SELECT count(*) FROM task_run WHERE changes_state = 'applied'"), 0);
}
