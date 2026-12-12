//! 1.3.2 (blueprint 1.3.0 §3, FR-048): T-69 (SK-01, contatore uguale al conteggio a mano) e T-70 (soglie).
use plutonio_ecosystem::space::{always_loaded, color, count, sources, DESC_CAP};
use serde_json::json;
use std::path::Path;

fn write(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn skill(dir: &Path, name: &str, desc: &str, extra: &str) {
    write(&dir.join(name).join("SKILL.md"), &format!("---\nname: {name}\ndescription: {desc}\n{extra}---\ncorpo\n"));
}

#[test]
fn t69_counter_matches_manual_count() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    // Plugin A (Plutonio, acceso): 2 skill, una solo a comando, una con descrizione oltre il taglio; 1 agente, 1 comando, 2 hook all'avvio.
    let a = root.join("a");
    skill(&a.join("skills"), "uno", "abcde", "when_to_use: xyz\n");
    skill(&a.join("skills"), "manuale", "non contata", "disable-model-invocation: true\n");
    skill(&a.join("skills"), "lunga", &"L".repeat(2000), "");
    write(&a.join("agents/rev.md"), "---\nname: rev\ndescription: revisore\n---\n");
    write(&a.join("commands/go.md"), "---\ndescription: vai\n---\n");
    write(&a.join("hooks/hooks.json"), r#"{"hooks":{"SessionStart":[{"hooks":[{"type":"command","command":"x"},{"type":"command","command":"y"}]}]}}"#);
    // Plugin B (claude.ai, acceso): skill dichiarate nel plugin.json fuori da skills/; doppione «uno».
    let b = root.join("b");
    write(&b.join(".claude-plugin/plugin.json"), r#"{"name":"b","skills":["./extra"]}"#);
    skill(&b.join("extra"), "uno", "1234", "");
    skill(&b.join("skills"), "ignorata", "non dichiarata", "");
    // Plugin C (spento): non conta nei totali.
    let c = root.join("c");
    skill(&c.join("skills"), "spenta", "zzzzzzzzzz", "");
    // Profilo: una skill personale, un hook UserPromptSubmit, CLAUDE.md e due regole (una con paths:).
    let cfg = root.join("cfg");
    skill(&cfg.join("skills"), "mia", "ab", "");
    write(&cfg.join("settings.json"), r#"{"hooks":{"UserPromptSubmit":[{"hooks":[{"type":"command","command":"z"}]}]}}"#);
    write(&cfg.join("CLAUDE.md"), "1234567890");
    write(&cfg.join("rules/sempre.md"), "abcde");
    write(&cfg.join("rules/solo-ts.md"), "---\npaths: [\"*.ts\"]\n---\nmai contata\n");

    let plugins = vec![
        json!({"id": "a@plutonio-local", "scope": "user", "enabled": true, "install_path": a}),
        json!({"id": "b@synced", "scope": "synced", "enabled": true, "install_path": b}),
        json!({"id": "c@altro", "scope": "user", "enabled": false, "install_path": c}),
        json!({"id": "cc-plugin-privacy@builtin", "scope": "builtin", "enabled": true}),
    ];
    let src = sources(&plugins, Some(&cfg));
    let always = always_loaded(Some(&cfg));
    assert_eq!(always, 10 + 5);
    let r = count(&src, always, 200_000);
    let rows = &r["rows"];
    // Skill elencate accese: uno(A), lunga(A), uno(B), mia = 4; caratteri grezzi 8 + 2000 + 4 + 2; tagliati 8 + 1536 + 4 + 2.
    assert_eq!(rows["skills"]["value"], 4, "{r}");
    assert_eq!(rows["descriptions"]["raw"], 8 + 2000 + 4 + 2);
    assert_eq!(rows["descriptions"]["value"], 8 + DESC_CAP + 4 + 2);
    assert_eq!(rows["agents"]["count"], 1);
    assert_eq!(rows["agents"]["value"], "revisore".len());
    assert_eq!(rows["commands"]["value"], 1);
    assert_eq!(rows["session_start"]["value"], 2);
    assert_eq!(rows["user_prompt"]["value"], 1);
    assert_eq!(rows["user_prompt"]["color"], "yellow");
    assert_eq!(rows["session_start"]["color"], "green");
    assert_eq!(r["status"], "yellow");
    // Provenienza e ripartizione: il plugin spento resta nell'elenco, con 0% di quota.
    let by = |id: &str| r["breakdown"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap().clone();
    assert_eq!(by("a@plutonio-local")["origin"], "plutonio");
    assert_eq!(by("b@synced")["origin"], "claude_ai");
    assert_eq!(by("cc-plugin-privacy@builtin")["origin"], "builtin");
    assert_eq!(by("personali")["origin"], "personal");
    assert_eq!(by("c@altro")["enabled"], false);
    assert_eq!(by("c@altro")["share"], 0.0);
    assert_eq!(by("b@synced")["skill_names"], json!(["uno"]));
    // Doppione «uno» fra A e B.
    assert_eq!(r["duplicates"], json!([{"skill": "uno", "sources": ["a@plutonio-local", "b@synced"]}]));
}

#[test]
fn t70_thresholds_and_reference() {
    assert_eq!(color(6_400, 6_400, 8_000), "green");
    assert_eq!(color(6_401, 6_400, 8_000), "yellow");
    assert_eq!(color(8_000, 6_400, 8_000), "yellow");
    assert_eq!(color(8_001, 6_400, 8_000), "red");
    // Con il riferimento da 1 milione le soglie delle descrizioni sono ×5.
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("p");
    for i in 0..6 {
        skill(&p.join("skills"), &format!("s{i}"), &"d".repeat(1500), "");
    }
    let src = sources(&[json!({"id": "p@x", "scope": "user", "enabled": true, "install_path": p})], None);
    let r200 = count(&src, 0, 200_000);
    assert_eq!(r200["rows"]["descriptions"]["value"], 9_000);
    assert_eq!(r200["rows"]["descriptions"]["color"], "red");
    assert_eq!(r200["status"], "red");
    let r1m = count(&src, 0, 1_000_000);
    assert_eq!(r1m["rows"]["descriptions"]["color"], "green");
    assert_eq!(r1m["rows"]["descriptions"]["green"], 32_000);
}

/// T-71 (blueprint 1.3.0 §4): ordine fisso; mai Standard, `plutonio`, integrati o personali; claude.ai «da spegnere tu».
#[test]
fn t71_proposals_order_and_limits() {
    use plutonio_ecosystem::space::{base_levels, proposals};
    use std::collections::BTreeMap;
    let t = tempfile::tempdir().unwrap();
    let r = t.path();
    let mk = |dir: &str, names: &[&str], len: usize| {
        for n in names {
            skill(&r.join(dir).join("skills"), n, &"d".repeat(len), "");
        }
        r.join(dir)
    };
    // ecc (ESCLUSO nella base, pesante); emil (AVANZATO, in base) con 3 skill uguali a skills-main (claude.ai, fuori base);
    // mattpocock-skills (STANDARD); plutonio; superpowers (AVANZATO, leggero e usato).
    let ecc = mk("ecc", &["e1", "e2", "e3", "e4"], 1000);
    let emil = mk("emil", &["animate", "gestures", "apple-design"], 50);
    let sm = mk("sm", &["animate", "gestures", "apple-design"], 50);
    let mp = mk("mp", &["tdd", "grilling"], 3000);
    let pl = mk("pl", &["orchestratore"], 3000);
    let sp = mk("sp", &["brainstorming"], 40);
    let plugins = vec![
        json!({"id": "ecc@ecc", "scope": "user", "enabled": true, "install_path": ecc}),
        json!({"id": "emil@plutonio-local", "scope": "user", "enabled": true, "install_path": emil}),
        json!({"id": "skills-main@synced", "scope": "synced", "enabled": true, "install_path": sm}),
        json!({"id": "mattpocock-skills@synced", "scope": "synced", "enabled": true, "install_path": mp}),
        json!({"id": "plutonio@plutonio-local", "scope": "user", "enabled": true, "install_path": pl}),
        json!({"id": "superpowers@plutonio-local", "scope": "user", "enabled": true, "install_path": sp}),
    ];
    let s = count(&sources(&plugins, None), 0, 200_000);
    let levels = base_levels();
    assert_eq!(levels.get("ecc").map(String::as_str), Some("ESCLUSO"));
    assert_eq!(levels.get("superpowers").map(String::as_str), Some("AVANZATO"));
    let mut used = BTreeMap::new();
    used.insert("superpowers:brainstorming".to_string(), 3usize);
    let p = proposals(&s, &levels, Some(&used));
    let ids: Vec<&str> = p.as_array().unwrap().iter().map(|x| x["plugin"].as_str().unwrap()).collect();
    assert_eq!(ids, ["ecc@ecc", "skills-main@synced"], "{p:#}");
    assert_eq!(p[0]["category"], "heavy");
    assert_eq!(p[0]["who"], "plutonio");
    assert_eq!(p[0]["used_30d"], 0);
    assert_eq!(p[1]["category"], "duplicate");
    assert_eq!(p[1]["who"], "you", "i plugin di claude.ai li spegne Valerio");
    assert!(p[1]["reason"].as_str().unwrap().contains("emil@plutonio-local"));
    // Senza registro d'uso il pesante resta proposto, marcato come stima.
    let p = proposals(&s, &levels, None);
    assert!(p[0]["reason"].as_str().unwrap().contains("[INF]"));
}
