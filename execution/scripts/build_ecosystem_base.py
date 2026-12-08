#!/usr/bin/env python3
"""Genera la base dell'ecosistema (Fase 9, blueprint §5) in app/core/seed/ecosystem-base.json.

Fonti: master v0.3 §5 e §25 (elenco curato qui sotto, a mano) e docs/repository-research.csv
(commit esaminato, licenza e data del controllo del 2026-12-07). Nessun accesso alla rete.

Uso: python3 execution/scripts/build_ecosystem_base.py [--check]
Con --check non scrive: esce con 1 se il file salvato è diverso da quello che genererebbe.

Regole (blueprint §5.2): nessuna voce nasce 'pronto' o 'da_configurare' (si calcolano sul PC);
licenza o commit non noti restano 'unknown'; le stelle non entrano in nessun campo.
"""
import csv
import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
CSV = ROOT / "docs" / "repository-research.csv"
OUT = ROOT / "app" / "core" / "seed" / "ecosystem-base.json"
GENERATED_AT = "2026-12-08T02:10:00Z"

# Campi: id, nome, descrizione, url, tipo tecnico, ruolo, categoria, requisiti,
# compatibilità con Claude Code, modo d'installazione, stato, motivo, rimando al manuale, note.
# 'repo' collega la voce alla riga del CSV (commit, licenza, data); None se non c'è.
E = []


# Commit interi dei commit abbreviati del CSV: risolti il 2026-12-08 con `git fetch --filter=blob:none` dal repository
# pubblico (ogni intero inizia con le cifre abbreviate). Servono perché Plutonio scarica senza chiedere a GitHub di risolverli.
FULL_COMMITS = {
    "10228aa": "10228aa6ab781b803a3f3fe9e47c19344376d728",
    "22f0b46": "22f0b463e7a5e579904dd6211a520321035526f7",
    "3744ea9": "3744ea927a04433bce380acf70dcb4e7aa18c217",
    "4adeee6": "4adeee6732a12d1540f49a4d50a38ce8c97f9a53",
    "57d90c8": "57d90c8b288b6d87787e6451f24af6e095ef4488",
    "6690391": "669039194fe272fe458c3c112cb6441b6dcc25a2",
    "6c9ffa5": "6c9ffa552768cf8963dda3253400e7a617bd1455",
    "952435f": "952435f63acece7d2fcb4b4d3c1786c1c43603e0",
    "c1c8a8c": "c1c8a8c1471069fb0e188eeaff69b8e8db6564a8",
    "c82f95b": "c82f95bc9d46711013adb11f692bcd915f559ce0",
    "d94baf8": "d94baf8aebc4a470f0e81cddcb0795d7bf4b76a8",
    "da1245e": "da1245e367935c31d41d6ec99d9d9b6f6f213134",
    "ebd8654": "ebd8654c2c627f721eb8f9c0d1bd4090a29f9e10",
    "fc1cc73": "fc1cc73bceaeba2ffa1d1d8f8a0096663f504c6b",
}

def add(id, name, desc, url, ttype, role, cat, req, cc, mode, ready, reason, ref, repo=None, notes="", license=None, kind=None, commit=None, warning=None):
    E.append(dict(id=id, name=name, description=desc, url=url, technical_type=ttype, functional_role=role,
                  category=cat, requirements=req, claude_code=cc, install_mode=mode, readiness=ready,
                  readiness_reason=reason, manual_ref=ref, repo=repo, notes=notes, license=license, kind=kind,
                  commit=commit, warning=warning))


IMPORT = "Scheda pronta; nulla è stato scaricato o verificato da Plutonio per l'ecosistema"
REF = "Non è una skill né un plugin: Plutonio la cataloga ma non la installa"

# §5.1 / §25.1 — harness e sviluppo
add("mattpocock/skills", "Matt Pocock Skills", "Skill di engineering: specifiche, ticket, domande sul dominio, wayfinder, retrospettive.",
    "https://github.com/mattpocock/skills", "skill_pack", "cross_cutting", "Engineering", ["Nessun runtime; alcuni script .sh di preparazione facoltativi"],
    "declared", "claude_plugin", "da_importare", IMPORT, "§5.1", "mattpocock/skills")
add("obra/superpowers", "Superpowers", "Metodo di lavoro per agenti: brainstorming, piani, TDD, debugging, verifica prima di dichiarare finito.",
    "https://github.com/obra/superpowers", "plugin", "harness", "Engineering", ["Hook SessionStart che esegue uno script: va tenuto spento"],
    "declared", "claude_plugin", "da_verificare", "Contiene un hook che esegue script a ogni sessione: serve una verifica prima dell'uso", "§5.1", "obra/superpowers")
add("affaan-m/ECC", "ECC", "Harness multi-programma: memoria, hook, agenti, sicurezza, gestione del contesto.",
    "https://github.com/affaan-m/ECC", "plugin", "harness", "Engineering", ["Molti hook e script; più programmi"],
    "declared", "reference_only", "solo_riferimento", "Il manuale dice: studiare selettivamente, non installare in blocco", "§5.1", "affaan-m/ECC")
add("DietrichGebert/ponytail", "Ponytail", "Principi di engineering: YAGNI, meno implementazioni superflue.",
    "https://github.com/DietrichGebert/ponytail", "plugin", "cross_cutting", "Engineering", [], "declared", "claude_plugin", "da_importare", IMPORT, "§5.1", "DietrichGebert/ponytail")
add("Graphify-Labs/graphify", "Graphify", "Analisi deterministica di codice e documenti in un grafo di conoscenza.",
    "https://github.com/Graphify-Labs/graphify", "tool", "cross_cutting", "Conoscenza", ["Python", "Hook ed esecuzione di codice: solo in sandbox"],
    "declared", "not_installable_by_plutonio", "da_verificare", "Strumento Python con hook: Plutonio può importarne la skill, non eseguire il codice", "§5.1", "Graphify-Labs/graphify")
