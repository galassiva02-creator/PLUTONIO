//! T-38 (blueprint della Fase 9 §5-bis, D-36, D-40; tappa 9.7): programmi esterni della base.
//! Con un esecutore finto che annota i comandi: anteprima con comando, licenza e requisiti; senza
//! «Prepara tutto» nessun comando parte; dipendenze prima; niente reinstallazioni; voce senza canale
//! non installabile; disinstallazione solo con la conferma e solo di ciò che ha installato Plutonio.
mod common;

use common::*;
use plutonio_core::consent;
use plutonio_core::ipc::App;
use plutonio_core::ErrorCode;
use plutonio_installer::program;
use plutonio_model::programs::{is_pinned_version, is_safe_package, parse_find, Channel, ProgramCommand, ProgramRunner};
use plutonio_model::{CliOutput, ModelError};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

const BASE: &str = include_str!("../../core/seed/ecosystem-base.json");

fn seed(app: &App) {
    let base: Value = serde_json::from_str(BASE).unwrap();
    for e in base["entries"].as_array().unwrap() {
        app.store()
            .conn()
            .execute(
                "INSERT INTO expected_component (id, origin, entry_json, updated_at) VALUES (?1, 'base', ?2, '2026-12-08T00:00:00Z')",
                rusqlite::params![e["id"].as_str().unwrap(), e.to_string()],
            )
            .unwrap();
    }
}

/// Esecutore finto: tiene l'elenco di che cosa è installato e annota ogni comando.
#[derive(Default)]
struct Fake {
    installed: RefCell<BTreeMap<String, String>>,
    log: RefCell<Vec<String>>,
    missing: Vec<Channel>,
    fail: Vec<String>,
}

impl ProgramRunner for Fake {
    fn locate(&self, c: Channel) -> Option<PathBuf> {
        (!self.missing.contains(&c)).then(|| PathBuf::from(c.tool()))
    }
    fn run(&self, cmd: &ProgramCommand, _t: Duration) -> Result<CliOutput, ModelError> {
        cmd.args()?;
        self.log.borrow_mut().push(cmd.display());
        let out = |code: i32, stdout: String| Ok(CliOutput { code: Some(code), stdout, stderr: String::new(), timed_out: false, duration_ms: 1 });
        match cmd {
            ProgramCommand::Find { channel, package } => {
                let inst = self.installed.borrow();
                match channel {
                    Channel::Winget => match inst.get(package) {
                        Some(v) => out(0, format!("Nome  Id  Versione  Origine\n-----\nQualcosa {package} {v} winget\n")),
                        None => out(-1978335212, "Nessun pacchetto installato corrisponde ai criteri.".into()),
                    },
                    Channel::Npm => match inst.get(package) {
                        Some(v) => out(0, format!("{{\"dependencies\":{{\"{package}\":{{\"version\":\"{v}\"}}}}}}")),
                        None => out(1, "{}".into()),
                    },
                    Channel::Uv => out(0, inst.iter().map(|(k, v)| format!("{k} v{v}\n- comando\n")).collect()),
                }
            }
            ProgramCommand::Install { package, version, .. } => {
                if self.fail.contains(package) {
                    return out(1, "errore di rete finto".into());
                }
                self.installed.borrow_mut().insert(package.clone(), version.clone());
                out(0, "fatto".into())
            }
            ProgramCommand::Uninstall { package, .. } => {
                self.installed.borrow_mut().remove(package);
                out(0, "tolto".into())
            }
        }
    }
}

#[test]
fn commands_are_exact_pinned_and_refuse_anything_else() {
    let d = |c: ProgramCommand| c.display();
    assert_eq!(
        d(ProgramCommand::Install { channel: Channel::Winget, package: "astral-sh.uv".into(), version: "0.13.13".into() }),
        "winget install --id astral-sh.uv --exact --version 0.13.13 --source winget --scope user --silent --accept-package-agreements --accept-source-agreements --disable-interactivity"
    );
    assert_eq!(d(ProgramCommand::Install { channel: Channel::Npm, package: "@playwright/cli".into(), version: "0.1.25".into() }), "npm install --global --no-fund --no-audit @playwright/cli@0.1.25");
    assert_eq!(d(ProgramCommand::Install { channel: Channel::Uv, package: "openai-whisper".into(), version: "20250625".into() }), "uv tool install openai-whisper==20250625");
    for v in ["latest", ">=1.0", "^1.2", "1.0 ; rm", "", "*"] {
        assert!(!is_pinned_version(v), "{v}");
    }
    for (c, p) in [(Channel::Npm, "Skills"), (Channel::Npm, "skills;x"), (Channel::Npm, "--global"), (Channel::Winget, "uv"), (Channel::Uv, "-e ."), (Channel::Uv, "a b"), (Channel::Npm, "@x")] {
        assert!(!is_safe_package(c, p), "{p}");
        assert!(ProgramCommand::Find { channel: c, package: p.into() }.args().is_err());
    }
    let o = CliOutput { code: Some(0), stdout: "graphifyy v0.9.128\n- graphify\nruff v0.5.0\n".into(), stderr: String::new(), timed_out: false, duration_ms: 1 };
    assert_eq!(parse_find(Channel::Uv, "graphifyy", &o).as_deref(), Some("0.9.128"));
}

