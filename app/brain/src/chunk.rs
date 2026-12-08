//! Suddivisione di un testo in pezzi (blueprint Fase 7 §5 punto 4): per sezione (titoli Markdown)
//! e per lunghezza, conservando le righe esatte (T-16). Deterministica.

#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// Titolo della sezione più vicina sopra il pezzo, se c'è.
    pub section: Option<String>,
    /// Righe 1-based, comprese.
    pub line_start: usize,
    pub line_end: usize,
    pub text: String,
}

/// Lunghezza massima indicativa di un pezzo, in caratteri.
pub const MAX_CHARS: usize = 1200;

fn heading(line: &str) -> Option<String> {
    let t = line.trim_start();
    let hashes = t.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') {
        let title = t[hashes..].trim().trim_end_matches('#').trim();
        if !title.is_empty() {
            return Some(title.chars().take(300).collect());
        }
    }
    None
}

/// `markdown`: se vero, i titoli `#` aprono una sezione nuova.
pub fn split(text: &str, markdown: bool) -> Vec<Piece> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut section: Option<String> = None;
    let mut cur: Vec<(usize, &str)> = Vec::new();
    let mut cur_len = 0usize;
    let mut in_fence = false;

    fn flush(out: &mut Vec<Piece>, cur: &mut Vec<(usize, &str)>, cur_len: &mut usize, section: &Option<String>) {
        // togli le righe vuote ai bordi
        while cur.first().is_some_and(|(_, l)| l.trim().is_empty()) {
            cur.remove(0);
        }
        while cur.last().is_some_and(|(_, l)| l.trim().is_empty()) {
            cur.pop();
        }
        if let (Some(first), Some(last)) = (cur.first(), cur.last()) {
            out.push(Piece {
                section: section.clone(),
                line_start: first.0,
                line_end: last.0,
                text: cur.iter().map(|(_, l)| *l).collect::<Vec<_>>().join("\n"),
            });
        }
        cur.clear();
        *cur_len = 0;
    }

    for (i, line) in lines.iter().enumerate() {
        let n = i + 1;
        if markdown && line.trim_start().starts_with("```") {
            in_fence = !in_fence;
        }
        if markdown && !in_fence {
            if let Some(h) = heading(line) {
                flush(&mut out, &mut cur, &mut cur_len, &section);
                section = Some(h);
                cur.push((n, line));
                cur_len += line.len() + 1;
                continue;
            }
        }
        // pezzo troppo lungo: si chiude a una riga vuota, oppure comunque oltre il doppio
        if cur_len >= MAX_CHARS && (line.trim().is_empty() || cur_len >= 2 * MAX_CHARS) {
            flush(&mut out, &mut cur, &mut cur_len, &section);
        }
        // una singola riga lunghissima viene spezzata in più pezzi sulla stessa riga
        if line.len() > 2 * MAX_CHARS {
            flush(&mut out, &mut cur, &mut cur_len, &section);
            let chars: Vec<char> = line.chars().collect();
            for part in chars.chunks(MAX_CHARS) {
                out.push(Piece { section: section.clone(), line_start: n, line_end: n, text: part.iter().collect() });
            }
            continue;
        }
        cur.push((n, line));
        cur_len += line.len() + 1;
    }
    flush(&mut out, &mut cur, &mut cur_len, &section);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_sections_and_lines() {
        let t = "# Guida\n\nIntro.\n\n## Rimozione\nSi usa Rimuovi.\nCon copia di sicurezza.\n\n```\n# non è un titolo\n```\n## Fine\nok";
        let p = split(t, true);
        assert_eq!(p.len(), 3);
        assert_eq!((p[0].section.as_deref(), p[0].line_start, p[0].line_end), (Some("Guida"), 1, 3));
        assert_eq!((p[1].section.as_deref(), p[1].line_start, p[1].line_end), (Some("Rimozione"), 5, 11));
        assert!(p[1].text.contains("# non è un titolo"));
        assert_eq!((p[2].section.as_deref(), p[2].line_start, p[2].line_end), (Some("Fine"), 12, 13));
    }

    #[test]
    fn plain_text_long_and_empty() {
        assert!(split("", false).is_empty());
        assert!(split("\n\n  \n", false).is_empty());
        let para = "parola ".repeat(100); // ~700 caratteri
        let t = format!("{para}\n\n{para}\n\n{para}\n\n{para}");
        let p = split(&t, false);
        assert!(p.len() >= 2, "{}", p.len());
        assert!(p.iter().all(|x| x.section.is_none()));
        assert_eq!(p[0].line_start, 1);
        assert_eq!(p.last().unwrap().line_end, 7);
        let long = "x".repeat(5000);
        let p = split(&long, false);
        assert_eq!(p.len(), 5);
        assert!(p.iter().all(|x| x.line_start == 1 && x.line_end == 1));
        // nessun titolo Markdown nel testo semplice
        assert_eq!(split("# a\nb", false)[0].section, None);
    }
}