add("garrytan/gstack", "gstack", "Review, QA, guardie contro comandi distruttivi, pianificazione.",
    "https://github.com/garrytan/gstack", "plugin", "cross_cutting", "Qualità", ["Hook SessionStart"], "declared", "claude_plugin", "da_verificare",
    "Contiene un hook di avvio: serve una verifica prima dell'uso", "§5.1", "garrytan/gstack")
add("addyosmani/agent-skills", "Agent Skills (Addy Osmani)", "Ciclo definizione, piano, build, test, review, rilascio; qualità, accessibilità, prestazioni.",
    "https://github.com/addyosmani/agent-skills", "plugin", "cross_cutting", "Engineering", [], "declared", "claude_plugin", "da_importare", IMPORT, "§5.1", "addyosmani/agent-skills")
add("anthropics/claude-plugins-official", "Claude Plugins Official", "Marketplace ufficiale di Anthropic per Claude Code.",
    "https://github.com/anthropics/claude-plugins-official", "marketplace", "environment", "Claude Code", [], "declared", "claude_plugin", "da_importare",
    IMPORT + "; i singoli plugin si scelgono uno per uno", "§5.1", "anthropics/claude-plugins-official")
add("anthropics/claude-plugins-official/plugins/plugin-dev", "plugin-dev", "Toolkit ufficiale per progettare plugin, skill, agenti, hook, comandi e MCP.",
    "https://github.com/anthropics/claude-plugins-official/tree/main/plugins/plugin-dev", "plugin", "environment", "Claude Code", [], "declared", "claude_plugin", "da_importare",
    IMPORT, "§5.1", "anthropics/claude-plugins-official", kind="github_subpath")
# Plugin ufficiali scelti da Valerio il 2026-12-08 (scheda «Tieni i 7 utili, togli il resto»), dopo che «Prepara tutto»
# li aveva installati per errore insieme all'intero marketplace.
KEPT = "Scelto da Valerio il 2026-12-08 tra i plugin del marketplace ufficiale."
for _n, _d, _req in [
    ("frontend-design", "Interfacce web curate, lontane dall'aspetto generico.", []),
    ("feature-dev", "Percorso guidato per una funzione nuova: esplorazione del codice, progetto, controllo di qualità.", []),
    ("code-review", "Revisione automatica del codice con più agenti specializzati.", []),
    ("code-simplifier", "Agente che semplifica il codice appena cambiato senza cambiarne il comportamento.", []),
    ("pr-review-toolkit", "Agenti di revisione: commenti, test, gestione degli errori, tipi, qualità.", []),
    ("security-guidance", "Avvisi di sicurezza sul codice scritto da Claude (iniezioni, XSS, segreti scritti nel codice…).", ["Hook su modifiche e fine sessione"]),
    ("typescript-lsp", "Analisi del codice TypeScript e JavaScript per Claude Code.", ["Programma typescript-language-server (installato da Plutonio)"]),
]:
    add(f"anthropics/claude-plugins-official/plugins/{_n}", _n, _d, f"https://github.com/anthropics/claude-plugins-official/tree/main/plugins/{_n}",
        "plugin", "cross_cutting", "Engineering", _req, "declared", "claude_plugin", "da_importare", IMPORT, "§5.1", "anthropics/claude-plugins-official",
        kind="github_subpath", notes=KEPT)
add("typescript-language-server", "TypeScript Language Server", "Programma che serve al plugin typescript-lsp per capire il codice TypeScript e JavaScript.",
    "https://github.com/typescript-language-server/typescript-language-server", "tool", "environment", "Engineering", ["Node.js", "TypeScript nel progetto"],
    "not_applicable", "external_program", "da_verificare", "Dipendenza", "§5.1", license="Apache-2.0", kind="github",
    notes="Dipendenza di typescript-lsp aggiunta il 2026-12-08; usa il TypeScript del progetto (verificato su npm il 2026-12-08: 6.1.0, Apache-2.0).")
add("vercel-labs/skills", "Vercel Skills CLI", "Programma per trovare e installare skill in più programmi, con lockfile e impronte.",
    "https://github.com/vercel-labs/skills", "tool", "environment", "Distribuzione", ["Node.js"], "not_applicable", "reference_only", "solo_riferimento",
    "Riferimento per importazione ed esportazione; la sicurezza resta a Plutonio", "§5.1", "vercel-labs/skills")
add("msitarzewski/agency-agents", "Agency Agents", "Raccolta di agenti per ruoli e discipline.", "https://github.com/msitarzewski/agency-agents",
    "agent_pack", "domain", "Agenti", [], "unknown", "claude_plugin", "da_importare", IMPORT + " (finora solo metadati)", "§25.1", "msitarzewski/agency-agents")
add("nutlope/hallmark", "Hallmark", "Skill di design contro i risultati generici.", "https://github.com/nutlope/hallmark", "skill", "domain", "Design", [],
    "unknown", "skill_folder", "da_importare", IMPORT + " (finora solo metadati; possibile doppione di altre skill di design)", "§25.1", "Nutlope/hallmark")
add("rtk-ai/rtk", "RTK", "Programma Rust che riduce i token usati dagli agenti.", "https://github.com/rtk-ai/rtk", "tool", "environment", "Efficienza",
    ["Programma da installare a parte"], "unknown", "not_installable_by_plutonio", "solo_riferimento", REF, "§25.1", "rtk-ai/rtk")
