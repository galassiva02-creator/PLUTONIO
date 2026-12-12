//! «Quando usare cosa» (D-52): per ogni situazione e momento del lavoro, quale componente usare in Claude Code.
//! Tabella decisa con Valerio il 2026-12-11 nel documento «Regole di Plutonio in Claude Code». Le voci sono gli
//! identificativi della base dell'ecosistema; nella skill e nel pianificatore restano solo quelle pronte su
//! questo computer. Dalla 1.2.0 (blueprint §5) la tabella sta in `seed/routing-template.json` (vedi `routing.rs`):
//! qui resta solo il modo di scriverla in Markdown, identico a prima (T-66).

/// La sezione «Sempre attivi» con le sole voci pronte (vuota se nessuna).
pub fn render_always(label: &dyn Fn(&str) -> Option<String>) -> String {
    let rows: Vec<String> = crate::routing::always(&crate::routing::template())
        .iter()
        .filter_map(|(scope, id, how)| label(id).map(|l| format!("| {scope} | {l} | {how} |")))
        .collect();
    if rows.is_empty() {
        return String::new();
    }
    format!(
        "## Sempre attivi\n\nQuesti componenti non servono a un compito preciso: migliorano ogni lavoro del loro ambito. Usali **sempre** quando l'ambito vale, **insieme** ai componenti scelti con la tabella «Quando usare cosa».\n\n| Quando | Componente | Come |\n| --- | --- | --- |\n{}\n\n",
        rows.join("\n")
    )
}

