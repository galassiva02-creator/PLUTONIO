//! P3-01 (parte §6) e FR-013: ogni regola formale, di dipendenza, Windows e licenza
//! ha un esempio che passa e uno che fallisce. I componenti passano dalla vera importazione.
mod common;
use common::*;
use plutonio_audit::Outcome;

const APACHE: &str = "                                 Apache License\n                           Version 2.0, January 2004\n";
const MIT: &str = "MIT License\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\n";

#[test]
fn f01_f02_f14_plugin_manifest() {
    let good = import(&[
        (".claude-plugin/plugin.json", r#"{"name": "good", "skills": "./extra/", "agents": ["./agents/a.md"]}"#),
        ("extra/x/SKILL.md", "---\ndescription: X\n---\nBody\n"),
        ("agents/a.md", "---\nname: a\ndescription: A\n---\nBody\n"),
        ("LICENSE", MIT),
    ]);
    let r = good.audit("plugin", "good");
    assert!(lacks(&r, "F-01") && lacks(&r, "F-02"), "{:?}", rules(&r));
    assert!(!rules(&r).iter().any(|(x, _)| x == "F-14"));
    assert_eq!(r.outcome, Outcome::Compatible, "{:?}", rules(&r));
    schema_ok(&r, good.record("plugin", "good"));

    let bad = import(&[
        ("p/.claude-plugin/plugin.json", r#"{"description": "no name", "commands": "commands/x.md", "agents": ["./missing.md"], "colour": "red"}"#),
        ("p/commands/x.md", "Do X\n"),
        ("LICENSE", MIT),
    ]);
    let r = bad.audit("plugin", "p");
    assert!(has(&r, "F-01", "block"), "{:?}", rules(&r));
    assert_eq!(r.conditions.iter().filter(|c| c.rule == "F-02").count(), 2, "{:?}", r.conditions);
    assert!(has(&r, "F-14", "info"));
    assert_eq!(r.outcome, Outcome::Blocked);
    schema_ok(&r, bad.record("plugin", "p"));

    let broken = import(&[("q/.claude-plugin/plugin.json", "{ not json"), ("LICENSE", MIT)]);
    assert!(has(&broken.audit("plugin", "q"), "F-01", "block"));
}

#[test]
fn f03_f04_f14_skills() {
    let f = import(&[
        ("skills/good/SKILL.md", "---\nname: good\ndescription: Reviews code\nallowed-tools: Read\n---\nBody\n"),
        ("skills/nodesc/SKILL.md", "---\nname: nodesc\n---\nFirst line\n"),
        ("skills/broken/SKILL.md", "---\nname: [unclosed\ndescription: x\n---\nBody\n"),
        ("skills/extra/SKILL.md", "---\nname: extra\ndescription: E\ntriggers: [a]\n---\nBody\n"),
        ("LICENSE", MIT),
    ]);
    let good = f.audit("skill", "good");
    assert!(lacks(&good, "F-03") && good.checks_performed.contains(&"F-04") && good.reasons.iter().all(|x| x.rule != "F-04" && x.rule != "F-14"));
    assert_eq!(good.outcome, Outcome::Compatible, "{:?}", rules(&good));
    assert!(has(&f.audit("skill", "nodesc"), "F-04", "info"));
    let broken = f.audit("skill", "broken");
    assert!(has(&broken, "F-03", "not_verifiable"), "{:?}", rules(&broken));
    assert_eq!(broken.outcome, Outcome::NotVerifiable);
    assert!(has(&f.audit("skill", "extra"), "F-14", "info"));
}

#[test]
fn f05_agents() {
    let f = import(&[
        (".claude/agents/good.md", "---\nname: good\ndescription: Good agent\ntools: Read\n---\nBody\n"),
        (".claude/agents/nodesc.md", "---\nname: nodesc\n---\nBody\n"),
        (".claude/agents/colon.md", "---\nname: \"my:agent\"\ndescription: D\n---\nBody\n"),
        ("LICENSE", MIT),
    ]);
    let good = f.audit("agent", "good");
    assert!(lacks(&good, "F-05"), "{:?}", rules(&good));
    assert!(has(&f.audit("agent", "nodesc"), "F-05", "block"));
    assert!(has(&f.audit("agent", "my:agent"), "F-05", "block"));
}

#[test]
fn f06_to_f10_hooks_and_d01_w01() {
    let hooks = r#"{"hooks": {
        "PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "\"${CLAUDE_PLUGIN_ROOT}\"/scripts/ok.sh"}]}],
        "PostToolUse": [{"hooks": [{"type": "command", "command": "python3 ${CLAUDE_PLUGIN_ROOT}/scripts/missing.py"}]}],
        "OnMagic": [{"hooks": [{"type": "command", "command": "echo hi"}]}],
        "Stop": [{"hooks": [{"type": "weird"}]}],
        "Notification": [{"hooks": [{"type": "http"}]}],
        "SessionStart": [{"hooks": [{"type": "prompt", "prompt": "Say hi"}]}],
        "SessionEnd": [{"hooks": [{"type": "command", "command": "echo bye"}]}]
    }}"#;
    let f = import(&[
        (".claude-plugin/plugin.json", r#"{"name": "hk"}"#),
        ("hooks/hooks.json", hooks),
        ("scripts/ok.sh", "#!/bin/bash\necho ok\n"),
        ("LICENSE", MIT),
    ]);
    let ok = f.audit("hook", "PreToolUse:Bash");
    for rule in ["F-06", "F-07", "F-08", "F-09", "F-10"] {
        assert!(lacks(&ok, rule), "{rule}: {:?}", rules(&ok));
    }
    assert!(ok.conditions.iter().any(|c| c.rule == "D-01" && c.value == "bash"), "{:?}", ok.conditions);
    assert!(ok.conditions.iter().any(|c| c.rule == "W-01"));
    assert_eq!(ok.outcome, Outcome::CompatibleWithConditions);
    schema_ok(&ok, f.record("hook", "PreToolUse:Bash"));

    let missing = f.audit("hook", "PostToolUse:");
    assert!(has(&missing, "F-10", "block"), "{:?}", rules(&missing));
    assert!(missing.conditions.iter().any(|c| c.value == "python3"), "{:?}", missing.conditions);
    assert!(has(&f.audit("hook", "OnMagic:"), "F-06", "not_verifiable"));
    assert!(has(&f.audit("hook", "Stop:"), "F-07", "not_verifiable"));
    assert!(has(&f.audit("hook", "Notification:"), "F-08", "block"));
    assert!(has(&f.audit("hook", "SessionStart:"), "F-09", "block"));
    // Un comando semplice non richiede bash né programmi.
    let bye = f.audit("hook", "SessionEnd:");
    assert_eq!(bye.outcome, Outcome::Compatible, "{:?}", rules(&bye));
}