add("666ghj/MiroFish", "MiroFish", "Motore di simulazione multi-agente e grafo di conoscenza.", "https://github.com/666ghj/MiroFish", "framework", "domain",
    "Simulazione", [], "not_applicable", "reference_only", "solo_riferimento", "Licenza AGPL-3.0: solo ispirazione, nessun codice incorporato", "§5.5", "666ghj/MiroFish")
add("HKUDS/CLI-Anything", "CLI-Anything", "Genera interfacce a riga di comando per far usare agli agenti programmi esistenti; include plugin per Claude Code, skill e il catalogo CLI-Hub.",
    "https://github.com/HKUDS/CLI-Anything", "plugin", "integration", "Integrazioni", ["Python 3.10+", "pip install cli-anything-hub per il catalogo", "I programmi da collegare vanno installati a parte"],
    "declared", "claude_plugin", "da_verificare",
    "Plugin con codice Python che genera ed esegue programmi: Plutonio installa solo componenti senza codice eseguibile, serve la verifica",
    "richiesta di Valerio 2026-12-08", license="Apache-2.0",
    notes="Pagina del repository letta il 2026-12-08 (copia del 2026-11-23): cartelle .claude-plugin e cli-anything-plugin, skill in skills/cli-anything-<programma>/SKILL.md; installazione dichiarata: /plugin marketplace add HKUDS/CLI-Anything poi /plugin install cli-anything. Commit non ancora fissato.")
# §25.2 — Claude Code
add("anthropics/skills", "Anthropic Skills", "Skill ufficiali di esempio, comprese quelle per PDF, Word, PowerPoint, Excel.", "https://github.com/anthropics/skills",
    "skill_pack", "domain", "Documenti", [], "declared", "claude_plugin", "da_verificare", "Licenza da verificare skill per skill", "§25.2", "anthropics/skills")
add("anthropics/skills/canvas-design", "Canvas Design", "Skill ufficiale per materiali visivi e diagrammi.", "https://github.com/anthropics/skills/tree/main/skills/canvas-design",
    "skill", "domain", "Design", [], "declared", "skill_folder", "da_verificare", "Licenza da verificare per questa skill", "§5.2", "anthropics/skills", kind="github_subpath")
add("anthropics/claude-code", "Claude Code (repository)", "Repository pubblico del programma Claude Code.", "https://github.com/anthropics/claude-code", "runtime", "environment",
    "Claude Code", [], "not_applicable", "reference_only", "solo_riferimento", "È il programma stesso: si installa dal primo avvio (passo 2), non dal catalogo", "§25.2", "anthropics/claude-code")
# §5.2 / §25.3 — design
add("nextlevelbuilder/ui-ux-pro-max-skill", "UI UX Pro Max", "Pattern e design system per interfacce.", "https://github.com/nextlevelbuilder/ui-ux-pro-max-skill",
    "plugin", "domain", "Design", ["Server MCP da fissare a una versione prima dell'uso"], "declared", "claude_plugin", "da_verificare", "Contiene un MCP: va fissato e verificato", "§5.2", "nextlevelbuilder/ui-ux-pro-max-skill")
add("leonxlnx/taste-skill", "Taste Skill", "Direzione artistica e coerenza visiva.", "https://github.com/leonxlnx/taste-skill", "skill", "domain", "Design",
    ["Contiene install.sh: non va eseguito"], "declared", "skill_folder", "da_importare", IMPORT, "§5.2", "Leonxlnx/taste-skill")
add("pbakaus/impeccable", "Impeccable", "Linguaggio di design, critica e controllo della qualità visiva.", "https://github.com/pbakaus/impeccable", "plugin", "domain", "Design",
    ["Hook SessionStart"], "declared", "claude_plugin", "da_verificare", "Contiene un hook: da valutare a parte", "§5.2", "pbakaus/impeccable")
add("emilkowalski/skills", "Emil Kowalski Skills", "Animazioni, micro-interazioni e revisione del frontend.", "https://github.com/emilkowalski/skills", "skill_pack", "domain", "Design",
    [], "unknown", "claude_plugin", "da_importare", IMPORT + " (finora solo metadati)", "§5.2", "emilkowalski/skills")
add("wheresryan22/anatomy", "Anatomy", "Illustrazioni isometriche di macchine e sistemi.", "https://github.com/wheresryan22/anatomy", "skill", "domain", "Design", [],
    "unknown", "skill_folder", "da_importare", IMPORT + " (finora solo metadati)", "§5.6", "wheresryan22/anatomy")
# §5.3 / §25.4 — sicurezza e test
add("cloudflare/security-audit-skill", "Security Audit Skill", "Audit di sicurezza in più fasi con validatore indipendente.", "https://github.com/cloudflare/security-audit-skill",
    "skill", "domain", "Sicurezza", ["Il manuale chiede sandbox vera e rete spenta sul bersaglio"], "declared", "skill_folder", "da_importare", IMPORT, "§5.3", "cloudflare/security-audit-skill")
add("howardhsieh/agent-security-skills", "Agent Security Skills", "Audit della catena di fornitura, permessi, MCP, threat model, guardie.", "https://github.com/howardhsieh/agent-security-skills",
    "skill_pack", "domain", "Sicurezza", ["Hook di sicurezza"], "unknown", "claude_plugin", "da_verificare", "Repository recente con hook: va valutato per utilità tecnica", "§5.3", "howardhsieh/agent-security-skills")
add("microsoft/playwright", "Playwright", "Framework di test e automazione del browser.", "https://github.com/microsoft/playwright", "framework", "environment", "Test",
    ["Node.js", "Browser da scaricare"], "not_applicable", "not_installable_by_plutonio", "solo_riferimento", REF, "§25.4", "microsoft/playwright")