/// La tabella in Markdown con le sole voci disponibili. `label` dà come si chiama una voce in Claude Code,
/// o `None` se su questo computer non è pronta. Una riga senza il componente principale pronto non compare.
pub fn render(label: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut section: &str = "";
    let rows = crate::routing::rows(&crate::routing::template());
    for (sec, situation, main, extra) in &rows {
        let Some(m) = label(main) else { continue };
        if sec.as_str() != section {
            section = sec;
            out.push_str(&format!("\n### {sec}\n\n| Situazione | Usa | Se serve, anche |\n| --- | --- | --- |\n"));
        }
        let ex: Vec<String> = extra.iter().filter_map(|e| label(e)).collect();
        out.push_str(&format!("| {situation} | {m} | {} |\n", if ex.is_empty() { "—".to_string() } else { ex.join(", ") }));
    }
    if out.is_empty() {
        "Nessuna delle voci della tabella è ancora pronta su questo computer: scegli dall'elenco qui sotto.".into()
    } else {
        out.trim().to_string()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    // La tabella com'era in `routes.rs` fino alla 1.1.1 (D-52, D-53), tenuta qui solo per il confronto T-66.
/// (sezione, situazione, componente principale, componenti in aggiunta)
        const ROUTES: &[(&str, &str, &str, &[&str])] = &[
        ("Codice", "Nuova funzione in un progetto", "anthropics/claude-plugins-official/plugins/feature-dev", &["obra/superpowers"]),
        ("Codice", "Correggere un errore", "obra/superpowers", &[]),
        ("Codice", "Specifiche, ticket, domande sul dominio", "mattpocock/skills", &[]),
        ("Codice", "Controllo di sicurezza completo (login, dati personali, segreti)", "cloudflare/security-audit-skill", &[]),
        ("Codice", "Database PostgreSQL o Supabase", "supabase/agent-skills", &[]),
        ("Codice", "Capire un progetto grande o sconosciuto", "graphify-labs/graphify", &[]),
        ("Codice", "Creare o sistemare plugin, skill, agenti", "anthropics/claude-plugins-official/plugins/plugin-dev", &[]),
        ("Codice", "Fine lavoro sul codice: semplificare", "anthropics/claude-plugins-official/plugins/code-simplifier", &[]),
        ("Codice", "Fine lavoro sul codice: revisione", "anthropics/claude-plugins-official/plugins/code-review", &[]),
        ("Codice", "Prima di una PR", "anthropics/claude-plugins-official/plugins/pr-review-toolkit", &[]),
        ("Design e siti", "Pagina, sito o interfaccia nuova", "anthropics/claude-plugins-official/plugins/frontend-design", &["nextlevelbuilder/ui-ux-pro-max-skill"]),
        ("Design e siti", "Rivedere la qualità visiva", "pbakaus/impeccable", &["nutlope/hallmark", "leonxlnx/taste-skill"]),
        ("Design e siti", "Animazioni e micro-interazioni", "emilkowalski/skills", &[]),
        ("Design e siti", "Partire da un file Figma", "figma-mcp", &["anthropics/claude-plugins-official/plugins/frontend-design"]),
        ("Design e siti", "Poster, diagrammi, materiali visivi", "anthropics/skills/canvas-design", &[]),
        ("Design e siti", "Illustrazioni isometriche", "wheresryan22/anatomy", &[]),
        ("Design e siti", "Provare un sito come un utente", "microsoft/playwright", &["browser-use/browser-use"]),
        ("Design e siti", "Pubblicare su hosting e domini", "hostinger", &[]),
        ("Video, audio e social", "Montare un video partendo dalla conversazione", "browser-use/video-use", &["kajisho5/ffmpeg-skill"]),
        ("Video, audio e social", "Tagliare, convertire, unire file video", "kajisho5/ffmpeg-skill", &[]),
        ("Video, audio e social", "Video con React", "remotion-dev/skills", &[]),
        ("Video, audio e social", "Video in HTML con sottotitoli e voce", "heygen-com/hyperframes", &["elevenlabs"]),
        ("Video, audio e social", "Reel animati senza girare", "artemnovitckii/claude-animation-skills", &[]),
        ("Video, audio e social", "Animazione collage da una frase", "megatroll222/vox-collage-broll", &[]),
        ("Video, audio e social", "Video breve su un prodotto", "feitangyuan/onetake", &[]),
        ("Video, audio e social", "Brevi film in uno stile grafico", "lemomo-ai/lemo-opuscar", &[]),
        ("Video, audio e social", "Riassumere o analizzare un video", "kar2phi/video-lens", &["openai/whisper"]),
        ("Video, audio e social", "Trascrivere audio", "openai/whisper", &[]),
        ("Video, audio e social", "Voce generata", "elevenlabs", &[]),
        ("Video, audio e social", "Gestire l'account Instagram", "jakeschincariol/instagram-agent-skill", &[]),
        ("Documenti e marketing", "Word, PDF, Excel, PowerPoint", "anthropics/skills", &[]),
        ("Documenti e marketing", "Testi, SEO, pubblicità, funnel", "coreyhaines31/marketingskills", &[]),
        ("Documenti e marketing", "Piano dei contenuti", "coreyhaines31/marketingskills/content-strategy", &[]),
        ("Documenti e marketing", "Prezzi", "mohitagw15856/pm-claude-skills/pricing-strategy", &[]),
    ];
    
    /// Componenti «sempre attivi» (D-53): non servono a un compito preciso, migliorano ogni lavoro del loro ambito e
    /// si usano insieme agli altri. Verificati alla fonte il 2026-12-11 (README ai commit della base):
    /// Superpowers «The agent checks for relevant skills before any task» (hook SessionStart); Ponytail «Active every
    /// session»; Graphify «Make your assistant always use the graph» (`graphify query` prima di grep e letture);
    /// RTK riscrive i comandi del terminale con un hook, oppure «asks the model to prefer `rtk` commands»;
    /// security-guidance e Impeccable controllano con un hook ciò che l'agente scrive. Plutonio non installa hook né
    /// programmi d'avvio (G-03), quindi la regola chiede a Claude di fare ciò che l'hook avrebbe fatto.
    /// (ambito, voce della base, come usarlo)
        const ALWAYS: &[(&str, &str, &str)] = &[
        ("Ogni lavoro", "obra/superpowers", "prima di ogni compito guarda quali sue skill servono: brainstorming prima di creare qualcosa di nuovo, piano per i lavori lunghi, verifica prima di dire «fatto»"),
        ("Ogni lavoro sul codice", "dietrichgebert/ponytail", "segui le sue regole: il minimo codice che funziona, riusa ciò che c'è già, niente parti superflue"),
        ("Ogni lavoro sul codice", "graphify-labs/graphify", "se nel progetto c'è la cartella `graphify-out/`, prima di cercare o leggere i file chiedi al grafo con `graphify query \"domanda\"`; se manca e il progetto è grande, proponi a Valerio di crearla"),
        ("Ogni lavoro sul codice", "anthropics/claude-plugins-official/plugins/security-guidance", "tieni conto dei suoi avvisi di sicurezza mentre scrivi"),
        ("Codice TypeScript o JavaScript", "anthropics/claude-plugins-official/plugins/typescript-lsp", "usa la sua analisi per tipi, riferimenti ed errori invece di indovinare"),
        ("Ogni comando nel terminale", "rtk-ai/rtk", "metti `rtk` davanti ai comandi che stampano molto (prove, build, `git log`) per risparmiare spazio; `rtk bypass` quando serve l'uscita completa"),
        ("Ogni lavoro su interfacce e siti", "pbakaus/impeccable", "prima di dire «fatto» fai il suo controllo della qualità visiva"),
    ];

    fn old_render(label: &dyn Fn(&str) -> Option<String>) -> String {
        let mut out = String::new();
        let mut section = "";
        for (sec, situation, main, extra) in ROUTES {
            let Some(m) = label(main) else { continue };
            if *sec != section {
                section = sec;
                out.push_str(&format!("\n### {sec}\n\n| Situazione | Usa | Se serve, anche |\n| --- | --- | --- |\n"));
            }
            let ex: Vec<String> = extra.iter().filter_map(|e| label(e)).collect();
            out.push_str(&format!("| {situation} | {m} | {} |\n", if ex.is_empty() { "—".to_string() } else { ex.join(", ") }));
        }
        if out.is_empty() {
            "Nessuna delle voci della tabella è ancora pronta su questo computer: scegli dall'elenco qui sotto.".into()
        } else {
            out.trim().to_string()
        }
    }

    fn old_always(label: &dyn Fn(&str) -> Option<String>) -> String {
        let rows: Vec<String> = ALWAYS.iter().filter_map(|(scope, id, how)| label(id).map(|l| format!("| {scope} | {l} | {how} |"))).collect();
        if rows.is_empty() {
            return String::new();
        }
        format!(
            "## Sempre attivi\n\nQuesti componenti non servono a un compito preciso: migliorano ogni lavoro del loro ambito. Usali **sempre** quando l'ambito vale, **insieme** ai componenti scelti con la tabella «Quando usare cosa».\n\n| Quando | Componente | Come |\n| --- | --- | --- |\n{}\n\n",
            rows.join("\n")
        )
    }

    /// T-66: il testo della tabella e dei «Sempre attivi» è identico byte per byte prima e dopo il passaggio a
    /// `routing.json`, con tutte le voci pronte, con nessuna e con molti sottoinsiemi diversi.
    #[test]
    fn t66_same_text_before_and_after_routing_json() {
        let mut ids: Vec<&str> = ROUTES.iter().flat_map(|(_, _, m, e)| std::iter::once(*m).chain(e.iter().copied())).chain(ALWAYS.iter().map(|a| a.1)).collect();
        ids.sort();
        ids.dedup();
        for seed in 0u64..64 {
            let pick = |id: &str| -> Option<String> {
                let i = ids.iter().position(|x| *x == id)? as u64;
                let on = match seed {
                    0 => true,
                    1 => false,
                    s => (s.wrapping_mul(2654435761).wrapping_add(i * 40503) >> 3) % 3 != 0,
                };
                on.then(|| format!("`{id}`"))
            };
            assert_eq!(super::render(&pick), old_render(&pick), "tabella, caso {seed}");
            // Unica differenza voluta dalla 1.4.0 (G-14): nessun nome proprio nei testi generati.
            assert_eq!(super::render_always(&pick), old_always(&pick).replace("proponi a Valerio di crearla", "proponi di crearla"), "sempre attivi, caso {seed}");
        }
    }

    /// Ogni voce della tabella esiste nella base e non è «solo riferimento».
    #[test]
    fn every_route_points_to_an_installable_base_entry() {
        let base: Value = serde_json::from_str(include_str!("../../core/seed/ecosystem-base.json")).unwrap();
        let errors = crate::routing::check_names(&crate::routing::template(), &base, &|_| true, &|_| false);
        assert!(errors.is_empty(), "{errors:#?}");
    }
}
