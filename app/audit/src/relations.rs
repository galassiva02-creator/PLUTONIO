//! Doppioni e conflitti fra componenti (regole R e C, `architecture/audit-rules.md`).
//! Tutto deterministico e senza modelli: impronte, nomi, MinHash con raggruppamento LSH,
//! elenchi chiusi di azioni. I risultati dedotti portano confidenza e metodo.
use crate::{Effect, Evidence, Reason};
use regex::Regex;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::OnceLock;

/// Ciò che serve di un componente per confrontarlo con gli altri.
#[derive(Debug, Clone)]
pub struct Item {
    pub version_id: String,
    pub component_type: String,
    pub name: String,
    pub content_hash: String,
    /// Dentro un plugin: nome con lo spazio dei nomi del plugin.
    pub namespaced: bool,
    /// Testo da confrontare (corpo senza intestazione), vuoto se non è testo.
    pub text: String,
    pub description: String,
    /// Evento e filtro, per gli hook.
    pub hook_key: Option<String>,
    /// File da citare come prova.
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Relation {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub from_version_id: String,
    pub to_version_id: String,
    pub origin: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    pub rule: &'static str,
    pub explanation: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub consequence: Option<String>,
    pub evidence: Vec<Evidence>,
}

#[derive(Debug, Clone, Copy)]
pub struct Config {
    /// Somiglianza minima fra frammenti per R-02 (da tarare sul corpus, P3-12).
    pub similarity: f64,
    /// Parole significative in comune per R-04, e quota minima.
    pub trigger_shared: usize,
    pub trigger_jaccard: f64,
    /// Massimo di relazioni dello stesso tipo per componente, per i gruppi molto grandi.
    pub max_per_item: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config { similarity: 0.7, trigger_shared: 5, trigger_jaccard: 0.6, max_per_item: 10 }
    }
}

pub const SHINGLE: usize = 5;
pub const PERMUTATIONS: usize = 128;
const BANDS: usize = 32;
const MIN_SHINGLES: usize = 8;
const TEXT_TYPES: &[&str] = &["skill", "agent", "command", "rule_context", "output_style"];

pub fn method_minhash() -> String {
    format!("minhash-lsh shingle{SHINGLE} perm{PERMUTATIONS} band{BANDS}")
}

/// Risultato: relazioni e motivi da aggiungere all'esito di ciascuna versione.
#[derive(Debug, Default)]
pub struct Found {
    pub relations: Vec<Relation>,
    pub reasons: BTreeMap<String, Vec<Reason>>,
}

impl Found {
    #[allow(clippy::too_many_arguments)]
    fn reason(&mut self, version: &str, rule: &'static str, effect: Effect, message: String, evidence: Vec<Evidence>, related: Option<&str>, inferred: Option<(f64, String)>) {
        let (origin, confidence, method) = match inferred {
            Some((c, m)) => ("inferred", Some(c), Some(m)),
            None => ("extracted", None, None),
        };
        self.reasons.entry(version.to_string()).or_default().push(Reason {
            rule,
            rule_version: crate::rule(rule).version,
            effect,
            message,
            evidence,
            origin,
            confidence,
            method,
            finding_id: None,
            related_version_id: related.map(str::to_string),
        });
    }

    fn relate(&mut self, rel: Relation, effect: Effect, a: &Item, b: &Item) {
        let inferred = rel.confidence.zip(rel.method.clone());
        let msg_a = format!("{} Altro componente: «{}» ({}).", rel.explanation, b.name, b.path);
        let msg_b = format!("{} Altro componente: «{}» ({}).", rel.explanation, a.name, a.path);
        self.reason(&a.version_id, rel.rule, effect, msg_a, rel.evidence.clone(), Some(&b.version_id), inferred.clone());
        self.reason(&b.version_id, rel.rule, effect, msg_b, rel.evidence.clone(), Some(&a.version_id), inferred);
        self.relations.push(rel);
    }
}

// ------------------------------------------------------------------ impronte

fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e3779b97f4a7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

/// Insieme dei frammenti di `SHINGLE` parole, come impronte.
pub fn shingles(text: &str) -> BTreeSet<u64> {
    let w = words(text);
    if w.len() < SHINGLE {
        return BTreeSet::new();
    }
    w.windows(SHINGLE).map(|s| fnv(s.join(" ").as_bytes())).collect()
}