# §5.4 / §5.6 / §25.5 — documenti, database, automazione, marketing
add("supabase/agent-skills", "Supabase Agent Skills", "Schema, query, migrazioni e sicurezza per PostgreSQL e Supabase.", "https://github.com/supabase/agent-skills",
    "skill_pack", "domain", "Database", [], "declared", "claude_plugin", "da_importare", IMPORT, "§5.6", "supabase/agent-skills")
add("n8n-io/skills", "n8n Skills", "Progettare e correggere workflow n8n tramite il suo MCP.", "https://github.com/n8n-io/skills", "skill_pack", "integration", "Automazione",
    ["Server MCP di n8n e un'istanza n8n"], "unknown", "claude_plugin", "da_verificare", "Usa un MCP esterno: Plutonio non installa MCP", "§5.6", "n8n-io/skills")
add("coreyhaines31/marketingskills", "Marketing Skills", "SEO, copywriting, analytics, funnel, CRO, pubblicità, contenuti.", "https://github.com/coreyhaines31/marketingskills",
    "skill_pack", "domain", "Marketing", [], "unknown", "claude_plugin", "da_importare", IMPORT, "§5.6", "coreyhaines31/marketingskills")
add("coreyhaines31/marketingskills/content-strategy", "Content Strategy", "Skill di strategia dei contenuti (parte di Marketing Skills).",
    "https://github.com/coreyhaines31/marketingskills/tree/main/skills/content-strategy", "skill", "domain", "Marketing", [], "unknown", "skill_folder", "da_importare",
    IMPORT, "§25.5", "coreyhaines31/marketingskills", kind="github_subpath")
add("mohitagw15856/pm-claude-skills/pricing-strategy", "Pricing Strategy", "Skill di strategia dei prezzi.",
    "https://github.com/mohitagw15856/pm-claude-skills/tree/main/skills/pricing-strategy", "skill", "domain", "Strategia", [], "unknown", "skill_folder", "da_importare",
    IMPORT, "§5.6", "mohitagw15856/pm-claude-skills", kind="github_subpath")
# §5.6 / §25.6 — video, audio, contenuti
add("openai/whisper", "Whisper", "Modello di trascrizione audio.", "https://github.com/openai/whisper", "model", "domain", "Audio", ["Python", "FFmpeg", "Modello da scaricare"],
    "not_applicable", "not_installable_by_plutonio", "solo_riferimento", REF, "§5.6", "openai/whisper")
add("remotion-dev/remotion", "Remotion", "Framework per generare video con React.", "https://github.com/remotion-dev/remotion", "framework", "domain", "Video", ["Node.js"],
    "not_applicable", "not_installable_by_plutonio", "solo_riferimento", REF + "; licenza da leggere (NOASSERTION)", "§5.6", "remotion-dev/remotion")
add("PeterL1n/RobustVideoMatting", "RobustVideoMatting", "Modello per togliere lo sfondo dai video.", "https://github.com/PeterL1n/RobustVideoMatting", "model", "domain", "Video",
    ["Python", "GPU consigliata"], "not_applicable", "reference_only", "solo_riferimento", "Licenza GPL-3.0 e progetto non mantenuto: solo riferimento", "§5.6", "PeterL1n/RobustVideoMatting")
# D-47 (2026-12-08, Valerio): le skill ufficiali di Remotion entrano nella base (https://www.remotion.dev/docs/ai/skills,
# letto il 2026-12-08: «npx skills add remotion-dev/skills»); commit letto dall'API di GitHub il 2026-12-08.
add("remotion-dev/skills", "Remotion Skills", "Skill ufficiali di Remotion: creare, animare, sottotitolare e rendere video con React.",
    "https://github.com/remotion-dev/skills", "skill_pack", "domain", "Video", ["Node.js (Remotion parte da solo dentro ogni progetto video, con npx)"],
    "declared", "claude_plugin", "da_importare", "Skill ufficiali: Plutonio le installa in automatico", "§5.6",
    commit="1441a11e95db35443bd76bb318386c0d3ca00053", notes="Aggiunte per scelta di Valerio (D-47).")
add("kajisho5/ffmpeg-skill", "FFmpeg Skill", "Skill e server MCP che guidano FFmpeg.", "https://github.com/kajisho5/ffmpeg-skill", "skill", "domain", "Video", ["FFmpeg installato a parte", "Server MCP"],
    "unknown", "skill_folder", "da_verificare", "Contiene un MCP: Plutonio non installa MCP; la skill va verificata", "§5.6", "kajisho5/ffmpeg-skill")
add("kar2phi/video-lens", "Video Lens", "Sintesi e analisi di video con timestamp.", "https://github.com/kar2phi/video-lens", "skill", "domain", "Video", [], "unknown", "skill_folder",
    "da_importare", IMPORT, "§5.6", "kar2phi/video-lens")
add("browser-use/video-use", "Video Use", "Montaggio video con agenti: trascrive, taglia, rende e corregge il colore partendo dalla conversazione.",
    "https://github.com/browser-use/video-use", "skill", "domain", "Video",
    ["FFmpeg", "Python 3.10+ con requests, librosa, matplotlib, pillow, numpy (le chiede Claude al primo uso)", "Chiave ElevenLabs (la inserisci tu al primo uso)"],
    "declared", "skill_folder", "da_importare",
    "Skill: Plutonio la installa in automatico (D-47); le librerie Python e la chiave ElevenLabs le chiede Claude al primo uso", "§25.6", "browser-use/video-use",
    license="MIT", commit="43cfc566833548093455c9d4a46bd69913b7e552",
    notes="README letto il 2026-12-08: SKILL.md nella radice, script accanto; si installa come skill (D-47).")
