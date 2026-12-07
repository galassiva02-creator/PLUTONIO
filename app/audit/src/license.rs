//! Licenze e ridistribuzione (regole L, `architecture/audit-rules.md`).
//! Riguardano la ridistribuzione, non l'uso: l'effetto sull'esito è solo informativo.
use crate::{Acc, Effect, Evidence, Input};
use plutonio_import::text::{dirname, join};

const NOTICE_NAMES: &[&str] = &["NOTICE", "NOTICE.txt", "NOTICE.md", "notice", "Notice"];

pub(crate) fn check(input: &Input, acc: &mut Acc) {
    let lic = &input.record["version"]["license"];
    let value = lic["value"].as_str().unwrap_or("unknown");
    let evidence = lic["evidence"].as_str().unwrap_or("");
    acc.performed("L-01");
    if value == "unknown" {
        acc.reason("L-01", Effect::Info, "Licenza sconosciuta: si può valutare l'uso personale, ma non ridistribuire.", vec![Evidence::at(input.path())]);
        acc.redistribution.push(("blocked", "Licenza sconosciuta: ridistribuzione bloccata finché non si conosce la licenza (L-01, T-06).".into()));
        return;
    }
    acc.performed("L-02");
    if let Some(repo) = input.repository_license.filter(|r| *r != "unknown") {
        if repo != value {
            acc.reason(
                "L-02",
                Effect::Info,
                format!("La licenza del componente ({value}) è diversa da quella del repository ({repo})."),
                vec![Evidence::at(if evidence.is_empty() { input.path() } else { evidence })],
            );
            acc.redistribution.push(("conditions", format!("Licenze diverse fra componente ({value}) e repository ({repo}): rispettarle entrambe (L-02).")));
        }
    }
    acc.performed("L-03");
    if value.contains("Apache-2.0") {
        if let Some(notice) = find_notice(input) {
            acc.reason("L-03", Effect::Info, format!("Apache-2.0 con file {notice}: chi ridistribuisce deve riportarne le attribuzioni."), vec![Evidence::at(&notice)]);
            acc.redistribution.push(("conditions", format!("Apache-2.0 con {notice}: includere le attribuzioni del NOTICE (L-03, licenza §4(d)).")));
        }
    }
}

/// Cerca un file NOTICE nella cartella del componente e nelle cartelle superiori.
fn find_notice(input: &Input) -> Option<String> {
    let path = input.path();
    let mut dir = if input.component_type() == "plugin" && !path.ends_with(".json") { path.trim_end_matches('/').to_string() } else { dirname(path).to_string() };
    if dir == "." {
        dir.clear();
    }
    loop {
        for n in NOTICE_NAMES {
            let p = join(&dir, n);
            if input.source.exists(&p) {
                return Some(p);
            }
        }
        if dir.is_empty() {
            return None;
        }
        dir = dirname(&dir).to_string();
    }
}