fn signature(set: &BTreeSet<u64>) -> Vec<u64> {
    (0..PERMUTATIONS as u64).map(|i| set.iter().map(|x| mix(x ^ mix(i + 1))).min().unwrap_or(u64::MAX)).collect()
}

pub fn jaccard(a: &BTreeSet<u64>, b: &BTreeSet<u64>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let inter = a.intersection(b).count();
    inter as f64 / (a.len() + b.len() - inter) as f64
}

/// Coppie candidate (indici in ordine crescente) che condividono almeno una banda.
fn lsh_candidates(sigs: &[(usize, Vec<u64>)]) -> BTreeSet<(usize, usize)> {
    let rows = PERMUTATIONS / BANDS;
    let mut out = BTreeSet::new();
    for band in 0..BANDS {
        let mut buckets: HashMap<u64, Vec<usize>> = HashMap::new();
        for (idx, sig) in sigs {
            let key = sig[band * rows..(band + 1) * rows].iter().fold(band as u64, |h, v| mix(h ^ v));
            buckets.entry(key).or_default().push(*idx);
        }
        for list in buckets.values() {
            // Gruppi enormi: testi di modello ripetuti; si confrontano col primo soltanto.
            if list.len() > 200 {
                for j in &list[1..] {
                    out.insert((list[0].min(*j), list[0].max(*j)));
                }
                continue;
            }
            for (k, i) in list.iter().enumerate() {
                for j in &list[k + 1..] {
                    out.insert(((*i).min(*j), (*i).max(*j)));
                }
            }
        }
    }
    out
}

fn shared_phrases(a: &str, b: &str) -> Vec<String> {
    let wa = words(a);
    let sb: BTreeSet<u64> = shingles(b);
    let mut out: Vec<String> = Vec::new();
    for s in wa.windows(SHINGLE) {
        let p = s.join(" ");
        if sb.contains(&fnv(p.as_bytes())) && !out.iter().any(|o| o.contains(&p)) {
            out.push(p);
            if out.len() == 3 {
                break;
            }
        }
    }
    out
}

// ------------------------------------------------------------------ parole significative

const STOP: &[&str] = &[
    "this", "that", "with", "from", "when", "your", "have", "will", "into", "about", "using", "used", "user", "users",
    "also", "such", "they", "them", "their", "then", "than", "there", "these", "those", "what", "which", "while", "should",
    "would", "could", "must", "need", "needs", "more", "most", "some", "only", "other", "each", "make", "like", "just",
    "skill", "skills", "agent", "agents", "claude", "code", "use", "help", "helps", "task", "tasks", "work", "working",
    "questo", "questa", "quando", "della", "delle", "degli", "nella", "nelle", "sono", "come", "anche", "ogni",
];

fn significant(text: &str) -> BTreeSet<String> {
    words(text).into_iter().filter(|w| w.chars().count() >= 4 && !STOP.contains(&w.as_str()) && !w.chars().all(|c| c.is_ascii_digit())).collect()
}

// ------------------------------------------------------------------ istruzioni opposte

struct Action {
    name: &'static str,
    re: Regex,
}