add("browser-use/browser-use", "Browser Use", "Framework di agenti per il browser.", "https://github.com/browser-use/browser-use", "framework", "domain", "Browser", ["Python"],
    "not_applicable", "not_installable_by_plutonio", "solo_riferimento", REF, "§5.6", "browser-use/browser-use")
add("elevenlabs", "ElevenLabs", "Servizio esterno di voce e sintesi vocale.", "https://elevenlabs.io/", "service", "integration", "Audio",
    ["Account e chiave del servizio", "Possibili costi"], "not_applicable", "not_installable_by_plutonio", "solo_riferimento",
    "Servizio esterno: termini, costi e privacy da verificare; nessuna credenziale in Plutonio", "§5.6", license="unknown", kind="website")
add("wisprflow", "Wispr Flow", "App di dettatura vocale.", "https://wisprflow.ai/", "service", "integration", "Audio", ["App da installare a parte"],
    "not_applicable", "not_installable_by_plutonio", "solo_riferimento", "App esterna: integrazione da verificare", "§5.6", license="unknown", kind="website")
add("n8n", "n8n (connettore)", "Connettore MCP del tuo n8n: Claude può vedere e avviare i tuoi workflow.", "https://docs.n8n.io/connect/connect-to-n8n-mcp-server/",
    "mcp", "integration", "Automazione", ["Un'istanza n8n tua con il server MCP attivo", "Account n8n"], "unknown", "claude_mcp", "da_verificare",
    "Serve l'indirizzo del tuo n8n", "§5.6", license="unknown", kind="website", notes="Connettore confermato da Valerio il 2026-12-08 (D-35).")
# Dipendenze dei programmi esterni (D-40: le dipendenze fanno parte della configurazione standard).
add("gyan/ffmpeg", "FFmpeg", "Programma per leggere, convertire e montare audio e video; serve a Whisper e alle skill video.", "https://www.gyan.dev/ffmpeg/builds/",
    "tool", "environment", "Video", [], "not_applicable", "external_program", "da_verificare", "Dipendenza", "§5.6", license="GPL-3.0", kind="website",
    notes="Dipendenza aggiunta il 2026-12-08 (tappa 9.7): build Windows di Gyan, pacchetto WinGet Gyan.FFmpeg.")
add("astral-sh/uv", "uv", "Gestore di programmi Python: installa ogni programma in un ambiente separato.", "https://github.com/astral-sh/uv",
    "tool", "environment", "Ambienti", [], "not_applicable", "external_program", "da_verificare", "Dipendenza", "§5.6", license="Apache-2.0 OR MIT", kind="github",
    notes="Dipendenza aggiunta il 2026-12-08 (tappa 9.7): serve per installare Graphify, Whisper e Browser Use in ambienti Python separati.")
# §25.7 — integrazioni da chiarire
add("figma-mcp", "Figma MCP (\"SIGMA MCP\")", "Server MCP remoto ufficiale di Figma; Valerio ha confermato che SIGMA MCP è questo (D-05, 2026-12-08).",
    "https://mcp.figma.com/mcp", "mcp", "integration", "Design", ["Account Figma"], "unknown", "not_installable_by_plutonio", "da_verificare",
    "D-05 aperta: serve la conferma di Valerio; Plutonio non installa MCP", "§25.7", license="unknown", kind="website")
add("hostinger", "Hostinger", "Servizio di hosting: API, CLI o MCP ufficiali da verificare.", "https://www.hostinger.com/", "service", "integration", "Hosting", ["Account Hostinger"],
    "unknown", "not_installable_by_plutonio", "da_verificare", "Da distinguere un MCP di terzi da un servizio ufficiale", "§25.7", license="unknown", kind="website")
add("google-antigravity", "Google Antigravity", "Ambiente di sviluppo AI di Google; non è una skill.", "https://antigravity.google/", "runtime", "environment", "Ambienti",
    [], "not_applicable", "reference_only", "solo_riferimento", "Ambiente da valutare, non un componente del catalogo", "§25.7", license="unknown", kind="website")


# Richiesta di Valerio del 2026-12-08 01:08 UTC: social e «creazione di contenuti per social».
# Repository letti dal cloud con git fetch --depth 1 il 2026-12-08; commit fissati qui sotto.
SOCIAL = "richiesta di Valerio 2026-12-08 (social)"
CODE = "Contiene programmi (script): va verificato; poi si installa in automatico con la base (scelta di Valerio del 2026-12-08)"
add("jakeschincariol/instagram-agent-skill", "Instagram Agent", "Tredici skill per gestire un account Instagram: Reel con formule di apertura, didascalie, caroselli, storie, piano settimanale, commenti, risposte, messaggi, riuso dei contenuti, revisione del profilo e un controllo che rende i testi meno artificiali.",
    "https://github.com/Jakeschincariol/instagram-agent-skill", "plugin", "domain", "Social", ["Python 3 per sei piccoli script facoltativi"],
    "declared", "claude_plugin", "da_verificare", CODE, SOCIAL, license="MIT", commit="d03c56bb598be770c60b201f94237e5d1a4268a6",
    notes="Plugin Claude Code (.claude-plugin/plugin.json, versione 1.0.0) con marketplace proprio; skills/ig-reel/hooks.json è un elenco di formule, non un'azione automatica di Claude Code.")
add("heygen-com/hyperframes", "HyperFrames", "Video scritti in HTML e trasformati in filmati: composizioni, animazioni, sottotitoli, voce fuori campo, effetti che seguono l'audio, riprese di siti web.",
    "https://github.com/heygen-com/hyperframes", "plugin", "domain", "Contenuti per social", ["Node.js 22+", "FFmpeg", "Il programma hyperframes (npm) viene avviato dalle skill"],
    "declared", "claude_plugin", "da_verificare", CODE, "§5.6; " + SOCIAL, license="Apache-2.0", commit="76014856b9ffd466f5daf7b3c40a652eddf29df2",
    notes="Prima era solo un programma di riferimento; dal 2026-12-08 ha un plugin Claude Code (.claude-plugin/plugin.json, versione 0.10.21) con 9 skill. Repository grande (oltre 11.000 file): si importa solo il plugin.")
