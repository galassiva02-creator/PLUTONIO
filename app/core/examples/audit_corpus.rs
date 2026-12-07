//! P3-11, P3-12, P3-13 — Verifica del corpus della Fase 0 attraverso l'app vera. Non usa la rete
//! e non esegue nulla: importa le cartelle già scaricate ai commit fissati, poi le verifica.
//! Uso: cargo run --release -p plutonio-core --example audit_corpus -- <corpus> <rapporto.json> [soglia]
use plutonio_core::ipc::App;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

const CORPUS: &[(&str, &str)] = &[
    ("anthropics/claude-plugins-official", "plugins/plugin-dev"),
    ("cloudflare/security-audit-skill", ""),
    ("obra/superpowers", ""),
    ("nextlevelbuilder/ui-ux-pro-max-skill", ""),
    ("anthropics/skills", ""),
    ("mattpocock/skills", ""),
    ("addyosmani/agent-skills", ""),
    ("DietrichGebert/ponytail", ""),
    ("pbakaus/impeccable", ""),
    ("garrytan/gstack", ""),
    ("affaan-m/ECC", ""),
    ("anthropics/claude-plugins-official", ""),
];

fn call(app: &mut App, command: &str, args: Value) -> Value {
    app.handle(&json!({"command": command, "args": args})).unwrap_or_else(|e| panic!("{command}: {e:?}"))
}