/// Forme verbali delle azioni dell'elenco chiuso. Taratura P3-11: solo il verbo, non il nome
/// («commit message», «commit-looking», «formatters» non contano).
const ACTION_VERBS: &[(&str, &str)] = &[
    ("commit", r"commit(?:s|ting)?|committa\w*|fare commit"),
    ("push", r#"git push|push(?:ing)? (?:directly )?to [`'"]?(?:main|master|origin|remote|github|production)\b|push(?:ing)? (?:directly )?to (?:the |a |your )?(?:\w+ )?(?:branch|remote|repository|repo)|push(?:ing)? (?:your |the )?(?:changes|commits|branch|code)|pusha\w*|fare push"#),
    ("test", r"run(?:ning)? (?:the |all |your )?tests?|esegui\w* (?:i |tutti i )?test|lancia\w* (?:i )?test"),
    ("format", r"format(?:ting)?|run (?:the )?(?:formatter|prettier)|formatta\w*"),
    ("emoji", r"(?:use|add|include|using|adding) emojis?|usa\w* (?:le )?emoji"),
    ("comments", r"(?:add|write|adding|writing) (?:code )?comments|aggiung\w* commenti|scriv\w* commenti"),
    ("create_files", r"(?:create|creating) (?:new |any |additional )?files?|crea\w* (?:nuovi )?file"),
    ("delete_files", r"(?:delete|deleting|remove|removing) (?:any )?files?|cancella\w* (?:i )?file"),
    ("confirmation", r"ask (?:the user )?(?:for )?(?:confirmation|permission)|chiede\w* conferma|chiedi conferma"),
];

/// Avverbi ammessi fra l'obbligo o il divieto e il verbo («never directly commit»).
const BETWEEN: &str = r"(?:(?:ever|directly|yourself|automatically|manually|again|just|also|then|immediately|silently|blindly|mai|direttamente|automaticamente)\s+){0,2}";

fn actions() -> &'static [Action] {
    static A: OnceLock<Vec<Action>> = OnceLock::new();
    A.get_or_init(|| {
        ACTION_VERBS
            .iter()
            .map(|(name, verb)| Action { name, re: Regex::new(&format!(r"\b(?:{verb})\b")).expect("pattern valido") })
            .collect()
    })
}

/// Divieto o obbligo seguito subito dal verbo dell'azione.
fn directive(name: &str, negative: bool) -> &'static Regex {
    static N: OnceLock<Vec<(&'static str, Regex, Regex)>> = OnceLock::new();
    let all = N.get_or_init(|| {
        ACTION_VERBS
            .iter()
            .map(|(name, verb)| {
                let n = Regex::new(&format!(r"\b(?:never|do not|don't|dont|must not|mustn't|should not|shouldn't|avoid|non\s+(?:devi\s+)?(?:mai\s+)?)\s*{BETWEEN}(?:{verb})\b")).expect("pattern valido");
                let p = Regex::new(&format!(r"\b(?:always|must|sempre|devi|dovete)\s+{BETWEEN}(?:{verb})\b")).expect("pattern valido");
                (*name, n, p)
            })
            .collect()
    });
    let (_, n, p) = all.iter().find(|(n, _, _)| *n == name).expect("azione nota");
    if negative { n } else { p }
}

/// Vero se dopo il verbo viene un nome che lo rende sostantivo («commit message», «commit-looking»).
fn used_as_noun(rest: &str) -> bool {
    let r = rest.trim_start();
    rest.starts_with('-') || ["message", "messages", "hash", "hashes", "sha", "id", "log", "history", "title", "titles", "msg"].iter().any(|w| {
        r.strip_prefix(w).is_some_and(|after| after.chars().next().is_none_or(|c| !c.is_alphanumeric()))
    })
}

fn language() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"\b(respond|reply|answer|write|rispondi|rispondere|scrivi)\w*\s+(only\s+|always\s+|sempre\s+|solo\s+)?in\s+(english|italian|spanish|french|german|portuguese|chinese|japanese|inglese|italiano|spagnolo|francese|tedesco)\b")
            .expect("pattern valido")
    })
}

fn normal_language(l: &str) -> &'static str {
    match l {
        "english" | "inglese" => "english",
        "italian" | "italiano" => "italian",
        "spanish" | "spagnolo" => "spanish",
        "french" | "francese" => "french",
        "german" | "tedesco" => "german",
        "portuguese" => "portuguese",
        "chinese" => "chinese",
        _ => "japanese",
    }
}

/// Istruzioni con segno: (azione, +1 obbligo / -1 divieto, frase).
pub fn stances(text: &str) -> Vec<(String, i8, String)> {
    let mut out: Vec<(String, i8, String)> = Vec::new();
    let mut in_code = false;
    for line in text.lines() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            continue;
        }
        for sentence in line.split(['.', '!', '?', ';']) {
            let s = sentence.to_lowercase();
            if let Some(c) = language().captures(&s) {
                let lang = normal_language(&c[3]);
                out.push((format!("language:{lang}"), 1, sentence.trim().to_string()));
            }
            for a in actions() {
                if !a.re.is_match(&s) {
                    continue;
                }
                let found = |negative: bool| directive(a.name, negative).find_iter(&s).any(|m| !used_as_noun(&s[m.end()..]));
                let sign = if found(true) {
                    -1
                } else if found(false) {
                    1
                } else {
                    continue;
                };
                if !out.iter().any(|(n, g, _)| n == a.name && *g == sign) {
                    out.push((a.name.to_string(), sign, sentence.trim().to_string()));
                }
            }
        }
    }
    out
}