#[test]
fn t38_programs_install_automatically_with_dependencies_first() {
    let data = tempfile::tempdir().unwrap();
    let mut app = App::open(data.path()).unwrap();
    seed(&app);

    // Anteprima: comando, licenza, requisiti; voce senza canale spiegata.
    let p = program::preview(app.store(), "openai/whisper").unwrap();
    assert_eq!(p["command"], "uv tool install openai-whisper==20250625");
    assert_eq!(p["license"], "MIT");
    assert_eq!(p["requires"], serde_json::json!(["astral-sh/uv", "gyan/ffmpeg"]));
    let m = program::preview(app.store(), "666ghj/mirofish").unwrap();
    assert_eq!((m["installable"].as_bool(), m["command"].is_null()), (Some(false), true));
    assert!(m["warning"].as_str().unwrap().contains("AGPL"));

    // Senza «Prepara tutto» nessun comando parte.
    let fake = Fake { installed: RefCell::new(BTreeMap::from([("Gyan.FFmpeg".to_string(), "8.0".to_string())])), fail: vec!["rtk-ai.rtk".into()], ..Default::default() };
    assert_eq!(program::install(app.store(), &fake, "astral-sh/uv").unwrap_err().code, ErrorCode::ApprovalRequired);
    assert!(fake.log.borrow().is_empty());
    consent::grant(app.store_mut()).unwrap();

    // Whisper prima di uv: aspetta la dipendenza, senza avviare nulla.
    let w = program::install(app.store(), &fake, "openai/whisper").unwrap();
    assert_eq!((w["state"].as_str(), w["requires"].as_str()), (Some("waiting"), Some("astral-sh/uv")));
    assert!(fake.log.borrow().is_empty());

    assert_eq!(program::install(app.store(), &fake, "astral-sh/uv").unwrap()["state"], "installed");
    // FFmpeg c'era già (un'altra versione): non si reinstalla e non si cambia.
    let f = program::install(app.store(), &fake, "gyan/ffmpeg").unwrap();
    assert_eq!((f["state"].as_str(), f["version"].as_str()), (Some("present"), Some("8.0")));
    assert!(!fake.log.borrow().iter().any(|c| c.starts_with("winget install --id Gyan.FFmpeg")));
    assert_eq!(program::install(app.store(), &fake, "openai/whisper").unwrap()["state"], "installed");
    // Seconda volta: niente doppioni.
    let again = program::install(app.store(), &fake, "openai/whisper").unwrap();
    assert_eq!(again["already"], true);
    assert_eq!(fake.log.borrow().iter().filter(|c| c.starts_with("uv tool install")).count(), 1);

    // Senza canale: mai installabile.
    assert_eq!(program::install(app.store(), &fake, "666ghj/mirofish").unwrap()["state"], "not_installable");
    // Errore registrato con il dettaglio.
    let r = program::install(app.store(), &fake, "rtk-ai/rtk").unwrap();
    assert_eq!(r["state"], "failed");
    assert!(r["detail"].as_str().unwrap().contains("errore di rete finto"));
    // npm mancante (Node.js non installato): si aspetta, senza errore.
    let no_npm = Fake { missing: vec![Channel::Npm], ..Default::default() };
    let s = program::install(app.store(), &no_npm, "vercel-labs/skills").unwrap();
    assert_eq!((s["state"].as_str(), s["reason"].as_str()), (Some("waiting"), Some("missing_tool")));

    // Disinstallare: solo con la conferma, e solo ciò che ha installato Plutonio.
    assert_eq!(program::uninstall(app.store(), &fake, "openai/whisper", false).unwrap_err().code, ErrorCode::ApprovalRequired);
    assert_eq!(program::uninstall(app.store(), &fake, "gyan/ffmpeg", true).unwrap_err().code, ErrorCode::Conflict);
    assert_eq!(program::uninstall(app.store(), &fake, "openai/whisper", true).unwrap()["removed"], true);
    assert!(!fake.installed.borrow().contains_key("openai-whisper"));
    // Tolto per scelta: «Prepara tutto» non lo rimette.
    assert_eq!(program::install(app.store(), &fake, "openai/whisper").unwrap()["state"], "skipped");

    let list = program::list(app.store()).unwrap();
    let state = |id: &str| list.iter().find(|p| p["expected_id"] == id).map(|p| p["state"].as_str().unwrap().to_string());
    assert_eq!((state("astral-sh/uv"), state("gyan/ffmpeg"), state("openai/whisper"), state("rtk-ai/rtk")),
        (Some("installed".into()), Some("present".into()), Some("removed".into()), Some("failed".into())));
    let n = |a: &str| count(&app, &format!("SELECT count(*) FROM audit_event WHERE action = '{a}'"));
    assert_eq!((n("program.install_started"), n("program.installed"), n("program.already_present"), n("program.uninstalled")), (3, 3, 2, 1));
    // Il comando esatto è nel registro.
    assert_eq!(count(&app, "SELECT count(*) FROM audit_event WHERE action = 'program.installed' AND details LIKE '%uv tool install openai-whisper==20250625%'"), 1);
}
