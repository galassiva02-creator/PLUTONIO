//! Mascheramento dei segreti: tutto ciò che finisce in log, registro ed errori passa di qui.
use regex::Regex;
use serde_json::Value;
use std::sync::OnceLock;

pub const REDACTED: &str = "[REDACTED]";

fn patterns() -> &'static Vec<Regex> {
    static P: OnceLock<Vec<Regex>> = OnceLock::new();
    P.get_or_init(|| {
        [
            r"sk-ant-[A-Za-z0-9_\-]{10,}",
            r"sk-[A-Za-z0-9]{20,}",
            r"gh[pousr]_[A-Za-z0-9]{20,}",
            r"github_pat_[A-Za-z0-9_]{20,}",
            r"AKIA[0-9A-Z]{16}",
            r"xox[baprs]-[A-Za-z0-9\-]{10,}",
            r"(?i)bearer\s+[A-Za-z0-9._~+/\-]{16,}=*",
            r"-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z ]*PRIVATE KEY-----",
        ]
        .iter()
        .map(|p| Regex::new(p).expect("pattern valido"))
        .collect()
    })
}

fn assignment() -> &'static Regex {
    static A: OnceLock<Regex> = OnceLock::new();
    A.get_or_init(|| {
        Regex::new(r#"(?i)\b((?:[a-z0-9_]*)(?:password|passwd|secret|token|api[_-]?key)[a-z0-9_]*)(\s*[=:]\s*)("[^"]{4,}"|'[^']{4,}'|[^\s"',;]{4,})"#)
            .expect("pattern valido")
    })
}

fn sensitive_key(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    ["password", "passwd", "secret", "token", "api_key", "apikey", "api-key", "authorization", "credential"]
        .iter()
        .any(|s| k.contains(s))
}

/// Maschera per modelli noti e per valori registrati esplicitamente come segreti.
#[derive(Debug, Default, Clone)]
pub struct Masker {
    known: Vec<String>,
}

impl Masker {
    /// Registra un valore segreto noto (per esempio letto da una variabile d'ambiente).
    pub fn register(&mut self, secret: &str) {
        if secret.len() >= 4 && !self.known.iter().any(|s| s == secret) {
            self.known.push(secret.to_string());
            // I più lunghi prima, così un segreto che ne contiene un altro è coperto per intero.
            self.known.sort_by_key(|s| std::cmp::Reverse(s.len()));
        }
    }

    pub fn mask_text(&self, text: &str) -> String {
        let mut out = text.to_string();
        for s in &self.known {
            out = out.replace(s.as_str(), REDACTED);
        }
        for p in patterns() {
            out = p.replace_all(&out, REDACTED).into_owned();
        }
        assignment().replace_all(&out, format!("${{1}}${{2}}{REDACTED}")).into_owned()
    }

    pub fn mask_value(&self, value: &Value) -> Value {
        match value {
            Value::String(s) => Value::String(self.mask_text(s)),
            Value::Array(a) => Value::Array(a.iter().map(|v| self.mask_value(v)).collect()),
            Value::Object(o) => Value::Object(
                o.iter()
                    .map(|(k, v)| {
                        let masked = if sensitive_key(k) && !v.is_null() {
                            Value::String(REDACTED.to_string())
                        } else {
                            self.mask_value(v)
                        };
                        (k.clone(), masked)
                    })
                    .collect(),
            ),
            other => other.clone(),
        }
    }
}
