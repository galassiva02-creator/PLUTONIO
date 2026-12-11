//! «Quando usare cosa» (D-52): per ogni situazione e momento del lavoro, quale componente usare in Claude Code.
//! Tabella decisa con Valerio il 2026-12-11 nel documento «Regole di Plutonio in Claude Code». Le voci sono gli
//! identificativi della base dell'ecosistema; nella skill e nel pianificatore restano solo quelle pronte su
//! questo computer.

/// (sezione, situazione, componente principale, componenti in aggiunta)
pub const ROUTES: &[(&str, &str, &str, &[&str])] = &[
    ("Codice", "Nuova funzione in un progetto", "anthropics/claude-plugins-official/plugins/feature-dev", &["obra/superpowers"]),
    ("Codice", "Correggere un errore", "obra/superpowers", &[]),
    ("Codice", "Specifiche, ticket, domande sul dominio", "mattpocock/skills", &[]),
    ("Codice", "Codice TypeScript o JavaScript (sempre attivo)", "anthropics/claude-plugins-official/plugins/typescript-lsp", &[]),
    ("Codice", "Login, dati personali, segreti, input dall'esterno (sempre attivo)", "anthropics/claude-plugins-official/plugins/security-guidance", &["cloudflare/security-audit-skill"]),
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

/// La tabella in Markdown con le sole voci disponibili. `label` dà come si chiama una voce in Claude Code,
/// o `None` se su questo computer non è pronta. Una riga senza il componente principale pronto non compare.
pub fn render(label: &dyn Fn(&str) -> Option<String>) -> String {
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

#[cfg(test)]
mod tests {
    /// Ogni voce della tabella esiste nella base e non è «solo riferimento».
    #[test]
    fn every_route_points_to_an_installable_base_entry() {
        let base: serde_json::Value = serde_json::from_str(include_str!("../../core/seed/ecosystem-base.json")).unwrap();
        let ok = |id: &str| base["entries"].as_array().unwrap().iter().any(|e| e["id"] == id && e["install_mode"] != "reference_only");
        for (_, situation, main, extra) in super::ROUTES {
            assert!(ok(main), "{situation}: {main}");
            for e in *extra {
                assert!(ok(e), "{situation}: {e}");
            }
        }
    }
}
