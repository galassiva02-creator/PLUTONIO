//! T-04, T-05 (prima metà), P3-09: doppioni e conflitti senza modelli.
use plutonio_audit::relations::{find, stances, Config, Item};
use plutonio_audit::Effect;

fn item(id: &str, ctype: &str, name: &str, text: &str, description: &str) -> Item {
    Item {
        version_id: id.into(),
        component_type: ctype.into(),
        name: name.into(),
        content_hash: plutonio_import::sha256_tagged(text.as_bytes()),
        namespaced: false,
        text: text.into(),
        description: description.into(),
        hook_key: None,
        path: format!("{name}/SKILL.md"),
    }
}

const REVIEW: &str = "Review the pull request carefully. Check every changed file for bugs, missing tests and unclear names. \
Write a short summary of the problems you found, ordered by severity, and suggest a concrete fix for each one. \
Do not comment on formatting that the linter already handles. Finish with a list of questions for the author.";

#[test]
fn t04_near_duplicate_skills_are_linked_with_score_phrases_and_method() {
    let variant = REVIEW.replace("carefully", "thoroughly");
    let items = vec![
        item("V1", "skill", "review-pr", REVIEW, "Reviews pull requests for bugs, missing tests and naming problems"),
        item("V2", "skill", "pr-review", &variant, "Reviews pull requests for bugs, missing tests and naming issues"),
        item("V3", "skill", "deploy", "Deploy the application to the staging server using the documented release checklist and verify health endpoints afterwards.", "Deploys the app to staging"),
    ];
    let f = find(&items, &Config::default());
    let dup: Vec<_> = f.relations.iter().filter(|r| r.kind == "duplicates").collect();
    assert_eq!(dup.len(), 1, "{:#?}", f.relations);
    let r = dup[0];
    assert_eq!((r.from_version_id.as_str(), r.to_version_id.as_str(), r.rule), ("V1", "V2", "R-02"));
    assert!(r.score.unwrap() >= 0.8 && r.confidence == r.score);
    assert!(r.method.as_deref().unwrap().starts_with("minhash-lsh"));
    assert!(r.explanation.contains("Frasi in comune"), "{}", r.explanation);
    assert!(f.reasons["V1"].iter().any(|x| x.rule == "R-02" && x.effect == Effect::Redundant && x.related_version_id.as_deref() == Some("V2")));
    assert!(!f.reasons.contains_key("V3"));
    // Schema della relazione.
    let schema: serde_json::Value = serde_json::from_str(include_str!("../../../architecture/schemas/relation.schema.json")).unwrap();
    let v = jsonschema::validator_for(&schema).unwrap();
    for rel in &f.relations {
        let mut doc = serde_json::to_value(rel).unwrap();
        doc["id"] = "01JF3AAAAAAAAAAAAAAAAAAAAA".into();
        doc["from_version_id"] = "01JF3BBBBBBBBBBBBBBBBBBBBB".into();
        doc["to_version_id"] = "01JF3CCCCCCCCCCCCCCCCCCCCC".into();
        doc["created_at"] = "2026-12-07T12:00:00Z".into();
        let errors: Vec<String> = v.iter_errors(&doc).map(|e| e.to_string()).collect();
        assert!(errors.is_empty(), "{errors:?}");
    }
}

#[test]
fn identical_content_is_r01_and_not_counted_twice() {
    let items = vec![item("V1", "skill", "a", REVIEW, "x"), item("V2", "skill", "b", REVIEW, "y"), item("V3", "skill", "c", REVIEW, "z")];
    let f = find(&items, &Config::default());
    assert_eq!(f.relations.len(), 2, "{:#?}", f.relations);
    assert!(f.relations.iter().all(|r| r.rule == "R-01" && r.from_version_id == "V1" && r.score == Some(1.0)));
}

#[test]
fn t05_opposite_instructions_conflict() {
    let items = vec![
        item("V1", "rule_context", "team-rules", "# Rules\n\nAlways commit after each change. Run the tests before you push.", ""),
        item("V2", "rule_context", "careful", "# Rules\n\nNever commit without asking the user. Keep answers short.", ""),
        item("V3", "rule_context", "neutral", "# Notes\n\nThe commit history is in the changelog.", ""),
        item("V4", "skill", "italiano", "Rispondi sempre in italiano, anche se la domanda è in inglese.", ""),
        item("V5", "skill", "english", "Always respond in English to keep the logs consistent.", ""),
    ];
    let f = find(&items, &Config::default());
    let c: Vec<_> = f.relations.iter().filter(|r| r.rule == "C-01").collect();
    assert!(c.iter().any(|r| (r.from_version_id.as_str(), r.to_version_id.as_str()) == ("V1", "V2") && r.explanation.contains("commit")), "{c:#?}");
    assert!(c.iter().any(|r| (r.from_version_id.as_str(), r.to_version_id.as_str()) == ("V4", "V5")), "{c:#?}");
    assert!(c.iter().all(|r| r.from_version_id != "V3" && r.to_version_id != "V3"));
    let r = c[0];
    assert_eq!((r.origin, r.confidence), ("inferred", Some(0.6)));
    assert!(r.consequence.is_some() && r.evidence.len() == 2);
    assert!(f.reasons["V2"].iter().any(|x| x.rule == "C-01" && x.effect == Effect::Conflict && x.origin == "inferred"));
    // Le istruzioni nei blocchi di codice non contano.
    assert!(stances("```\nnever commit\n```\n").is_empty());
}