#[test]
fn f11_f12_mcp_and_d02_d03_d04_w02() {
    let mcp = r#"{"mcpServers": {
        "pinned": {"command": "npx", "args": ["-y", "pkg@1.2.3"], "env": {"API_TOKEN": "${API_TOKEN}", "REGION": "${AWS_REGION}"}},
        "unpinned": {"command": "npx", "args": ["-y", "some-pkg"]},
        "remote": {"url": "https://mcp.example.com/mcp"},
        "typed": {"type": "http", "url": "https://api.example.com/mcp"},
        "sdkone": {"type": "sdk", "command": "x"},
        "unix": {"command": "/usr/local/bin/tool"}
    }}"#;
    let f = import(&[(".mcp.json", mcp), ("LICENSE", MIT)]);
    let pinned = f.audit("mcp_server", "pinned");
    assert!(lacks(&pinned, "F-11") && lacks(&pinned, "D-03"), "{:?}", rules(&pinned));
    assert!(pinned.conditions.iter().any(|c| c.kind == "credential" && c.value == "API_TOKEN"), "{:?}", pinned.conditions);
    assert!(pinned.conditions.iter().any(|c| c.kind == "env_var" && c.value == "AWS_REGION"));
    assert!(pinned.conditions.iter().any(|c| c.kind == "program" && c.value == "npx"));
    schema_ok(&pinned, f.record("mcp_server", "pinned"));
    let un = f.audit("mcp_server", "unpinned");
    assert!(un.conditions.iter().any(|c| c.rule == "D-03"), "{:?} {}", un.conditions, f.record("mcp_server", "unpinned")["version"]["executable_surfaces"]);
    assert!(has(&f.audit("mcp_server", "remote"), "F-11", "block"));
    let typed = f.audit("mcp_server", "typed");
    assert!(lacks(&typed, "F-11"));
    assert!(typed.conditions.iter().any(|c| c.rule == "D-04" && c.value == "api.example.com"), "{:?}", typed.conditions);
    assert!(has(&f.audit("mcp_server", "sdkone"), "F-12", "not_verifiable"));
    let unix = f.audit("mcp_server", "unix");
    assert!(unix.conditions.iter().any(|c| c.rule == "W-02"), "{:?}", unix.conditions);
    assert!(unix.conditions.iter().any(|c| c.rule == "D-01" && c.value == "tool"));
    assert!(pinned.conditions.iter().all(|c| c.rule != "W-02"));
}

