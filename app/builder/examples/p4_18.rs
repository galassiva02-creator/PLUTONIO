//! P4-18 — prova vera del Builder (Fase 4, tappa 4.6) con Claude Code e l'abbonamento di Valerio.
//! Usa solo i comandi `builder_*` dell'interfaccia, su una cartella di dati di prova (mai i dati veri).
//! Uso: cargo run --release -p plutonio-builder --example p4_18 -- <claude.exe> <cartella dati di prova> <rapporto.json> [modello]
//! Per ogni richiesta: domande poste, tempo, esito della verifica, costo stimato, chiamate al modello.
//! Il pacchetto viene esportato in `<cartella dati>/../packages` per poterlo leggere; nulla viene installato nel profilo vero.
use plutonio_builder::host::{Engine, Host};
use plutonio_core::ipc::App;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Richieste scritte come le scriverebbe Valerio: brevi, senza termini tecnici.
const REQUESTS: [&str; 5] = [
    "voglio qualcosa che dopo una riunione mi faccia il riassunto e la lista delle cose da fare",
    "mi serve un aiuto per scrivere le email ai clienti in modo più professionale ma non freddo",
    "quando scrivo codice voglio che qualcuno lo controlli e mi dica se ci sono problemi di sicurezza",
    "vorrei un comando che dalle ricette della settimana mi prepari la lista della spesa",
    "ho un progetto con tante cartelle e non mi ricordo cosa c'è dentro, voglio che me lo spieghi",
];

fn call(h: &mut Host, command: &str, args: Value) -> Result<Value, String> {
    h.handle(&json!({"command": command, "args": args}))
        .map_err(|e| format!("{command}: {} ({:?}) {}", e.message, e.code, e.details))
}

