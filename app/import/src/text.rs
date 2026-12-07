//! Lettura di intestazioni YAML e JSON. Il contenuto è sempre trattato come dato.
use regex::Regex;
use saphyr::{LoadableYamlNode, Scalar, Yaml};
use serde_json::{Map, Value};
use std::sync::OnceLock;

/// Dimensione massima di un'intestazione YAML che viene interpretata.
const MAX_FRONTMATTER: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub enum Frontmatter {
    /// Il file non comincia con `---`.
    Absent,
    Parsed(Map<String, Value>),
    /// L'intestazione c'è ma non si legge.
    Invalid(String),
}

impl Frontmatter {
    pub fn map(&self) -> Option<&Map<String, Value>> {
        match self {
            Frontmatter::Parsed(m) => Some(m),
            _ => None,
        }
    }

    /// Valore testuale di un campo, se è una stringa non vuota (o uno scalare).
    pub fn str(&self, key: &str) -> Option<String> {
        match self.map()?.get(key)? {
            Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
            Value::Number(n) => Some(n.to_string()),
            Value::Bool(b) => Some(b.to_string()),
            _ => None,
        }
    }

    pub fn keys(&self) -> Vec<String> {
        self.map().map(|m| m.keys().cloned().collect()).unwrap_or_default()
    }
}

fn anchor() -> &'static Regex {
    static A: OnceLock<Regex> = OnceLock::new();
    A.get_or_init(|| Regex::new(r"(?m)(^|[\s:\[,\-])&[A-Za-z0-9_\-]+(\s|$)").expect("pattern valido"))
}

/// Separa l'intestazione YAML dal corpo. L'intestazione deve cominciare alla prima riga.
pub fn split_frontmatter(text: &str) -> (Frontmatter, &str) {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(rest) = text.strip_prefix("---") else { return (Frontmatter::Absent, text) };
    let Some(rest) = rest.strip_prefix("\r\n").or_else(|| rest.strip_prefix('\n')) else {
        return (Frontmatter::Absent, text);
    };
    // La chiusura è una riga che contiene solo `---`.
    let mut offset = 0;
    let mut end: Option<(usize, usize)> = None;
    for line in rest.split_inclusive('\n') {
        if line.trim_end_matches(['\r', '\n']) == "---" {
            end = Some((offset, offset + line.len()));
            break;
        }
        offset += line.len();
    }
    let Some((yaml_end, body_start)) = end else {
        return (Frontmatter::Invalid("intestazione senza riga di chiusura".into()), text);
    };
    let yaml = &rest[..yaml_end];
    let body = &rest[body_start..];
    if yaml.len() > MAX_FRONTMATTER {
        return (Frontmatter::Invalid("intestazione troppo grande".into()), body);
    }
    if anchor().is_match(yaml) {
        return (Frontmatter::Invalid("intestazione con ancore YAML: non interpretata".into()), body);
    }
    match Yaml::load_from_str(yaml) {
        Ok(docs) => match docs.into_iter().next() {
            None => (Frontmatter::Parsed(Map::new()), body),
            Some(doc) => match yaml_to_json(&doc, 0) {
                Some(Value::Object(m)) => (Frontmatter::Parsed(m), body),
                Some(Value::Null) => (Frontmatter::Parsed(Map::new()), body),
                _ => (Frontmatter::Invalid("l'intestazione non è una mappa chiave-valore".into()), body),
            },
        },
        Err(e) => (Frontmatter::Invalid(format!("YAML non valido: {e}")), body),
    }
}

fn yaml_to_json(y: &Yaml, depth: usize) -> Option<Value> {
    if depth > 32 {
        return None;
    }
    Some(match y {
        Yaml::Value(s) => match s {
            Scalar::Null => Value::Null,
            Scalar::Boolean(b) => Value::Bool(*b),
            Scalar::Integer(i) => Value::from(*i),
            Scalar::FloatingPoint(f) => serde_json::Number::from_f64(f.into_inner()).map(Value::Number).unwrap_or(Value::Null),
            Scalar::String(s) => Value::String(s.to_string()),
        },
        Yaml::Representation(s, _, _) => Value::String(s.to_string()),
        Yaml::Sequence(seq) => Value::Array(seq.iter().map(|v| yaml_to_json(v, depth + 1)).collect::<Option<Vec<_>>>()?),
        Yaml::Mapping(map) => {
            let mut out = Map::new();
            for (k, v) in map {
                let key = match yaml_to_json(k, depth + 1)? {
                    Value::String(s) => s,
                    Value::Null => "null".to_string(),
                    other => other.to_string(),
                };
                out.insert(key, yaml_to_json(v, depth + 1)?);
            }
            Value::Object(out)
        }
        Yaml::Tagged(_, inner) => yaml_to_json(inner, depth + 1)?,
        Yaml::Alias(_) | Yaml::BadValue => return None,
    })
}

/// Prima riga non vuota del corpo, senza i segni di titolo.
pub fn first_line(body: &str) -> Option<String> {
    body.lines()
        .map(|l| l.trim().trim_start_matches('#').trim())
        .find(|l| !l.is_empty())
        .map(|l| truncate(l, 300))
}

pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

pub fn slugify(s: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in s.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    let out = out.trim_matches('-');
    if out.is_empty() {
        "x".to_string()
    } else {
        out.chars().take(63).collect::<String>().trim_matches('-').to_string()
    }
}

pub fn dirname(path: &str) -> &str {
    path.rfind('/').map(|i| &path[..i]).unwrap_or("")
}

pub fn basename(path: &str) -> &str {
    path.rfind('/').map(|i| &path[i + 1..]).unwrap_or(path)
}

pub fn join(dir: &str, rel: &str) -> String {
    if dir.is_empty() {
        rel.to_string()
    } else {
        format!("{dir}/{rel}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_normal_header() {
        let (fm, body) = split_frontmatter("---\nname: review\ndescription: \"Reviews code\"\nallowed-tools: Bash(git *)\n---\n\nBody here\n");
        assert_eq!(fm.str("name").as_deref(), Some("review"));
        assert_eq!(fm.str("description").as_deref(), Some("Reviews code"));
        assert_eq!(fm.str("allowed-tools").as_deref(), Some("Bash(git *)"));
        assert_eq!(first_line(body).as_deref(), Some("Body here"));
    }

    #[test]
    fn header_must_start_on_the_first_line() {
        let (fm, body) = split_frontmatter("\n---\nname: x\n---\ntext");
        assert_eq!(fm, Frontmatter::Absent);
        assert!(body.contains("name: x"));
    }

    #[test]
    fn broken_yaml_is_reported_not_guessed() {
        let (fm, _) = split_frontmatter("---\nname: [unclosed\n---\nbody");
        assert!(matches!(fm, Frontmatter::Invalid(_)));
        let (fm, _) = split_frontmatter("---\nname: x\nno closing line");
        assert!(matches!(fm, Frontmatter::Invalid(_)));
    }

    #[test]
    fn anchors_are_not_expanded() {
        let bomb = "---\na: &a [x, x, x]\nb: [*a, *a, *a]\n---\nbody";
        assert!(matches!(split_frontmatter(bomb).0, Frontmatter::Invalid(_)));
    }

    #[test]
    fn slug_and_paths() {
        assert_eq!(slugify("My Skill: Über-Review!"), "my-skill-ber-review");
        assert_eq!(slugify("***"), "x");
        assert_eq!((dirname("a/b/c.md"), basename("a/b/c.md"), dirname("c.md")), ("a/b", "c.md", ""));
    }
}