fn import(app: &mut App, path: &Path, url: &str) -> Value {
    let source = json!({"kind": "local_dir", "path": path.to_string_lossy(), "declared_url": url});
    let preview = call(app, "import_preview", json!({"source": source}));
    let job = preview["job_id"].as_str().unwrap().to_string();
    call(app, "import_start", json!({"job_id": job}));
    loop {
        let s = call(app, "import_status", json!({"job_id": job}));
        if s["status"] != "running" {
            assert_eq!(s["status"], "completed", "{s}");
            return s["result"].clone();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn verify(app: &mut App) -> (Value, f64) {
    let started = Instant::now();
    let run = call(app, "audit_start", json!({"scope": {"kind": "all"}}));
    let id = run["id"].as_str().unwrap().to_string();
    loop {
        let s = call(app, "audit_status", json!({"run_id": id}));
        if s["status"] != "running" {
            assert_eq!(s["status"], "completed", "{s}");
            return (s, started.elapsed().as_secs_f64());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn rows(app: &App, sql: &str) -> Vec<Vec<Value>> {
    let conn = app.store().conn();
    let mut s = conn.prepare(sql).unwrap();
    let n = s.column_count();
    s.query_map([], |r| {
        Ok((0..n)
            .map(|i| match r.get_ref(i).unwrap() {
                rusqlite::types::ValueRef::Null => Value::Null,
                rusqlite::types::ValueRef::Integer(x) => json!(x),
                rusqlite::types::ValueRef::Real(x) => json!((x * 1000.0).round() / 1000.0),
                rusqlite::types::ValueRef::Text(t) => json!(String::from_utf8_lossy(t)),
                rusqlite::types::ValueRef::Blob(_) => Value::Null,
            })
            .collect())
    })
    .unwrap()
    .map(|r| r.unwrap())
    .collect()
}

fn main() {
    let mut args = std::env::args().skip(1);
    let corpus = std::path::PathBuf::from(args.next().expect("cartella del corpus"));
    let out = args.next().expect("file del rapporto");
    let threshold: f64 = args.next().map(|s| s.parse().unwrap()).unwrap_or(0.6);
    let data = std::env::temp_dir().join(format!("plutonio-audit-corpus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    let mut app = App::open(&data).unwrap();
    let started = Instant::now();
    let mut plugins_anthropics_skills = Value::Null;
    for (repo, sub) in CORPUS {
        let mut dir = corpus.join(repo.replace('/', "_"));
        if !sub.is_empty() {
            dir = dir.join(sub);
        }
        let r = import(&mut app, &dir, &format!("https://github.com/{repo}"));
        if *repo == "anthropics/skills" {
            plugins_anthropics_skills = r["components"]["plugin"].clone();
        }
    }
    let import_secs = started.elapsed().as_secs_f64();
    let components = call(&mut app, "app_status", json!({}))["components"].clone();
    eprintln!("importati {components} componenti in {import_secs:.1} s");

    // Soglia bassa per la taratura: si contano poi i doppioni per fascia di somiglianza.
    app.set_similarity(threshold);
    let (run, secs) = verify(&mut app);
    eprintln!("verifica: {secs:.1} s");
    let (rerun, secs2) = verify(&mut app);
    let summary = call(&mut app, "audit_summary", json!({"scope": {"kind": "all"}}));

    let relations = rows(&app, "SELECT type, rule, count(*) FROM edge WHERE rule GLOB '[RC]-[0-9][0-9]' GROUP BY 1, 2 ORDER BY 1, 2");
    let bands = rows(
        &app,
        "SELECT CASE WHEN score >= 0.9 THEN '0.9-1.0' WHEN score >= 0.8 THEN '0.8-0.9' WHEN score >= 0.7 THEN '0.7-0.8' ELSE '0.6-0.7' END b, count(*)
         FROM edge WHERE rule = 'R-02' GROUP BY b ORDER BY b",
    );
    // Campioni per la revisione a mano: le prime coppie di ogni fascia in ordine di impronta (deterministico).
    let pair_sql = |lo: f64, hi: f64| {
        format!(
            "SELECT round(e.score, 3), cf.name, cf.component_type, sf.url, ct.name, sr.url, e.evidence_json
             FROM edge e JOIN component_version vf ON vf.id = e.from_ref JOIN component cf ON cf.id = vf.component_id
             JOIN component_version vt ON vt.id = e.to_ref JOIN component ct ON ct.id = vt.component_id
             LEFT JOIN source_repository sf ON sf.id = cf.source_repository_id LEFT JOIN source_repository sr ON sr.id = ct.source_repository_id
             WHERE e.rule = 'R-02' AND e.score >= {lo} AND e.score < {hi} ORDER BY vf.content_hash, vt.content_hash LIMIT 12"
        )
    };
    let mut pair_samples = serde_json::Map::new();
    for (name, lo, hi) in [("0.6-0.7", 0.6, 0.7), ("0.7-0.8", 0.7, 0.8), ("0.8-0.9", 0.8, 0.9), ("0.9-1.0", 0.9, 1.01)] {
        pair_samples.insert(name.into(), json!(rows(&app, &pair_sql(lo, hi))));
    }
    let conflict_samples = rows(
        &app,
        "SELECT e.rule, cf.name, cf.component_type, ct.name, e.explanation, e.evidence_json
         FROM edge e JOIN component_version vf ON vf.id = e.from_ref JOIN component cf ON cf.id = vf.component_id
         JOIN component_version vt ON vt.id = e.to_ref JOIN component ct ON ct.id = vt.component_id
         WHERE e.type = 'conflicts_with' ORDER BY e.rule, vf.content_hash, vt.content_hash LIMIT 30",
    );

    // P3-11: segnalazioni della Fase 2 e che cosa ne fa la Fase 3 (motivo con lo stesso finding_id).
    let findings = rows(
        &app,
        "WITH r AS (
           SELECT json_extract(j.value, '$.finding_id') fid, json_extract(j.value, '$.effect') effect, json_extract(j.value, '$.rule') rule
           FROM audit_result a, json_each(a.report_json, '$.reasons') j
           WHERE a.audit_run_id = (SELECT id FROM audit_run ORDER BY started_at DESC, id DESC LIMIT 1) AND json_extract(j.value, '$.finding_id') IS NOT NULL
         )
         , per AS (SELECT f.rule, coalesce((SELECT r.effect FROM r WHERE r.fid = f.id ORDER BY CASE r.effect WHEN 'block' THEN 0 WHEN 'condition' THEN 1 ELSE 2 END LIMIT 1), 'nessun motivo') effect FROM finding f)
         SELECT rule, effect, count(*) FROM per GROUP BY 1, 2 ORDER BY 1, 2",
    );
    // Campione per l'etichettatura: una segnalazione ogni N, in ordine di impronta del testo.
    let sample = rows(
        &app,
        "WITH r AS (
           SELECT json_extract(j.value, '$.finding_id') fid, json_extract(j.value, '$.effect') effect, json_extract(j.value, '$.rule') rule
           FROM audit_result a, json_each(a.report_json, '$.reasons') j
           WHERE a.audit_run_id = (SELECT id FROM audit_run ORDER BY started_at DESC, id DESC LIMIT 1) AND json_extract(j.value, '$.finding_id') IS NOT NULL
         ), f AS (
           SELECT f.id, f.rule, f.path, f.line, f.excerpt, (SELECT r.effect FROM r WHERE r.fid = f.id ORDER BY CASE r.effect WHEN 'block' THEN 0 WHEN 'condition' THEN 1 ELSE 2 END LIMIT 1) effect,
                  (SELECT r.rule FROM r WHERE r.fid = f.id) audit_rule,
                  row_number() OVER (PARTITION BY f.rule ORDER BY f.path, f.line, f.excerpt) n
           FROM finding f WHERE f.rule IN ('prompt_injection', 'data_exfiltration', 'plaintext_credential')
         )
         SELECT rule, path, line, substr(excerpt, 1, 220), effect, audit_rule FROM f WHERE n % 7 = 1 ORDER BY rule, n LIMIT 90",
    );

    // Tutti i componenti bloccati, con i soli motivi che bloccano: si rivedono a mano uno per uno.
    let blocked = rows(
        &app,
        "SELECT c.name, c.component_type, sr.url, json_extract(j.value, '$.rule'), json_extract(j.value, '$.message'),
                json_extract(j.value, '$.evidence[0].path'), substr(json_extract(j.value, '$.evidence[0].excerpt'), 1, 200)
         FROM audit_result a JOIN component_version v ON v.id = a.version_id JOIN component c ON c.id = v.component_id
         LEFT JOIN source_repository sr ON sr.id = c.source_repository_id, json_each(a.report_json, '$.reasons') j
         WHERE a.audit_run_id = (SELECT id FROM audit_run ORDER BY started_at DESC, id DESC LIMIT 1) AND a.outcome = 'blocked'
           AND json_extract(j.value, '$.effect') = 'block' ORDER BY sr.url, c.name",
    );
    let unlinked = rows(
        &app,
        "SELECT f.rule, f.version_id IS NULL, count(*) FROM finding f WHERE NOT EXISTS (
           SELECT 1 FROM audit_result a, json_each(a.report_json, '$.reasons') j
           WHERE json_extract(j.value, '$.finding_id') = f.id) GROUP BY 1, 2 ORDER BY 1, 2",
    );

    // P3-13 sul corpus: nessun esito parla di stelle.
    let star_mentions = rows(
        &app,
        "SELECT count(*) FROM audit_result WHERE lower(report_json) LIKE '%stars%' OR lower(report_json) LIKE '%stelle%' OR lower(report_json) LIKE '%stargazer%'",
    );
    let by_rule = rows(
        &app,
        "SELECT json_extract(j.value, '$.rule'), json_extract(j.value, '$.effect'), count(*)
         FROM audit_result a, json_each(a.report_json, '$.reasons') j
         WHERE a.audit_run_id = (SELECT id FROM audit_run ORDER BY started_at DESC, id DESC LIMIT 1) GROUP BY 1, 2 ORDER BY 1, 2",
    );
    let by_type = rows(
        &app,
        "SELECT c.component_type, a.outcome, count(*) FROM audit_result a JOIN component_version v ON v.id = a.version_id JOIN component c ON c.id = v.component_id
         WHERE a.audit_run_id = (SELECT id FROM audit_run ORDER BY started_at DESC, id DESC LIMIT 1) GROUP BY 1, 2 ORDER BY 1, 2",
    );
    let same_hashes = rows(
        &app,
        &format!(
            "SELECT count(*) FROM audit_result a JOIN audit_result b ON a.version_id = b.version_id AND a.audit_run_id = '{}' AND b.audit_run_id = '{}' WHERE a.report_hash = b.report_hash",
            run["id"].as_str().unwrap(),
            rerun["id"].as_str().unwrap()
        ),
    );

    let report = json!({
        "measured_at": "2026-12-07", "environment": "cloud Linux, build release", "similarity_threshold_for_run": threshold,
        "components": components, "import_seconds": (import_secs * 10.0).round() / 10.0,
        "verify_seconds": (secs * 100.0).round() / 100.0, "verify_again_seconds": (secs2 * 100.0).round() / 100.0,
        "identical_reports_between_runs": same_hashes[0][0], "summary": summary,
        "anthropics_skills_plugins": plugins_anthropics_skills,
        "relations": relations, "r02_bands": bands, "r02_samples": pair_samples, "conflict_samples": conflict_samples,
        "findings_vs_audit": findings, "finding_sample": sample, "reasons_by_rule": by_rule, "outcome_by_type": by_type,
        "reports_mentioning_stars": star_mentions[0][0], "blocked": blocked, "unlinked_findings": unlinked,
    });
    std::fs::write(&out, serde_json::to_string_pretty(&report).unwrap()).unwrap();
    let mut short = BTreeMap::new();
    for k in ["components", "verify_seconds", "verify_again_seconds", "identical_reports_between_runs", "relations", "r02_bands", "findings_vs_audit", "reports_mentioning_stars", "anthropics_skills_plugins"] {
        short.insert(k, report[k].clone());
    }
    short.insert("by_outcome", summary["by_outcome"].clone());
    println!("{}", serde_json::to_string_pretty(&short).unwrap());
    let _ = std::fs::remove_dir_all(&data);
}