// ------------------------------------------------------------------ calcolo

fn consequence_same_name(ctype: &str) -> &'static str {
    match ctype {
        "agent" => "Claude Code ne usa uno solo: vince la posizione con priorità più alta (gestita, --agents, .claude/agents del progetto, ~/.claude/agents, plugin). Fonte: docs sub-agents, letta il 2026-12-07.",
        "mcp_server" => "Claude Code si collega una volta sola, con l'ambito più alto (locale, progetto, utente, plugin). Fonte: docs MCP, letta il 2026-12-07.",
        _ => "Claude Code ne usa uno solo: vale la precedenza aziendale, personale, progetto, e una skill prevale su un comando con lo stesso nome. Fonte: docs skills, letta il 2026-12-07.",
    }
}

fn same_name_group(t: &str) -> &str {
    // Skill e comandi condividono i nomi dei comandi con la barra.
    if t == "command" { "skill" } else { t }
}

pub fn find(items: &[Item], cfg: &Config) -> Found {
    let mut items: Vec<&Item> = items.iter().collect();
    items.sort_by(|a, b| a.version_id.cmp(&b.version_id));
    let mut found = Found::default();
    let mut paired: BTreeSet<(usize, usize)> = BTreeSet::new();
    let mut per_item: HashMap<(usize, &'static str), usize> = HashMap::new();
    let allow = |i: usize, j: usize, rule: &'static str, per: &mut HashMap<(usize, &'static str), usize>| {
        let a = per.entry((i, rule)).or_default();
        if *a >= cfg.max_per_item {
            return false;
        }
        *a += 1;
        let b = per.entry((j, rule)).or_default();
        *b += 1;
        true
    };

    // R-01: stessa impronta e stesso tipo. Ogni copia si lega alla prima.
    let mut by_hash: BTreeMap<(&str, &str), Vec<usize>> = BTreeMap::new();
    for (i, it) in items.iter().enumerate() {
        by_hash.entry((it.component_type.as_str(), it.content_hash.as_str())).or_default().push(i);
    }
    for group in by_hash.values().filter(|g| g.len() > 1) {
        let first = group[0];
        for &j in &group[1..] {
            paired.insert((first, j));
            let (a, b) = (items[first], items[j]);
            let rel = Relation {
                kind: "duplicates",
                from_version_id: a.version_id.clone(),
                to_version_id: b.version_id.clone(),
                origin: "extracted",
                confidence: None,
                score: Some(1.0),
                method: Some("contenuto identico (stessa impronta)".into()),
                rule: "R-01",
                explanation: "Contenuto identico (stessa impronta).".into(),
                consequence: None,
                evidence: vec![Evidence::at(&a.path), Evidence::at(&b.path)],
            };
            found.relate(rel, Effect::Redundant, a, b);
        }
    }

    // R-02: testo molto simile, solo per i tipi di testo.
    let sets: Vec<(usize, BTreeSet<u64>)> = items
        .iter()
        .enumerate()
        .filter(|(_, it)| TEXT_TYPES.contains(&it.component_type.as_str()))
        .map(|(i, it)| (i, shingles(&it.text)))
        .filter(|(_, s)| s.len() >= MIN_SHINGLES)
        .collect();
    let set_of: HashMap<usize, &BTreeSet<u64>> = sets.iter().map(|(i, s)| (*i, s)).collect();
    let sigs: Vec<(usize, Vec<u64>)> = sets.iter().map(|(i, s)| (*i, signature(s))).collect();
    for (i, j) in lsh_candidates(&sigs) {
        if paired.contains(&(i, j)) || items[i].component_type != items[j].component_type || items[i].content_hash == items[j].content_hash {
            continue;
        }
        let score = jaccard(set_of[&i], set_of[&j]);
        if score < cfg.similarity || !allow(i, j, "R-02", &mut per_item) {
            continue;
        }
        paired.insert((i, j));
        let (a, b) = (items[i], items[j]);
        let phrases = shared_phrases(&a.text, &b.text);
        let score = (score * 1000.0).round() / 1000.0;
        let rel = Relation {
            kind: "duplicates",
            from_version_id: a.version_id.clone(),
            to_version_id: b.version_id.clone(),
            origin: "inferred",
            confidence: Some(score),
            score: Some(score),
            method: Some(method_minhash()),
            rule: "R-02",
            explanation: format!("Testo simile al {:.0}% (frammenti di {SHINGLE} parole).{}", score * 100.0, if phrases.is_empty() { String::new() } else { format!(" Frasi in comune: «{}».", phrases.join("», «")) }),
            consequence: None,
            evidence: vec![Evidence::at(&a.path), Evidence::at(&b.path)],
        };
        found.relate(rel, Effect::Redundant, a, b);
    }

    // R-03: stesso nome, contenuto diverso, fuori dai plugin.
    let mut by_name: BTreeMap<(&str, String), Vec<usize>> = BTreeMap::new();
    for (i, it) in items.iter().enumerate() {
        if it.namespaced || !matches!(it.component_type.as_str(), "skill" | "command" | "agent" | "mcp_server") {
            continue;
        }
        by_name.entry((same_name_group(&it.component_type), it.name.to_lowercase())).or_default().push(i);
    }
    for group in by_name.values().filter(|g| g.len() > 1) {
        for (k, &i) in group.iter().enumerate() {
            for &j in &group[k + 1..] {
                let (a, b) = (items[i], items[j]);
                if a.content_hash == b.content_hash || paired.contains(&(i, j)) || !allow(i, j, "R-03", &mut per_item) {
                    continue;
                }
                let rel = Relation {
                    kind: "conflicts_with",
                    from_version_id: a.version_id.clone(),
                    to_version_id: b.version_id.clone(),
                    origin: "extracted",
                    confidence: None,
                    score: None,
                    method: Some("stesso nome e stesso tipo, contenuto diverso".into()),
                    rule: "R-03",
                    explanation: format!("Stesso nome «{}» e contenuto diverso.", a.name),
                    consequence: Some(consequence_same_name(&a.component_type).into()),
                    evidence: vec![Evidence::at(&a.path), Evidence::at(&b.path)],
                };
                found.relate(rel, Effect::Conflict, a, b);
            }
        }
    }

    // C-01: istruzioni opposte sulla stessa azione.
    type Sides = (Vec<(usize, String)>, Vec<(usize, String)>);
    let mut by_action: BTreeMap<String, Sides> = BTreeMap::new();
    for (i, it) in items.iter().enumerate() {
        if !TEXT_TYPES.contains(&it.component_type.as_str()) {
            continue;
        }
        for (action, sign, sentence) in stances(&it.text) {
            if let Some(lang) = action.strip_prefix("language:") {
                by_action.entry("language".into()).or_default().0.push((i, format!("{lang}\u{0}{sentence}")));
                continue;
            }
            let e = by_action.entry(action).or_default();
            if sign > 0 { e.0.push((i, sentence)) } else { e.1.push((i, sentence)) }
        }
    }
    for (action, (yes, no)) in &by_action {
        let pairs: Vec<((usize, String), (usize, String))> = if action == "language" {
            let mut v = Vec::new();
            for (k, a) in yes.iter().enumerate() {
                for b in &yes[k + 1..] {
                    let (la, lb) = (a.1.split('\u{0}').next().unwrap_or(""), b.1.split('\u{0}').next().unwrap_or(""));
                    if la != lb && a.0 != b.0 {
                        v.push((a.clone(), b.clone()));
                    }
                }
            }
            v
        } else {
            yes.iter().flat_map(|a| no.iter().filter(|b| b.0 != a.0).map(move |b| (a.clone(), b.clone()))).collect()
        };
        for ((i, sa), (j, sb)) in pairs {
            let (i, j, sa, sb) = if i < j { (i, j, sa, sb) } else { (j, i, sb, sa) };
            if !allow(i, j, "C-01", &mut per_item) {
                continue;
            }
            let (a, b) = (items[i], items[j]);
            let clean = |s: &str| s.rsplit('\u{0}').next().unwrap_or(s).to_string();
            let rel = Relation {
                kind: "conflicts_with",
                from_version_id: a.version_id.clone(),
                to_version_id: b.version_id.clone(),
                origin: "inferred",
                confidence: Some(0.6),
                score: None,
                method: Some("elenco chiuso di azioni con obbligo e divieto".into()),
                rule: "C-01",
                explanation: format!("Istruzioni opposte su «{action}»: «{}» e «{}».", plutonio_import::text::truncate(&clean(&sa), 160), plutonio_import::text::truncate(&clean(&sb), 160)),
                consequence: Some("Se si usano insieme, l'agente riceve indicazioni contraddittorie e può seguirne una qualsiasi.".into()),
                evidence: vec![Evidence::at(&a.path).excerpt(&clean(&sa)), Evidence::at(&b.path).excerpt(&clean(&sb))],
            };
            found.relate(rel, Effect::Conflict, a, b);
        }
    }

    // R-04: trigger sovrapposti (solo informazione).
    let descs: Vec<(usize, BTreeSet<String>)> = items
        .iter()
        .enumerate()
        .filter(|(_, it)| matches!(it.component_type.as_str(), "skill" | "agent" | "command"))
        .map(|(i, it)| (i, significant(&it.description)))
        .filter(|(_, s)| s.len() >= cfg.trigger_shared)
        .collect();
    let hashed: Vec<(usize, BTreeSet<u64>)> = descs.iter().map(|(i, s)| (*i, s.iter().map(|w| fnv(w.as_bytes())).collect())).collect();
    let dsigs: Vec<(usize, Vec<u64>)> = hashed.iter().map(|(i, s)| (*i, signature(s))).collect();
    let dset: HashMap<usize, &BTreeSet<String>> = descs.iter().map(|(i, s)| (*i, s)).collect();
    for (i, j) in lsh_candidates(&dsigs) {
        if paired.contains(&(i, j)) {
            continue;
        }
        let (sa, sb) = (dset[&i], dset[&j]);
        let shared: Vec<&String> = sa.intersection(sb).collect();
        let jac = shared.len() as f64 / (sa.len() + sb.len() - shared.len()) as f64;
        if shared.len() < cfg.trigger_shared || jac < cfg.trigger_jaccard || !allow(i, j, "R-04", &mut per_item) {
            continue;
        }
        let (a, b) = (items[i], items[j]);
        let words: Vec<&str> = shared.iter().take(8).map(|s| s.as_str()).collect();
        let msg = |other: &Item| format!("Descrizione simile a «{}» ({}): parole in comune {}. Claude Code potrebbe scegliere l'uno o l'altro.", other.name, other.path, words.join(", "));
        let m = Some((((jac * 1000.0).round() / 1000.0), "parole significative della descrizione in comune".to_string()));
        found.reason(&a.version_id, "R-04", Effect::Info, msg(b), vec![Evidence::at(&a.path)], Some(&b.version_id), m.clone());
        found.reason(&b.version_id, "R-04", Effect::Info, msg(a), vec![Evidence::at(&b.path)], Some(&a.version_id), m);
    }

    // C-02: hook sullo stesso evento e filtro in componenti diversi (solo informazione).
    let mut by_hook: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, it) in items.iter().enumerate() {
        if let Some(k) = &it.hook_key {
            by_hook.entry(k.as_str()).or_default().push(i);
        }
    }
    for (key, group) in by_hook.iter().filter(|(_, g)| g.len() > 1) {
        for &i in group {
            let others: Vec<&str> = group.iter().filter(|&&j| j != i).take(3).map(|&j| items[j].path.as_str()).collect();
            let n = group.len() - 1;
            found.reason(
                &items[i].version_id,
                "C-02",
                Effect::Info,
                format!("Altri {n} hook su «{key}» (per esempio in {}). Claude Code li esegue tutti in parallelo.", others.join(", ")),
                vec![Evidence::at(&items[i].path)],
                None,
                None,
            );
        }
    }

    for list in found.reasons.values_mut() {
        list.sort_by(|a, b| a.rule.cmp(b.rule).then_with(|| a.related_version_id.cmp(&b.related_version_id)).then_with(|| a.message.cmp(&b.message)));
    }
    found.relations.sort_by(|a, b| (a.rule, &a.from_version_id, &a.to_version_id).cmp(&(b.rule, &b.from_version_id, &b.to_version_id)));
    found
}
