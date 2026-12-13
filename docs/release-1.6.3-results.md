# Prove della 1.6.3 — Modulo `Video e Audio`

Blueprint `specs/release-1.6.3-blueprint.md` (approvato il 2026-12-13 13:53 UTC, D-65, V-1…V-4 consigliate).

## In cloud (2026-12-13, Linux, Claude Code 2.1.346)

- `cargo test --workspace --exclude plutonio-desktop --no-fail-fast`: **413/413**. Nuove in `t112_video`: T-112 modulo senza guide (plugin con il solo specialista, `validate --strict` vero), T-113 plugin acceso per tutto Claude Code spento prima in ambito utente e poi acceso nel progetto, T-114 variabile `HYPERFRAMES_NO_TELEMETRY` scritta e tolta in `.claude/settings.local.json` (file senza BOM, file illeggibile non toccato) e HyperFrames acceso solo nel progetto con Claude Code vero in profilo separato, T-115 Whisper a richiesta dalla scheda del modulo.
- e2e **61/61** (T-98: peso di Video e Audio, pulsante Whisper, modulo «in arrivo» ora Ricerca e Dati della 1.6.4; T-42 usa Impeccable come esempio di voce da prendere da GitHub, perché HyperFrames ora arriva solo dal modulo).
- Schemi **269/269**; `check_ui_text.py` 0 problemi; `r163_windows.ps1` senza errori di sintassi (pwsh).

## Che cosa è cambiato

- Seed: modulo `video-audio` (plugin `plutonio-mod-video-audio`, specialista `video` senza comandi, **nessun kit**), `per_project` HyperFrames e FFmpeg Skill, `programs` Whisper. Lo schema ammette moduli senza kit.
- Installatore: HyperFrames e FFmpeg Skill in `FOREIGN_PER_PROJECT`; `FOREIGN_PROJECT_ENV` scrive `HYPERFRAMES_NO_TELEMETRY=1` nell'`env` del progetto quando HyperFrames si accende lì e la toglie quando si spegne.
- Moduli: un plugin per progetto già acceso per tutto Claude Code viene **prima spento per tutti**, poi acceso nel progetto (per ogni plugin, non solo per Instagram Agent).
- Base: HyperFrames, FFmpeg Skill, Animation Skills e Whisper con `rollout` 1.6.3; telemetria HyperFrames `opt_out`, FFmpeg Skill `none`.
- Interfaccia: nella scheda del modulo, riga Whisper con «Installa Whisper» (programma della base, comando mostrato prima, un sì).

## Sul PC (da fare, in quest'ordine)

1. `git pull`, `build_windows.ps1`, Plutonio chiuso, `r163_windows.ps1 -Step update`.
2. «Ripara».
3. Nel progetto «Prova moduli»: accendere `Video e Audio` (menu a tendina, Valerio), poi «Accendi hyperframes qui» e «Accendi ffmpeg-skill qui».
4. Da Installati: spegnere per tutti Animation Skills e le due skill Video Lens (V-3).
5. `r163_windows.ps1 -Step after` (T-116).
6. Whisper: solo se Valerio lo vuole, dalla scheda del modulo.

## Sul PC (NZXT, 13 dicembre 2026)

- Build verde (main 572548a), `r163 -Step update` 14/14.
- «Ripara» premuto da Claude; Valerio ha acceso «Video e Audio» in «Prova moduli»; Claude ha premuto «Accendi hyperframes qui» e «Accendi ffmpeg-skill qui» e ha spento per tutti, da Installati, Animation Skills e le due skill Video Lens (V-3).
- **`r163 -Step after` 23/23 al primo giro (T-116 superata, 14:38 UTC)**: HyperFrames e FFmpeg Skill spenti per tutto Claude Code, accesi solo in «Prova moduli», `HYPERFRAMES_NO_TELEMETRY` nel progetto, plugin del modulo con il solo specialista, nessuna voce dei moduli tra gli interventi. Whisper non installato (a richiesta).
