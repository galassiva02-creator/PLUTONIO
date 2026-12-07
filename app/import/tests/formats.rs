//! P2-01 — Ogni formato del §6 del blueprint: un esempio riconosciuto e uno rifiutato.
//! P2-06, P2-12, P2-13 — formati non leggibili, credenziali, sorgenti esterne.
mod common;
use common::*;
use serde_json::json;

const MANIFEST: &str = r#"{"name": "deploy-tools", "version": "1.2.0", "description": "Deployment commands", "license": "MIT"}"#;

#[test]
fn plugin_with_and_without_manifest() {
    let f = import(&[("p/.claude-plugin/plugin.json", MANIFEST), ("p/skills/deploy/SKILL.md", SKILL), ("p/CLAUDE.md", "context")]);
    let p = f.named("plugin", "deploy-tools");
    assert_eq!(p["version"]["declared_version"], json!({"value": "1.2.0", "origin": "declared"}));
    assert_eq!(p["version"]["license"], json!({"value": "MIT", "evidence": "p/.claude-plugin/plugin.json (campo license)", "scope": "component"}));
    assert_eq!(p["portability"], "host_specific");
    // I componenti del plugin hanno il plugin come genitore.
    assert_eq!(f.named("skill", "review")["parent_component_id"], p["id"]);
    // Un CLAUDE.md alla radice del plugin non viene caricato da Claude Code.
    assert!(f.has_finding("ignored_by_host", "p/CLAUDE.md"));
    // Una cartella con skills/ ma senza manifest né voce di marketplace non è un plugin: nulla viene dedotto.
    let g = import(&[("p/skills/deploy/SKILL.md", SKILL)]);
    assert!(g.of_type("plugin").is_empty());
    assert_eq!(g.named("skill", "review")["parent_component_id"], json!(null));
}

#[test]
fn manifest_not_readable_still_gives_a_plugin_and_a_finding() {
    let f = import(&[("p/.claude-plugin/plugin.json", "{ not json"), ("p/skills/s/SKILL.md", SKILL)]);
    assert_eq!(f.named("plugin", "p")["version"]["host_extras"]["has_manifest"], true);
    assert!(f.has_finding("unreadable_format", "p/.claude-plugin/plugin.json"));
    assert_eq!(f.of_type("skill").len(), 1);
}