add("megatroll222/vox-collage-broll", "Collage B-roll", "Trasforma una frase di circa 5 secondi in una breve animazione in stile collage di carta, con voce facoltativa; chiede conferma prima di creare immagini e video.",
    "https://github.com/MegaTroll222/VOX-COLLAGE-BROLL", "skill", "domain", "Contenuti per social", ["Connettore MaxFusion (servizio esterno con account, possibili costi)", "FFmpeg"],
    "declared", "skill_folder", "da_importare", IMPORT, SOCIAL, license="MIT", commit="2e9b8a93a2834e4d670700ab9e4827a8baf3b668",
    warning="Funziona solo con il servizio esterno MaxFusion (https://mcp.maxfusion.ai/mcp): account e costi sono da verificare; l'accesso lo fa Valerio in Claude",
    notes="Una sola skill senza programmi; usa il modello video gemini-omni-flash tramite MaxFusion.")
add("artemnovitckii/claude-animation-skills", "Animation Skills", "Undici skill per creare animazioni per i Reel senza girare video: low-poly, stile Minecraft, stile Kurzgesagt, omini stilizzati, grafiche minimali, mappe con percorso, grafici e altro.",
    "https://github.com/artemnovitckii/claude-animation-skills", "plugin", "domain", "Contenuti per social", ["Node.js 18+", "Python 3.9+", "FFmpeg", "HyperFrames, three.js e Playwright (li prepara il suo kit)"],
    "declared", "claude_plugin", "da_verificare", CODE, SOCIAL, license="MIT", commit="53f914f7c694b4d4db707e34ebf9af5b3fc18814",
    notes="Plugin Claude Code versione 1.1.0. Il kit di preparazione (kit/setup.ps1) installa FFmpeg con winget e scarica librerie: Plutonio non lo lancia, prepara i requisiti dai canali ufficiali.")
add("feitangyuan/onetake", "onetake", "Brevi video animati su un prodotto (10-60 secondi), costruiti come una pagina HTML resa fotogramma per fotogramma, con suono, voce e sottotitoli.",
    "https://github.com/feitangyuan/onetake", "skill", "domain", "Contenuti per social", ["Node.js", "Python 3", "FFmpeg"],
    "declared", "skill_folder", "da_verificare", CODE, SOCIAL, license="PolyForm-Noncommercial-1.0.0", commit="10ca725efa17697e31fd48394df0921b18509d97",
    warning="Licenza solo per uso non commerciale: Valerio lo tiene per uso personale (scelta del 2026-12-08); per video di lavoro o per clienti serve onetake Pro",
    notes="Una skill (SKILL.md alla radice) con script in lib/ e scripts/.")
add("lemomo-ai/lemo-opuscar", "Lemo Opuscar", "Crea brevi film in uno degli stili grafici della raccolta: Claude fa da regista, disegna, aggiunge musica e mixa il suono.",
    "https://github.com/lemomo-ai/lemo-opuscar", "plugin", "domain", "Contenuti per social", ["Python 3 (numpy, scipy, soundfile, soxr, pillow, fonttools)", "Node.js", "FFmpeg"],
    "declared", "claude_plugin", "da_verificare", CODE, SOCIAL, license="MIT AND CC-BY-NC-4.0", commit="439b98af08b04400f8fd8a8dd19cd773c0c96532",
    warning="Testi e istruzioni con licenza non commerciale (CC BY-NC 4.0); i film che crei sono tuoi, anche per uso commerciale",
    notes="Plugin in plugin/.claude-plugin; repository grande (circa 4.000 file).")


# D-35 / D-36 (2026-12-08): Valerio vuole nel pacchetto iniziale anche connettori e programmi esterni.
# (modo, stato, motivo, avviso) che sostituiscono i valori sopra.
PROG = "Programma esterno: canale ufficiale, versione e requisiti da verificare alla tappa 9.7; si installa solo col sì"
MCP = "Connettore: comando ufficiale da verificare alla fonte; l'accesso all'account lo fa la persona in Claude con /mcp"
OVERRIDE = {
    "graphify-labs/graphify": ("external_program", "da_verificare", PROG, None),
    "rtk-ai/rtk": ("external_program", "da_verificare", PROG, None),
    "microsoft/playwright": ("external_program", "da_verificare", PROG, None),
    "openai/whisper": ("external_program", "da_verificare", PROG, None),
    "remotion-dev/remotion": ("reference_only", "solo_riferimento", "Si usa dentro ogni progetto video (npx create-video): le skill ufficiali sono nella voce «Remotion Skills» (D-47); licenza speciale per le aziende", None),
    "browser-use/browser-use": ("external_program", "da_verificare", PROG, None),
    "wisprflow": ("external_program", "da_verificare", PROG + "; app con account proprio", None),
    "google-antigravity": ("external_program", "da_verificare", PROG + "; app con account Google", None),
    "vercel-labs/skills": ("external_program", "da_verificare", PROG, None),
    "666ghj/mirofish": ("reference_only", "solo_riferimento", "Tolto dal pacchetto standard da Valerio (D-48): resta nel catalogo come riferimento", "Licenza AGPL-3.0: uso personale possibile, ma non va incorporato o ridistribuito"),
    "peterl1n/robustvideomatting": ("reference_only", "solo_riferimento", "Tolto dal pacchetto standard da Valerio (D-48): resta nel catalogo come riferimento", "Licenza GPL-3.0 e progetto non più mantenuto"),
    "n8n": ("reference_only", "solo_riferimento", "Tolto dal pacchetto standard da Valerio (D-48): se un giorno usi n8n, si aggiunge con il tuo indirizzo", None),
    "n8n-io/skills": ("reference_only", "solo_riferimento", "Tolto dal pacchetto standard da Valerio (D-48) insieme al connettore n8n", None),
    "affaan-m/ecc": ("claude_plugin", "da_verificare", "Plugin molto grande con hook che eseguono script: serve la verifica", "Molto grande: oltre 1.000 skill e molti hook; il manuale consiglia di scegliere solo le parti utili"),
    "figma-mcp": ("claude_mcp", "da_verificare", "Comando ufficiale verificato il 2026-12-08: claude mcp add --transport http figma https://mcp.figma.com/mcp (ambito user); accesso con /mcp in Claude; manca il sì di Valerio", None),
    "elevenlabs": ("claude_mcp", "da_verificare", MCP + "; servizio a pagamento con account proprio", None),
    "hostinger": ("claude_mcp", "da_verificare", MCP + "; distinguere un MCP ufficiale da uno di terzi", None),
    "anthropics/claude-code": ("reference_only", "solo_riferimento", "È Claude Code stesso: lo installa il passo 2 del primo avvio", None),
}


