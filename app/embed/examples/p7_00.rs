//! P7-00 — prova del modello locale (tappa 7.0, `specs/phase-7-blueprint.md` §11, §13).
//!
//! Uso: `cargo run --release -p plutonio-embed --example p7_00 -- <cartella_modello> <libreria_onnxruntime> <rapporto.json> [revisione]`
//!
//! Non usa la rete. Controlla le impronte dei file, carica ONNX Runtime dal percorso dato,
//! calcola i vettori di 16 brevi testi italiani e di 16 domande scritte con parole diverse, e
//! confronta la ricerca per significato con una ricerca per parole in comune. Scrive il rapporto.
use plutonio_embed::*;
use serde_json::json;
use std::path::Path;
use std::time::Instant;

/// (testo del documento, domanda scritta con altre parole che dovrebbe trovarlo)
const CASES: &[(&str, &str)] = &[
    ("Per togliere un plugin installato si usa Rimuovi: Plutonio fa prima una copia di sicurezza delle impostazioni e poi chiede a Claude Code di disinstallarlo.", "come si annulla un'installazione"),
    ("Il guardiano ferma un passo che usa uno strumento non previsto dal piano e lo scrive nel registro.", "cosa succede se un agente fa qualcosa di non permesso"),
    ("Le chiavi e le password trovate in un file vengono nascoste con asterischi prima di essere salvate o mostrate.", "mascheramento dei segreti"),
    ("Il consumo stimato dell'abbonamento viene mostrato prima di avviare un compito; oltre il limite serve una conferma.", "quanto costa far partire un lavoro"),
    ("Ogni progetto vede soltanto i propri documenti: una ricerca fatta da un progetto non restituisce mai testi di un altro.", "isolamento fra progetti diversi"),
    ("Una lezione nasce da un errore ripetuto, viene rivista e diventa regola solo dopo l'approvazione di Valerio.", "come impara il sistema dagli sbagli"),
    ("Il backup automatico del database viene creato prima di ogni aggiornamento dello schema.", "salvataggio dei dati prima di aggiornare"),
    ("Per importare un repository da GitHub Plutonio scarica l'archivio zip del commit, senza usare git e senza credenziali.", "prendere componenti da internet"),
    ("Le skill con codice eseguibile non vengono installate finché non esiste una sandbox su Windows.", "perché alcuni componenti sono bloccati"),
    ("Il controllore indipendente confronta il risultato del passo con il criterio di completamento e dice verificato o non verificato.", "chi controlla che il lavoro sia fatto bene"),
    ("Le modifiche ai file avvengono su una copia del progetto; il progetto vero cambia solo con Applica e conferma.", "posso vedere i cambiamenti prima che tocchino i miei file"),
    ("Il profilo Autonomo controllato lascia procedere da solo Plutonio entro i limiti, ma le azioni sensibili restano con approvazione.", "livello di autonomia predefinito"),
    ("I documenti originali sono conservati in un archivio indicizzato per impronta SHA-256 e non vengono mai modificati.", "dove finiscono i file che carico"),
    ("Il modello di Claude usato dal Builder è quello dell'abbonamento già attivo sul computer, senza chiavi API.", "si paga a parte per l'intelligenza artificiale"),
    ("Quando un compito fallisce viene registrato un incidente con la causa probabile e i passi fatti.", "dove trovo gli errori passati"),
    ("La ricerca per significato funziona anche senza internet, perché il modello gira sul computer.", "funziona offline"),
];

fn words(s: &str) -> std::collections::HashSet<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 3)
        .map(|w| w.to_string())
        .collect()
}