#[test]
fn p3_09_same_names_and_hooks() {
    let mut a = item("V1", "agent", "reviewer", "You review code for security issues and report them.", "Security reviewer");
    let mut b = item("V2", "agent", "reviewer", "You review documentation for typos.", "Docs reviewer");
    a.path = ".claude/agents/reviewer.md".into();
    b.path = "other/.claude/agents/reviewer.md".into();
    let mut c = item("V3", "agent", "reviewer", "Plugin agent.", "Plugin reviewer");
    c.namespaced = true;
    let mut m1 = item("V4", "mcp_server", "github", "", "");
    let mut m2 = item("V5", "mcp_server", "github", "", "");
    m1.content_hash = "sha256:1".into();
    m2.content_hash = "sha256:2".into();
    let s = item("V6", "skill", "deploy", "Deploy steps one two three four five six seven eight nine ten.", "Deploys");
    let cmd = item("V7", "command", "deploy", "Run the deploy script and report the result to the user.", "Deploy command");
    let mut h1 = item("V8", "hook", "PreToolUse:Bash #1", "", "");
    let mut h2 = item("V9", "hook", "PreToolUse:Bash #2", "", "");
    h1.hook_key = Some("PreToolUse:Bash".into());
    h2.hook_key = Some("PreToolUse:Bash".into());
    h2.content_hash = "sha256:other".into();
    let f = find(&[a, b, c, m1, m2, s, cmd, h1, h2], &Config::default());
    let same: Vec<(&str, &str)> = f.relations.iter().filter(|r| r.rule == "R-03").map(|r| (r.from_version_id.as_str(), r.to_version_id.as_str())).collect();
    assert!(same.contains(&("V1", "V2")) && same.contains(&("V4", "V5")) && same.contains(&("V6", "V7")), "{same:?}");
    assert!(!same.iter().any(|(x, y)| *x == "V3" || *y == "V3"), "un agent di plugin ha lo spazio dei nomi");
    assert!(f.relations.iter().filter(|r| r.rule == "R-03").all(|r| r.consequence.as_deref().unwrap().contains("Fonte")));
    // Hook sullo stesso evento: informazione, nessun conflitto.
    assert!(f.reasons["V8"].iter().any(|x| x.rule == "C-02" && x.effect == Effect::Info && x.message.contains("parallelo")));
    assert!(!f.relations.iter().any(|r| r.from_version_id == "V8" || r.to_version_id == "V8"));
}

#[test]
fn r04_overlapping_triggers_are_information() {
    let items = vec![
        item("V1", "skill", "pdf-a", "Completely different body text one about extracting tables from documents.", "Extract tables forms images metadata from PDF documents reliably"),
        item("V2", "skill", "pdf-b", "Another unrelated body describing a workflow for invoices and receipts.", "Extract tables forms images metadata from PDF documents quickly"),
    ];
    let f = find(&items, &Config::default());
    assert!(f.relations.is_empty());
    assert!(f.reasons["V1"].iter().any(|x| x.rule == "R-04" && x.effect == Effect::Info));
}

#[test]
fn deterministic_regardless_of_order() {
    let items = vec![
        item("V1", "rule_context", "a", "Always commit after each change.", ""),
        item("V2", "rule_context", "b", "Never commit without asking.", ""),
        item("V3", "skill", "c", REVIEW, "x"),
        item("V4", "skill", "d", REVIEW, "y"),
    ];
    let mut rev = items.clone();
    rev.reverse();
    let (x, y) = (find(&items, &Config::default()), find(&rev, &Config::default()));
    assert_eq!(x.relations, y.relations);
    assert_eq!(x.reasons, y.reasons);
}

/// P3-11: taratura di C-01 sul corpus. Solo divieti e obblighi diretti sul verbo dell'azione.
#[test]
fn p3_11_c01_only_direct_imperatives() {
    use plutonio_audit::relations::stances;
    let signs = |t: &str| stances(t).into_iter().map(|(a, s, _)| (a, s)).collect::<Vec<_>>();
    assert_eq!(signs("Never commit directly to main."), [("commit".to_string(), -1)]);
    assert_eq!(signs("Always commit after each task."), [("commit".to_string(), 1)]);
    assert_eq!(signs("You must not push to the shared branch."), [("push".to_string(), -1)]);
    assert_eq!(signs("Never push directly to `main`."), [("push".to_string(), -1)]);
    // Usi come nome o frasi in cui il divieto riguarda altro: nessuna istruzione.
    for t in [
        "Do not infer safety from a URL or commit-looking suffix.",
        "Each checkpoint commit message must describe the change.",
        "Never a commit hash.",
        "Never delete without running tests first.",
        "Dates and numbers must use locale-aware formatters.",
        "Stop and ask the user (do not push through) when tests fail.",
        "A good partner is always pushing one step further.",
        "The key must not be committed in the brief, it is already in the vault.",
    ] {
        assert!(signs(t).iter().all(|(a, _)| a.starts_with("language:")), "{t}: {:?}", signs(t));
    }
}