# Connettori remoti (D-36, tappa 9.6): comandi verificati alla fonte il 2026-12-08.
# command_source 'inferred': la pagina ufficiale non mostra il comando per Claude Code, si usa la forma generica.
CONNECTOR = {
    "figma-mcp": dict(name="figma", transport="http", url="https://mcp.figma.com/mcp",
                      source_doc="https://developers.figma.com/docs/figma-mcp-server/remote-server-installation", checked_at="2026-12-08", command_source="official"),
    "hostinger": dict(name="hostinger", transport="http", url="https://mcp.hostinger.com",
                      source_doc="https://www.hostinger.com/support/11079316-hostinger-api-mcp-server/", checked_at="2026-12-08", command_source="official"),
    "elevenlabs": dict(name="elevenlabs", transport="http", url="https://api.elevenlabs.io/v1/mcp",
                       source_doc="https://elevenlabs.io/docs/eleven-api/resources/mcp-server", checked_at="2026-12-08", command_source="inferred"),
    "n8n": dict(name="n8n", transport="http", url="user_supplied", url_hint="https://<indirizzo del tuo n8n>/mcp-server/http",
                source_doc="https://docs.n8n.io/connect/connect-to-n8n-mcp-server/mcp-client-examples", checked_at="2026-12-08", command_source="official"),
}
CONN_REASON = {
    "figma-mcp": "Connettore ufficiale: Plutonio lo aggiunge in automatico (ambito user); l'accesso a Figma lo fai tu in Claude con /mcp",
    "hostinger": "Connettore ufficiale: Plutonio lo aggiunge in automatico (ambito user); l'accesso a Hostinger lo fai tu in Claude con /mcp",
    "elevenlabs": "Connettore ufficiale remoto (comando per Claude Code dedotto dalla forma generica): Plutonio lo aggiunge in automatico; l'accesso lo fai tu in Claude con /mcp; servizio con costi propri",
    "n8n": "Serve l'indirizzo del tuo n8n: poi Plutonio aggiunge il connettore in automatico; l'accesso lo fai tu in Claude con /mcp",
}


# Programmi esterni (D-36, D-40, tappa 9.7): canale ufficiale e versione fissata, verificati il 2026-12-08.
# winget: manifesti in https://github.com/microsoft/winget-pkgs (HEAD del 2026-12-08); npm e PyPI: versione pubblicata il 2026-12-08.
# channel 'none': nessun canale ufficiale installabile; resta da_verificare e non si installa.
WG = "https://github.com/microsoft/winget-pkgs/tree/master/manifests/"
PROGRAM = {
    "gyan/ffmpeg": dict(channel="winget", package="Gyan.FFmpeg", version="9.1", command="ffmpeg", source_doc=WG + "g/Gyan/FFmpeg/9.1"),
    "astral-sh/uv": dict(channel="winget", package="astral-sh.uv", version="0.13.13", command="uv", source_doc=WG + "a/astral-sh/uv/0.13.13"),
    "rtk-ai/rtk": dict(channel="winget", package="rtk-ai.rtk", version="1.3.0", command="rtk", source_doc="https://github.com/rtk-ai/rtk (README, «winget install rtk-ai.rtk»)"),
    "wisprflow": dict(channel="winget", package="WisprFlow.WisprFlow", version="1.6.1710", command="Wispr Flow", source_doc=WG + "w/WisprFlow/WisprFlow/1.6.1710"),
    "google-antigravity": dict(channel="winget", package="Google.Antigravity", version="2.38.0", command="Antigravity", source_doc=WG + "g/Google/Antigravity/2.38.0"),
    "typescript-language-server": dict(channel="npm_global", package="typescript-language-server", version="6.1.0", command="typescript-language-server",
                                       source_doc="https://github.com/typescript-language-server/typescript-language-server (README, «npm install -g typescript-language-server typescript»; registro npm 2026-12-08)"),
    "vercel-labs/skills": dict(channel="npm_global", package="skills", version="1.10.1", command="skills", source_doc="https://github.com/vercel-labs/skills (README, «npx skills»)"),
    "microsoft/playwright": dict(channel="npm_global", package="@playwright/cli", version="0.1.25", command="playwright-cli",
                                 source_doc="https://github.com/microsoft/playwright-cli (README, «npm install -g @playwright/cli»)"),
    "graphify-labs/graphify": dict(channel="uv_tool", package="graphifyy", version="0.9.128", command="graphify", requires=["astral-sh/uv"],
                                   source_doc="https://github.com/Graphify-Labs/graphify (README, «uv tool install graphifyy»)"),
    "openai/whisper": dict(channel="uv_tool", package="openai-whisper", version="20250625", command="whisper", requires=["astral-sh/uv", "gyan/ffmpeg"],
                           source_doc="https://github.com/openai/whisper (README, «pip install -U openai-whisper»; uv tool = stesso pacchetto in un ambiente separato, dedotto)",
                           note="Scarica anche PyTorch: diversi GB"),
    "browser-use/browser-use": dict(channel="uv_tool", package="browser-use", version="1.0.9", command="browser-use", requires=["astral-sh/uv"],
                                    source_doc="https://github.com/browser-use/browser-use (README; comando browser-use nel pacchetto 1.0.9)"),
    "666ghj/mirofish": dict(channel="none", why_none="Non ha un pacchetto ufficiale: si avvia dal codice sorgente (Docker oppure Python e Node.js). Plutonio non lo installa.",
                            source_doc="https://github.com/666ghj/MiroFish"),
    "peterl1n/robustvideomatting": dict(channel="none", why_none="Nessun pacchetto ufficiale: è un modello da usare dal codice, e il progetto non è più mantenuto.",
                                        source_doc="https://github.com/PeterL1n/RobustVideoMatting"),
}


