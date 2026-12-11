//! «Quando usare cosa» (D-52): per ogni situazione e momento del lavoro, quale componente usare in Claude Code.
//! Tabella decisa con Valerio il 2026-12-11 nel documento «Regole di Plutonio in Claude Code». Le voci sono gli
//! identificativi della base dell'ecosistema; nella skill e nel pianificatore restano solo quelle pronte su
//! questo computer.

/// (sezione, situazione, componente principale, componenti in aggiunta)
pub const ROUTES: &[(&str, &str, &str, &[&str])] = &[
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
pub const ALWAYS: &[(&str, &str, &str)] = &[
    ("Ogni lavoro", "obra/superpowers", "prima di ogni compito guarda quali sue skill servono: brainstorming prima di creare qualcosa di nuovo, piano per i lavori lunghi, verifica prima di dire «fatto»"),
    ("Ogni lavoro sul codice", "dietrichgebert/ponytail", "segui le sue regole: il minimo codice che funziona, riusa ciò che c'è già, niente parti superflue"),
    ("Ogni lavoro sul codice", "graphify-labs/graphify", "se nel progetto c'è la cartella `graphify-out/`, prima di cercare o leggere i file chiedi al grafo con `graphify query \"domanda\"`; se manca e il progetto è grande, proponi a Valerio di crearla"),
    ("Ogni lavoro sul codice", "anthropics/claude-plugins-official/plugins/security-guidance", "tieni conto dei suoi avvisi di sicurezza mentre scrivi"),
    ("Codice TypeScript o JavaScript", "anthropics/claude-plugins-official/plugins/typescript-lsp", "usa la sua analisi per tipi, riferimenti ed errori invece di indovinare"),
    ("Ogni comando nel terminale", "rtk-ai/rtk", "metti `rtk` davanti ai comandi che stampano molto (prove, build, `git log`) per risparmiare spazio; `rtk bypass` quando serve l'uscita completa"),
    ("Ogni lavoro su interfacce e siti", "pbakaus/impeccable", "prima di dire «fatto» fai il suo controllo della qualità visiva"),
];

/// La sezione «Sempre attivi» con le sole voci pronte (vuota se nessuna).
pub fn render_always(label: &dyn Fn(&str) -> Option<String>) -> String {
    let rows: Vec<String> = ALWAYS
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
        for (_, id, _) in super::ALWAYS {
            assert!(ok(id), "sempre attivo: {id}");
        }
        for (_, situation, main, extra) in super::ROUTES {
            assert!(ok(main), "{situation}: {main}");
            for e in *extra {
                assert!(ok(e), "{situation}: {e}");
            }
        }
    }
}