fn wait(h: &mut Host, limit: Duration) -> Value {
    let start = Instant::now();
    loop {
        let j =
            call(h, "builder_job", json!({})).unwrap_or_else(|e| json!({"error": {"message": e}}));
        if j["running"] != true {
            return j;
        }
        if start.elapsed() > limit {
            let _ = call(h, "builder_cancel", json!({}));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn run_one(h: &mut Host, request: &str, export_dir: &std::path::Path) -> Value {
    let started = Instant::now();
    let limit = Duration::from_secs(900);
    let mut out = json!({"request": request});
    let mut answers = vec![];
    let fail = |mut out: Value, stage: &str, j: &Value, started: Instant| {
        out["stage_failed"] = json!(stage);
        out["error"] = j["error"].clone();
        out["seconds"] = json!(started.elapsed().as_secs_f64().round());
        out
    };
    if let Err(e) = call(h, "builder_start", json!({"request": request})) {
        return fail(out, "start", &json!({"error": {"message": e}}), started);
    }
    let mut j = wait(h, limit);
    let mut sid = String::new();
    // Domande: alla prima si sceglie la prima opzione proposta (come farebbe una persona),
    // alle altre «scegli tu» (l'opzione per chi non sa decidere).
    loop {
        if j["result"].is_null() {
            return fail(out, "conversation", &j, started);
        }
        sid = j["result"]["session_id"]
            .as_str()
            .unwrap_or(&sid)
            .to_string();
        if j["result"]["kind"] != "question" {
            break;
        }
        let q = &j["result"]["question"];
        let arg = if answers.is_empty() {
            let label = q["options"][0]["label"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            answers.push(json!({"question": q["text"], "answer": label, "by": "first_option"}));
            json!({"session_id": sid, "text": label})
        } else {
            answers.push(json!({"question": q["text"], "answer": q["default_if_unsure"], "by": "choose_for_me"}));
            json!({"session_id": sid, "choose_for_me": true})
        };
        if let Err(e) = call(h, "builder_answer", arg) {
            return fail(out, "answer", &json!({"error": {"message": e}}), started);
        }
        j = wait(h, limit);
    }
    out["session_id"] = json!(sid);
    out["answers"] = json!(answers);
    out["spec"] = j["result"]["spec"].clone();
    let t_spec = started.elapsed().as_secs_f64();
    let _ = call(h, "builder_plan", json!({"session_id": sid}));
    let j = wait(h, limit);
    if j["result"]["kind"] != "plan_ready" {
        return fail(out, "plan", &j, started);
    }
    let plan_id = j["result"]["plan_id"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    out["plan"] = j["result"]["plan"].clone();
    let _ = call(
        h,
        "builder_confirm",
        json!({"session_id": sid, "plan_id": plan_id}),
    );
    let _ = call(
        h,
        "builder_generate",
        json!({"session_id": sid, "plan_id": plan_id}),
    );
    let j = wait(h, limit);
    if j["result"].is_null() {
        let s = call(h, "builder_session_get", json!({"session_id": sid})).unwrap_or_default();
        out["session"] = s;
        return fail(out, "generate", &j, started);
    }
    let pkg = j["result"].clone();
    out["verify_status"] = pkg["verify_status"].clone();
    out["package"] = pkg.clone();
    let s = call(h, "builder_session_get", json!({"session_id": sid})).unwrap_or_default();
    out["questions_asked"] = s["session"]["questions_asked"].clone();
    out["model_calls"] = s["model_calls"].clone();
    out["cost_usd_estimate"] = s["cost_usd_estimate"].clone();
    out["seconds_to_spec"] = json!(t_spec.round());
    out["seconds"] = json!(started.elapsed().as_secs_f64().round());
    if let Some(id) = pkg["package_id"].as_str() {
        out["export"] = call(
            h,
            "builder_package_export",
            json!({"package_id": id, "parent_dir": export_dir.to_string_lossy()}),
        )
        .unwrap_or_else(|e| json!({"error": e}));
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("uso: p4_18 <claude> <cartella dati di prova> <rapporto.json> [modello]");
        std::process::exit(2);
    }
    let (exe, data, report) = (
        PathBuf::from(&args[1]),
        PathBuf::from(&args[2]),
        PathBuf::from(&args[3]),
    );
    let model = args.get(4).cloned().unwrap_or_else(|| "sonnet".into());
    let export_dir = data.parent().unwrap_or(&data).join("packages");
    std::fs::create_dir_all(&export_dir).expect("cartella dei pacchetti");
    let app = App::open(&data).expect("dati di prova");
    let mut h = Host::new(app, Some(Engine::claude(exe, &data)));
    let rt = call(&mut h, "builder_runtime", json!({})).unwrap_or_default();
    println!("Claude Code: {rt}");
    let mut result = json!({"runtime": rt, "model": model, "runs": []});
    if rt["ready"] == true {
        call(
            &mut h,
            "builder_settings_set",
            json!({"consent": true, "model": model}),
        )
        .expect("impostazioni");
        for (i, r) in REQUESTS.iter().enumerate() {
            println!("\n[{}/5] {r}", i + 1);
            let run = run_one(&mut h, r, &export_dir);
            println!(
                "  domande {} · chiamate {} · {} s · verifica {} · costo stimato {} $",
                run["questions_asked"],
                run["model_calls"],
                run["seconds"],
                run["verify_status"],
                run["cost_usd_estimate"]
            );
            if !run["stage_failed"].is_null() {
                println!("  FERMATA a {}: {}", run["stage_failed"], run["error"]);
            }
            result["runs"].as_array_mut().unwrap().push(run);
        }
    }
    let runs = result["runs"].as_array().unwrap();
    let done = runs.iter().filter(|r| r["stage_failed"].is_null()).count();
    let cost: f64 = runs
        .iter()
        .filter_map(|r| r["cost_usd_estimate"].as_f64())
        .sum();
    result["summary"] = json!({"completed": done, "total": REQUESTS.len(), "cost_usd_estimate": cost,
        "verify": runs.iter().map(|r| r["verify_status"].clone()).collect::<Vec<_>>()});
    std::fs::write(&report, serde_json::to_string_pretty(&result).unwrap()).expect("rapporto");
    println!(
        "\nCompletate {done}/5, costo stimato totale {cost:.3} $. Rapporto: {}",
        report.display()
    );
    std::process::exit(if rt["ready"] == true && done == REQUESTS.len() {
        0
    } else {
        1
    });
}