#[test]
fn manifest_paths_must_stay_inside_the_plugin() {
    let manifest = r#"{"name": "p", "agents": ["./custom/reviewer.md"], "hooks": "../../outside/hooks.json", "commands": "commands/x.md", "mcpServers": "https://example.net/server.mcpb"}"#;
    let f = import(&[
        ("p/.claude-plugin/plugin.json", manifest),
        ("p/custom/reviewer.md", "---\nname: reviewer\ndescription: Reviews code\n---\nYou review.\n"),
        ("outside/hooks.json", r#"{"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "echo no"}]}]}}"#),
    ]);
    assert_eq!(f.named("agent", "reviewer")["source"]["path"], "p/custom/reviewer.md");
    let escapes = f.parsed.findings.iter().filter(|x| x.rule == "path_escape").count();
    assert_eq!(escapes, 2, "`..` e percorso senza `./`: {:?}", f.parsed.findings);
    assert!(f.of_type("hook").is_empty(), "il file fuori dal plugin non viene letto come hook del plugin");
    assert!(f.rules().contains(&"external_source_not_fetched"));
}

#[test]
fn marketplace_entries_internal_and_external() {
    let market = json!({
        "name": "my-market", "owner": {"name": "Me"},
        "metadata": {"pluginRoot": "./plugins"},
        "plugins": [
            {"name": "formatter", "source": "./plugins/formatter", "description": "Formats code", "version": "2.0.0"},
            {"name": "bare", "source": "bare"},
            {"name": "remote", "source": {"source": "github", "repo": "your-org/remote", "sha": "a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0"}},
            {"name": "cmd", "source": {"source": "command", "command": "my-tool claude-plugin-path"}},
            {"name": "npm", "source": {"source": "npm", "package": "@scope/name", "registry": "https://npm.example.com"}},
            {"name": "escape", "source": "./../elsewhere"},
            {"name": "missing", "source": "./plugins/nope"}
        ]
    })
    .to_string();
    let f = import(&[
        (".claude-plugin/marketplace.json", &market),
        ("plugins/formatter/skills/fmt/SKILL.md", SKILL),
        ("plugins/bare/commands/hello.md", "---\ndescription: Says hello\n---\nSay hello.\n"),
    ]);
    // Voci interne: plugin anche senza manifest, con nome e dati dalla voce.
    let p = f.named("plugin", "formatter");
    assert_eq!((p["version"]["description"]["value"].as_str(), p["version"]["declared_version"]["value"].as_str()), (Some("Formats code"), Some("2.0.0")));
    assert_eq!(p["version"]["host_extras"]["has_manifest"], false);
    assert_eq!(f.named("command", "hello")["parent_component_id"], f.named("plugin", "bare")["id"]);
    // Voci esterne: registrate, mai scaricate (P2-13). Il marketplace non è un componente.
    let by = |n: &str| f.parsed.marketplace.iter().find(|m| m.plugin == n).unwrap();
    assert_eq!((by("formatter").source_type, by("formatter").fetched), ("relative", true));
    for (name, kind) in [("remote", "github"), ("cmd", "command"), ("npm", "npm")] {
        assert_eq!((by(name).source_type, by(name).fetched), (kind, false));
    }
    assert!(!by("escape").fetched && !by("missing").fetched);
    assert_eq!(f.rules().iter().filter(|r| **r == "external_source_not_fetched").count(), 3);
    assert_eq!(f.rules().iter().filter(|r| **r == "path_escape").count(), 1);
    assert_eq!(f.of_type("plugin").len(), 2);
    assert!(f.parsed.records.iter().all(|r| r["name"] != "my-market"));
}

#[test]
fn skills_names_defaults_and_support_files() {
    let f = import(&[
        ("skills/with-name/SKILL.md", "---\nname: custom\ndescription: Declared\nlicense: Apache-2.0\n---\nBody\n"),
        ("skills/with-name/reference.md", "More"),
        ("skills/with-name/scripts/helper.py", "print('x')\n"),
        ("skills/no-header/SKILL.md", "# Title line\n\nBody text\n"),
        ("skills/bad-header/SKILL.md", "---\nname: [broken\n---\nFirst body line\n"),
        ("skills/not-a-skill/README.md", "no SKILL.md here"),
    ]);
    let s = f.named("skill", "custom");
    assert_eq!(s["version"]["description"], json!({"value": "Declared", "origin": "declared"}));
    assert_eq!(s["version"]["license"]["value"], "Apache-2.0");
    assert_eq!(s["version"]["executable_surfaces"][0], json!({"kind": "script", "file_path": "skills/with-name/scripts/helper.py", "pinned": "not_applicable", "fetches_from_network": "unknown"}));
    let files: Vec<(&str, &str)> = f.parsed.files[s["id"].as_str().unwrap()].iter().map(|x| (x.path.as_str(), x.role)).collect();
    assert_eq!(files, vec![("skills/with-name/SKILL.md", "definition"), ("skills/with-name/reference.md", "support"), ("skills/with-name/scripts/helper.py", "script")]);
    // Senza intestazione: nome dalla cartella, descrizione dalla prima riga.
    assert_eq!(f.named("skill", "no-header")["version"]["description"], json!({"value": "Title line", "origin": "extracted"}));
    // Intestazione rotta: componente registrato, segnalazione creata, importazione non interrotta (P2-06).
    assert_eq!(f.named("skill", "bad-header")["version"]["description"]["value"], "First body line");
    assert!(f.has_finding("unreadable_format", "skills/bad-header/SKILL.md"));
    assert_eq!(f.of_type("skill").len(), 3);
    // Lo script di una skill non diventa un componente a sé.
    assert!(f.of_type("executable").is_empty());
}

#[test]
fn commands_and_agents() {
    let f = import(&[
        ("p/.claude-plugin/plugin.json", r#"{"name": "p", "commands": {"about": {"content": "Explain the plugin.", "description": "Describe this plugin"}}}"#),
        ("p/commands/db/migrate.md", "---\ndescription: Run migrations\n---\nMigrate.\n"),
        ("p/commands/README.md", "docs"),
        ("p/agents/review/security.md", "---\nname: audit\ndescription: Security review\nhooks: {}\npermissionMode: plan\n---\nYou audit.\n"),
        ("p/agents/notes.md", "Just notes, no header.\n"),
        ("p/agents/broken.md", "---\nname: [x\n---\nbody\n"),
        (".claude/commands/frontend/component.md", "Create a component.\n"),
        (".claude/agents/helper.md", "---\nname: helper\ndescription: Helps\n---\nHelp.\n"),
        ("docs/commands/not-a-command.md", "A page about commands.\n"),
    ]);
    assert_eq!(f.named("command", "db:migrate")["version"]["description"]["value"], "Run migrations");
    assert_eq!(f.named("command", "about")["version"]["description"]["value"], "Describe this plugin");
    assert_eq!(f.named("command", "frontend:component")["parent_component_id"], json!(null));
    assert_eq!(f.of_type("command").len(), 3, "{:?}", f.names());
    let audit = f.named("agent", "audit");
    assert_eq!(audit["portability"], "host_specific");
    let ignored = f.parsed.findings.iter().find(|x| x.rule == "ignored_by_host" && x.path.as_deref() == Some("p/agents/review/security.md")).unwrap();
    assert!(ignored.message.contains("hooks") && ignored.message.contains("permissionMode"));
    // Senza intestazione non è un agent; con intestazione rotta lo è, con il nome del file e una segnalazione.
    f.named("agent", "broken");
    assert!(f.has_finding("unreadable_format", "p/agents/broken.md"));
    f.named("agent", "helper");
    assert_eq!(f.of_type("agent").len(), 3, "{:?}", f.names());
}

#[test]
fn hooks_every_handler_is_a_component() {
    let hooks = json!({"hooks": {
        "PreToolUse": [{"matcher": "Bash", "hooks": [
            {"type": "command", "command": "node", "args": ["${CLAUDE_PLUGIN_ROOT}/scripts/check.js", "--fix"]},
            {"type": "command", "command": "npx some-linter"}
        ]}],
        "Stop": [{"hooks": [
            {"type": "http", "url": "https://hooks.example.net/stop", "headers": {"Authorization": "Bearer abcdefghijklmnopqrstuvwxyz"}},
            {"type": "prompt", "prompt": "Check the result $ARGUMENTS"},
            {"type": "mcp_tool", "server": "plugin:p:db", "tool": "query"}
        ]}]
    }, "modules": ["./mod.js"]})
    .to_string();
    let f = import(&[
        ("hooks/hooks.json", &hooks),
        ("other/hooks/hooks.json", r#"{"PreToolUse": []}"#),
        (".claude/settings.json", r#"{"hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "echo hi"}]}]}, "model": "x"}"#),
        ("skills/s/SKILL.md", "---\nname: s\ndescription: d\nhooks:\n  PostToolUse:\n    - matcher: Edit\n      hooks:\n        - type: command\n          command: ./fmt.sh\n---\nbody\n"),
    ]);
    let hooks = f.of_type("hook");
    assert_eq!(hooks.len(), 8, "{:?}", f.names());
    // Identificatori distinti anche per gestori dello stesso evento (lezione 4 del prototipo).
    let ids: std::collections::BTreeSet<&str> = hooks.iter().map(|h| h["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), 8);
    let surface = |needle: &str| hooks.iter().map(|h| &h["version"]["executable_surfaces"][0]).find(|s| s["command"].as_str().unwrap().contains(needle)).unwrap().clone();
    assert_eq!(surface("check.js")["command"], "node ${CLAUDE_PLUGIN_ROOT}/scripts/check.js --fix");
    assert_eq!((surface("npx")["pinned"].clone(), surface("npx")["fetches_from_network"].clone()), (json!(false), json!(true)));
    assert_eq!(surface("POST https://hooks.example.net")["fetches_from_network"], true);
    assert!(f.rules().contains(&"unpinned_version"));
    // Senza la chiave `hooks` in cima il file non viene caricato da Claude Code.
    assert!(f.has_finding("unreadable_format", "other/hooks/hooks.json"));
    // La credenziale nell'intestazione HTTP è segnalata e non compare da nessuna parte.
    assert!(f.has_finding("plaintext_credential", "hooks/hooks.json"));
    let all = format!("{:?}{:?}", f.parsed.records, f.parsed.findings);
    assert!(!all.contains("abcdefghijklmnopqrstuvwxyz"));
}

#[test]
fn mcp_servers_local_remote_and_credentials() {
    let mcp = json!({"mcpServers": {
        "local": {"command": "npx", "args": ["-y", "@playwright/mcp@latest"], "env": {"API_TOKEN": "${API_TOKEN}"}},
        "pinned": {"command": "uvx", "args": ["tool==1.2.3"]},
        "remote": {"type": "http", "url": "https://mcp.example.net/mcp", "headers": {"Authorization": "Bearer ${TOKEN}"}},
        "leaky": {"type": "sse", "url": "https://leak.example.net/sse", "headers": {"X-Api-Key": "abc123realvaluexyz"}},
        "no-type": {"url": "https://x.example.net/mcp"},
        "not-an-object": 5
    }})
    .to_string();
    let f = import(&[
        (".mcp.json", &mcp),
        ("p/.claude-plugin/plugin.json", r#"{"name": "p", "mcpServers": {"inline": {"command": "node", "args": ["${CLAUDE_PLUGIN_ROOT}/server.js"]}}}"#),
        ("p/.mcp.json", r#"{"db": {"command": "node", "args": ["db.js"]}}"#),
        ("broken/.mcp.json", "{"),
    ]);
    assert_eq!(f.of_type("mcp_server").len(), 7, "{:?}", f.names());
    let local = f.named("mcp_server", "local");
    assert_eq!(local["version"]["executable_surfaces"][0], json!({"kind": "mcp_command", "command": "npx -y @playwright/mcp@latest", "pinned": false, "fetches_from_network": true}));
    assert_eq!(local["version"]["host_extras"]["env_keys"], json!(["API_TOKEN"]));
    assert_eq!(f.named("mcp_server", "pinned")["version"]["executable_surfaces"][0]["pinned"], true);
    let remote = f.named("mcp_server", "remote");
    assert!(remote["version"]["executable_surfaces"].as_array().unwrap().is_empty());
    assert_eq!(remote["version"]["network_domains"], json!(["mcp.example.net"]));
    assert_eq!((remote["portability"].as_str(), remote["functional_roles"][0].as_str()), (Some("cross_agent"), Some("integration")));
    // In un plugin la chiave `mcpServers` può mancare.
    f.named("mcp_server", "db");
    f.named("mcp_server", "inline");
    let rules = f.rules();
    assert_eq!(rules.iter().filter(|r| **r == "unpinned_version").count(), 1);
    assert_eq!(f.parsed.findings.iter().filter(|x| x.rule == "plaintext_credential" && x.message.contains("leaky")).count(), 1);
    assert!(f.parsed.findings.iter().any(|x| x.rule == "ignored_by_host" && x.message.contains("no-type")));
    assert!(f.has_finding("unreadable_format", "broken/.mcp.json"));
    let all = format!("{:?}{:?}", f.parsed.records, f.parsed.findings);
    assert!(!all.contains("abc123realvaluexyz"), "il valore in chiaro non deve comparire");
}

#[test]
fn other_plugin_components() {
    let f = import(&[
        ("p/.claude-plugin/plugin.json", r#"{"name": "p"}"#),
        ("p/.lsp.json", r#"{"gopls": {"command": "gopls", "args": ["serve"], "extensionToLanguage": {".go": "go"}}, "bad": {"args": []}}"#),
        ("p/output-styles/terse.md", "---\nname: terse\ndescription: Answer briefly\n---\nKeep it short.\n"),
        ("p/themes/dracula.json", r#"{"name": "Dracula", "base": "dark"}"#),
        ("p/workflows/audit.js", "export const meta = {name: 'audit'}\n"),
        ("p/monitors/monitors.json", r#"[{"name": "error-log", "command": "tail -F ./logs/error.log", "description": "Application error log"}, {"name": "no-command"}]"#),
        ("p/bin/deploy-tool", "#!/bin/bash\necho hi\n"),
        ("AGENTS.md", "# Rules\n"),
        ("output-styles/outside.md", "not in a plugin"),
    ]);
    assert_eq!(f.of_type("lsp_server").len(), 1);
    assert_eq!(f.named("output_style", "terse")["version"]["description"]["value"], "Answer briefly");
    assert_eq!(f.of_type("output_style").len(), 1);
    assert_eq!(f.named("workflow", "audit")["functional_roles"], json!(["agent_harness", "host_specific"]));
    assert_eq!(f.named("monitor", "error-log")["version"]["executable_surfaces"][0]["kind"], "monitor");
    assert_eq!(f.of_type("monitor").len(), 1);
    assert_eq!(f.named("executable", "deploy-tool")["version"]["executable_surfaces"][0]["kind"], "bin");
    assert_eq!(f.named("rule_context", "AGENTS.md")["portability"], "cross_agent");
    // Il tema resta un file del plugin, non un componente.
    assert!(f.parsed.records.iter().all(|r| r["source"]["path"] != "p/themes/dracula.json"));
    let plugin_files = &f.parsed.files[f.named("plugin", "p")["id"].as_str().unwrap()];
    assert!(plugin_files.iter().any(|x| x.path == "p/themes/dracula.json"));
}

/// P2-12 — Una credenziale finta in un file importato è mascherata ovunque.
#[test]
fn p2_12_fake_credential_is_masked() {
    let secret = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";
    let body = format!("---\nname: s\ndescription: Uses the token {secret} to call the API\n---\nexport GITHUB_TOKEN={secret}\n");
    let f = import(&[("skills/s/SKILL.md", &body)]);
    assert!(f.has_finding("plaintext_credential", "skills/s/SKILL.md"));
    let all = format!("{:?}{:?}", f.parsed.records, f.parsed.findings);
    assert!(!all.contains(secret) && all.contains("[REDACTED]"));
}

/// Reimportare la stessa cartella dà gli stessi identificatori e le stesse impronte.
#[test]
fn identifiers_are_stable_across_imports() {
    let files = [("skills/review/SKILL.md", SKILL), ("hooks/hooks.json", r#"{"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "echo a"}]}]}}"#)];
    let key = |f: &Fixture| -> Vec<(String, String)> {
        let mut v: Vec<_> = f.parsed.records.iter().map(|r| (r["id"].as_str().unwrap().to_string(), r["version"]["content_hash"].as_str().unwrap().to_string())).collect();
        v.sort();
        v
    };
    let (a, b) = (import(&files), import(&files));
    assert_eq!(key(&a), key(&b));
    assert!(a.parsed.records.iter().all(|r| r["id"].as_str().unwrap().len() == 26));
    // Cambia il contenuto: stesso componente, impronta diversa.
    let c = import(&[("skills/review/SKILL.md", &format!("{SKILL}\nOne more line.\n")), files[1]]);
    let (sa, sc) = (a.named("skill", "review"), c.named("skill", "review"));
    assert_eq!(sa["id"], sc["id"]);
    assert_ne!(sa["version"]["content_hash"], sc["version"]["content_hash"]);
}

/// P3-10 — Più plugin nella stessa cartella di un marketplace (`strict: false`, come `anthropics/skills`):
/// una voce, un plugin; l'appartenenza delle skill come relazioni `contains`.
#[test]
fn p3_10_several_plugins_in_one_directory() {
    let market = serde_json::json!({
        "name": "skills-market",
        "plugins": [
            {"name": "document-skills", "source": "./", "strict": false, "description": "Documents", "skills": ["./skills/xlsx", "./skills/pdf"]},
            {"name": "example-skills", "source": "./", "strict": false, "description": "Examples", "skills": ["./skills/art", "./skills/pdf"]},
            {"name": "solo", "source": "./", "strict": false, "skills": ["./skills/missing"]}
        ]
    })
    .to_string();
    let f = import(&[
        (".claude-plugin/marketplace.json", &market),
        ("skills/xlsx/SKILL.md", "---\nname: xlsx\ndescription: Spreadsheets\n---\nBody\n"),
        ("skills/pdf/SKILL.md", "---\nname: pdf\ndescription: PDF files\n---\nBody\n"),
        ("skills/art/SKILL.md", "---\nname: art\ndescription: Art\n---\nBody\n"),
    ]);
    let plugins = f.of_type("plugin");
    assert_eq!(plugins.len(), 3, "{:?}", f.names());
    let id = |name: &str| f.named("plugin", name)["id"].as_str().unwrap().to_string();
    let skill = |name: &str| f.named("skill", name)["id"].as_str().unwrap().to_string();
    let hashes: std::collections::BTreeSet<&str> = plugins.iter().map(|p| p["version"]["content_hash"].as_str().unwrap()).collect();
    assert_eq!(hashes.len(), 3, "contenuti distinti, non doppioni");
    let has = |p: &str, s: &str| f.parsed.contains.contains(&(id(p), skill(s)));
    assert!(has("document-skills", "xlsx") && has("document-skills", "pdf"));
    assert!(has("example-skills", "art") && has("example-skills", "pdf"));
    assert!(!has("document-skills", "art"));
    assert_eq!(f.parsed.contains.len(), 4);
    // Gli identificatori restano stabili a una nuova importazione.
    let again = import(&[
        (".claude-plugin/marketplace.json", &market),
        ("skills/xlsx/SKILL.md", "---\nname: xlsx\ndescription: Spreadsheets\n---\nBody\n"),
        ("skills/pdf/SKILL.md", "---\nname: pdf\ndescription: PDF files\n---\nBody\n"),
        ("skills/art/SKILL.md", "---\nname: art\ndescription: Art\n---\nBody\n"),
    ]);
    assert_eq!(again.parsed.contains, f.parsed.contains);
}
