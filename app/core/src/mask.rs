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

fn secret_like(value: &str) -> bool {
    let v = value.trim_matches(|c| c == '"' || c == '\'' || c == '`');
    if v.chars().count() < 8 || v.chars().any(char::is_whitespace) {
        return false;
    }
    if v.contains(['<', '>', '[', ']', '{', '}', '$', '%']) || v.chars().all(|c| c == '*' || c == '.' || c == 'x' || c == 'X') {
        return false;
    }
    v.chars().any(|c| c.is_ascii_digit() || "_-+/=!@#&".contains(c)) && v.chars().any(|c| c.is_ascii_alphabetic())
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

    /// Controllo dei testi destinati a uscire da Plutonio (pacchetti generati, T-14): c'è un segreto vero?
    /// Più stretto di `mask_text`, che per i log maschera anche ogni valore dopo «token:» o «password=»:
    /// qui un'assegnazione conta solo se il valore ha la forma di un segreto (almeno 8 caratteri senza spazi,
    /// con una cifra o un simbolo, e non è un segnaposto come `<VALORE>` o `${VAR}`). Così la prosa
    /// «non mostrare password, chiavi o token: indica solo dove sono» non blocca un pacchetto (P4-18).
    pub fn contains_secret(&self, text: &str) -> bool {
        if self.known.iter().any(|s| text.contains(s.as_str())) || patterns().iter().any(|p| p.is_match(text)) {
            return true;
        }
        assignment().captures_iter(text).any(|c| secret_like(c.get(3).map_or("", |m| m.as_str())))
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

#[cfg(test)]
mod tests {
    use super::Masker;

    #[test]
    fn contains_secret_ignores_prose_but_finds_values() {
        let m = Masker::default();
        for prose in [
            "Non mostrare mai il contenuto di password, chiavi o token: indica solo dove sono.",
            "password: chiedila alla persona",
            "token: `<VALORE_SEGRETO>`",
            "api_key = ${API_KEY}",
            "secret: ********",
        ] {
            assert!(!m.contains_secret(prose), "{prose}");
        }
        for secret in ["password: hunter2hunter2", "api_key = \"a1b2c3d4e5f6\"", "ghp_ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789", "TOKEN=abc-def-ghi-jkl"] {
            assert!(m.contains_secret(secret), "{secret}");
        }
        let mut k = Masker::default();
        k.register("parolasegreta");
        assert!(k.contains_secret("la chiave è parolasegreta"));
    }
}