fn rank_of(scores: &[f32], target: usize) -> usize {
    let t = scores[target];
    scores.iter().filter(|&&s| s > t).count() + 1
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 4 {
        eprintln!("uso: p7_00 <cartella_modello> <libreria_onnxruntime> <rapporto.json> [revisione]");
        std::process::exit(2);
    }
    let (dir, lib, out) = (Path::new(&a[1]), Path::new(&a[2]), Path::new(&a[3]));
    let revision = a.get(4).cloned().unwrap_or_else(|| "unknown".into());
    let mut checks: Vec<serde_json::Value> = Vec::new();
    let mut ok_all = true;
    let mut check = |name: &str, ok: bool, detail: serde_json::Value| {
        println!("[{}] {name} {detail}", if ok { "PASS" } else { "FAIL" });
        ok_all &= ok;
        checks.push(json!({"check": name, "ok": ok, "detail": detail}));
    };

    // 1. File del modello: dimensioni e impronte.
    let mut files = Vec::new();
    for f in E5_SMALL.files {
        let p = dir.join(f.path);
        let size = std::fs::metadata(&p).map(|m| m.len()).ok();
        let sha = sha256_file(&p).ok();
        let matches = match (f.sha256, &sha) {
            (Some(w), Some(g)) => Some(w == g),
            _ => None,
        };
        files.push(json!({"path": f.path, "bytes": size, "sha256": sha, "expected_sha256": f.sha256, "matches": matches}));
    }
    let present = files.iter().all(|f| !f["bytes"].is_null());
    let hashes_ok = files.iter().all(|f| f["matches"] != json!(false));
    check("file del modello presenti", present, json!(files));
    check("impronte attese rispettate", hashes_ok, json!(null));

    // 2. ONNX Runtime.
    let t = Instant::now();
    let rt = init_runtime(lib);
    check("ONNX Runtime caricato dal percorso dato", rt.is_ok(), json!({"lib": lib.display().to_string(), "error": rt.as_ref().err().map(|e| e.to_string()), "ms": t.elapsed().as_millis()}));

    let mut result = json!(null);
    if rt.is_ok() && present && hashes_ok {
        let t = Instant::now();
        match OnnxE5::load(dir, E5_SMALL, &revision) {
            Err(e) => check("modello caricato", false, json!(e.to_string())),
            Ok(mut m) => {
                check("modello caricato", true, json!({"ms": t.elapsed().as_millis(), "info": m.info()}));
                let docs: Vec<&str> = CASES.iter().map(|c| c.0).collect();
                let t = Instant::now();
                let dv = m.embed_passages(&docs);
                let passages_ms = t.elapsed().as_millis();
                match dv {
                    Err(e) => check("vettori dei documenti", false, json!(e.to_string())),
                    Ok(dv) => {
                        check("vettori dei documenti", dv.iter().all(|v| v.len() == E5_SMALL.dim), json!({"n": dv.len(), "ms": passages_ms, "dim": dv.first().map(|v| v.len())}));
                        let (mut sem1, mut sem3, mut lex1, mut lex3) = (0, 0, 0, 0);
                        let mut rows = Vec::new();
                        let t = Instant::now();
                        for (i, (_, q)) in CASES.iter().enumerate() {
                            let qv = m.embed_query(q).expect("vettore della domanda");
                            let sem: Vec<f32> = dv.iter().map(|d| similarity(&qv, d)).collect();
                            let qw = words(q);
                            let lex: Vec<f32> = docs.iter().map(|d| words(d).intersection(&qw).count() as f32).collect();
                            let (rs, rl) = (rank_of(&sem, i), if lex[i] == 0.0 { docs.len() } else { rank_of(&lex, i) });
                            sem1 += (rs == 1) as u32;
                            sem3 += (rs <= 3) as u32;
                            lex1 += (rl == 1) as u32;
                            lex3 += (rl <= 3) as u32;
                            rows.push(json!({"query": q, "semantic_rank": rs, "word_rank": rl}));
                        }
                        let queries_ms = t.elapsed().as_millis();
                        let n = CASES.len() as u32;
                        result = json!({"cases": n, "semantic_top1": sem1, "semantic_top3": sem3, "words_top1": lex1, "words_top3": lex3, "queries_ms": queries_ms, "passages_ms": passages_ms, "rows": rows});
                        check("ricerca per significato migliore della ricerca per parole", sem3 > lex3, json!({"semantic_top3": sem3, "words_top3": lex3, "of": n}));
                        check("almeno 12 domande su 16 trovano il documento fra i primi 3", sem3 >= 12, json!(sem3));
                    }
                }
            }
        }
    }

    let report = json!({
        "test": "P7-00",
        "at_utc": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
        "model": E5_SMALL.repo, "revision": revision, "license": E5_SMALL.license,
        "os": std::env::consts::OS, "ok": ok_all, "checks": checks, "result": result,
    });
    std::fs::write(out, serde_json::to_string_pretty(&report).unwrap()).expect("scrittura del rapporto");
    println!("P7-00: {}", if ok_all { "PASS" } else { "FAIL" });
    std::process::exit(if ok_all { 0 } else { 1 });
}