#[test]
fn f13_f15_lsp_and_monitors() {
    let f = import(&[
        (".claude-plugin/plugin.json", r#"{"name": "lsp"}"#),
        (".lsp.json", r#"{"go": {"command": "gopls", "extensionToLanguage": {".go": "go"}}, "bad": {"command": "x", "foo": 1}}"#),
        ("monitors/monitors.json", r#"[{"name": "m1", "command": "tail -f log.txt", "description": "Log"}, {"name": "m2", "command": "tail -f x"}]"#),
        ("LICENSE", MIT),
    ]);
    assert!(lacks(&f.audit("lsp_server", "go"), "F-13"));
    assert!(has(&f.audit("lsp_server", "bad"), "F-13", "block"));
    let m1 = f.audit("monitor", "m1");
    assert!(lacks(&m1, "F-15"), "{:?}", rules(&m1));
    assert!(has(&f.audit("monitor", "m2"), "F-15", "block"));
}

#[test]
fn l01_l02_l03_licenses() {
    // L-01: nessuna licenza → ridistribuzione bloccata, uso non bloccato (T-06).
    let none = import(&[("skills/a/SKILL.md", "---\ndescription: A\n---\nBody\n")]);
    let r = none.audit("skill", "a");
    assert_eq!(r.redistribution.status, "blocked");
    assert!(!r.redistribution.reasons.is_empty());
    assert_eq!(r.outcome, Outcome::Compatible);
    schema_ok(&r, none.record("skill", "a"));
    // L-03: Apache-2.0 con NOTICE.
    let apache = import(&[("skills/a/SKILL.md", "---\ndescription: A\n---\nBody\n"), ("LICENSE", APACHE), ("NOTICE", "Copyright Example\n")]);
    let r = apache.audit("skill", "a");
    assert_eq!(r.redistribution.status, "allowed_with_conditions", "{:?}", r.redistribution);
    assert!(r.reasons.iter().any(|x| x.rule == "L-03"));
    // Apache-2.0 senza NOTICE: nessuna condizione.
    let plain = import(&[("skills/a/SKILL.md", "---\ndescription: A\n---\nBody\n"), ("LICENSE", APACHE)]);
    assert_eq!(plain.audit("skill", "a").redistribution.status, "allowed");
    // L-02: licenza del plugin diversa da quella del repository.
    let mixed = import(&[(".claude-plugin/plugin.json", r#"{"name": "mx", "license": "MIT"}"#), ("LICENSE", APACHE)]);
    let r = mixed.audit("plugin", "mx");
    assert!(r.reasons.iter().any(|x| x.rule == "L-02"), "{:?} {:?}", rules(&r), mixed.repo_license);
}

/// P3-02: stesso contenuto, stesso esito e stessa impronta, a ogni ripetizione.
#[test]
fn p3_02_deterministic_report() {
    let files: &[(&str, &str)] = &[(".mcp.json", r#"{"mcpServers": {"a": {"command": "npx", "args": ["-y", "pkg"], "env": {"K_TOKEN": "${K_TOKEN}", "B": "${B_VAR}"}}}}"#)];
    let a = import(files);
    let b = import(files);
    let (ra, rb) = (a.audit("mcp_server", "a"), b.audit("mcp_server", "a"));
    assert_eq!(ra, rb);
    let h = a.record("mcp_server", "a")["version"]["content_hash"].as_str().unwrap();
    assert_eq!(ra.report_hash(h), rb.report_hash(h));
    assert!(ra.checks_not_performed.iter().any(|c| c.check == "execution_test"));
}