def program_reason(p):
    if p["channel"] == "none":
        return p["why_none"]
    how = {"winget": "WinGet", "npm_global": "npm", "uv_tool": "uv (ambiente Python separato)"}[p["channel"]]
    return f"Programma esterno: Plutonio lo installa in automatico con {how}, versione {p['version']} fissata"


def main() -> int:
    rows = {r["repository"].lower(): r for r in csv.DictReader(CSV.open(encoding="utf-8"))}
    entries = []
    for e in E:
        row = rows.get((e["repo"] or "").lower())
        commit = e["commit"] or (row or {}).get("commit_ispezionato") or "unknown"
        commit = FULL_COMMITS.get(commit, commit)
        if not __import__("re").fullmatch(r"[0-9a-f]{7,40}", commit):
            commit = "unknown"
        checked = ((row or {}).get("snapshot_utc") or "")[:10] or ("2026-12-08" if e["notes"] else "unknown")
        lic = e["license"] or ((row or {}).get("licenza_spdx") or "unknown")
        if lic in ("", "non rilevata", "NOASSERTION"):
            lic = "unknown"
        kind = e["kind"] or "github"
        entry = {
            "id": e["id"].lower(), "name": e["name"], "description": e["description"],
            "source": {"kind": kind, "url": e["url"], "commit": commit if kind.startswith("github") else "unknown", "checked_at": checked},
            "technical_type": e["technical_type"], "functional_role": e["functional_role"], "category": e["category"],
            "requirements": e["requirements"],
            "compatibility": {"claude_code": e["claude_code"],
                              "with_components": "unknown: si calcola con la verifica della Fase 3 dopo l'importazione"},
            "install_mode": e["install_mode"], "license": lic, "readiness": e["readiness"],
            "readiness_reason": e["readiness_reason"], "manual_ref": e["manual_ref"],
        }
        ov = OVERRIDE.get(entry["id"])
        if e["warning"]:
            entry["warning"] = e["warning"]
        if ov:
            entry["install_mode"], entry["readiness"], entry["readiness_reason"] = ov[0], ov[1], ov[2]
            if ov[3]:
                entry["warning"] = ov[3]
        if entry["id"] in PROGRAM:
            p = dict(PROGRAM[entry["id"]])
            p["checked_at"] = "2026-12-08"
            entry["program"] = p
            entry["readiness_reason"] = program_reason(p)
            entry["source"]["checked_at"] = "2026-12-08"
        if entry["id"] in CONNECTOR:
            entry["connector"] = CONNECTOR[entry["id"]]
            entry["readiness_reason"] = CONN_REASON[entry["id"]]
            entry["source"]["checked_at"] = "2026-12-08"
        if ov and ov[0] == "reference_only":
            entry["readiness_reason"] = ov[2]  # D-48: il motivo della scelta di Valerio vince su quello del canale
        if entry["id"] in ("figma-mcp", "n8n-io/skills", "kajisho5/ffmpeg-skill", "nextlevelbuilder/ui-ux-pro-max-skill", "elevenlabs", "hostinger"):
            e["notes"] = (e["notes"] + " " if e["notes"] else "") + "Connettore confermato da Valerio il 2026-12-08 (D-35)."
        if row:
            entry["notes"] = (e["notes"] + " " if e["notes"] else "") + f"Rischi annotati il {checked}: {row['rischi']}."
        elif e["notes"]:
            entry["notes"] = e["notes"]
        entries.append(entry)
    ids = [x["id"] for x in entries]
    assert len(ids) == len(set(ids)), "id doppi"
    doc = {"schema_version": "0.1", "generated_at": GENERATED_AT,
           "sources": ["docs/PLUTONIO_Progetto_Master_v0.3.md §5, §25", "docs/repository-research.csv (2026-12-07)",
                       "Richiesta di Valerio del 2026-12-08: HKUDS/CLI-Anything", "Richiesta di Valerio del 2026-12-08: social e contenuti per social (6 repository)", "Decisioni D-05, D-35, D-36, D-47 del 2026-12-08"],
           "entries": entries}
    text = json.dumps(doc, ensure_ascii=False, indent=2) + "\n"
    if "--check" in sys.argv:
        same = OUT.exists() and OUT.read_text(encoding="utf-8") == text
        print("uguale" if same else "diverso")
        return 0 if same else 1
    OUT.write_text(text, encoding="utf-8")
    print(f"{len(entries)} voci scritte in {OUT.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
