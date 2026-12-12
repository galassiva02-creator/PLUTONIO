//! Anteprima del plugin `plutonio` 1.4 (blueprint 1.4.0 §3) con tutte le voci della base pronte, per leggerne i
//! testi senza un computer configurato. Non tocca Claude Code né i dati di Plutonio.
//! Uso: `cargo run -p plutonio-ecosystem --example bridge_preview -- <cartella di uscita>`
use plutonio_ecosystem::bridge::{self, Program};

fn main() {
    let out = std::env::args().nth(1).expect("cartella di uscita");
    let (doc, _) = plutonio_ecosystem::routing::build(plutonio_ecosystem::routing::BASE_TEXT, &|_| true, &|_| false, "2026-12-12T00:00:00Z").expect("tabella");
    let label = |id: &str| Some(format!("plugin `{}`", id.rsplit('/').next().unwrap_or(id)));
    let present: std::collections::BTreeSet<String> =
        ["mattpocock-skills:tdd", "mattpocock-skills:codebase-design", "mattpocock-skills:research", "mattpocock-skills:diagnosing-bugs", "mattpocock-skills:code-review", "frontend-design:frontend-design"]
            .iter()
            .map(|s| s.to_string())
            .collect();
    let conns: Vec<String> = ["figma", "elevenlabs", "hostinger", "plutonio-brain"].iter().map(|s| s.to_string()).collect();
    let programs = vec![Program { base_id: "openai/whisper".into(), command: "whisper".into() }];
    let r = bridge::render(&doc, &label, &present, &conns, &programs, Some("(regole di Ponytail lette dal catalogo sul computer)"), "1.4.0");
    for (rel, text) in &r.files {
        let p = std::path::Path::new(&out).join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, text).unwrap();
        println!("{:>6} caratteri  {rel}", text.chars().count());
    }
    for (a, k) in &r.missing {
        println!("manca: {a} → {k}");
    }
    println!("regola: {} caratteri", bridge::render_rule(true).chars().count());
}
