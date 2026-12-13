# Blueprint di Plutonio 1.6.3 — Modulo `Video e Audio`

**Versione:** 1.0 · **Data:** 2026-12-13 · **Stato:** APPROVATO da Valerio il 2026-12-13 13:53 UTC (D-65), con le scelte consigliate V-1…V-4.
**Origine:** passo 6 del piano `nuova-architettura/12-piano-di-implementazione.md` («poi 1.6.x per modulo»); blueprint 1.6.0 §1 (Video e Audio nella 1.6.3, D-62). Valgono la risposta 14 del registro `approvazioni-valerio.md` (moduli come plugin generati), D-40 casi A e B, D-54 (consenso solo per componenti nominati, al commit fissato), D-59 (si spegne solo ciò che sceglie Valerio), la scelta del 2026-12-12 16:34 UTC (H6–H11 spenti fino alla Misura).
**Materiale letto (2026-12-13):** `05-pacchetto-avanzato.md` §2.4 e §4 (Video); esiti della 1.6.2 (`docs/release-1.6.2-results.md`, compreso l'elenco dei plugin di NZXT del 13 dicembre 02:30 UTC); i tre repository clonati in sola lettura (nessun file eseguito).

> Questo documento **progetta**. Sigle: **[Fatto]** = letto alla fonte o provato, con la data; **[INF]** = inferenza; **[Proposta]** = scelta che aspetta il sì.

## 0. Lezione della 1.6.2

Instagram Agent e Marketing Skills erano **già installati e accesi dappertutto** dalla 1.0, e il blueprint non lo sapeva. Questa volta si parte dall'elenco vero di NZXT: **HyperFrames, FFmpeg Skill e Animation Skills sono già installati e accesi in tutti i progetti**, e così due skill di Video Lens (`plutonio-video-lens-gallery`, `plutonio-video-lens-recs`) che il documento 05 mette tra quelle a richiesta [Fatto, `after-plugin-list.json` del 13 dicembre]. La 1.6.3 quindi **non installa quasi nulla**: sposta questi pezzi dentro il modulo, accesi solo dove servono.

## 1. Che cosa si ottiene

1. **Modulo `Video e Audio`** (video fatti in HTML, tagli e conversioni, sottotitoli, voce): uno specialista `video` che prepara la composizione e il piano dei passi, e i due motori già presenti, **HyperFrames** (video da HTML) e **FFmpeg Skill** (41 operazioni locali su video e audio), accesi **solo nei progetti video** [Proposta V-1].
2. **Meno peso in tutti gli altri progetti:** HyperFrames (9 skill), FFmpeg Skill, Animation Skills (11 skill) e le due di Video Lens smettono di occupare l'elenco delle skill dove non servono [Proposta V-1, V-3].
3. **Niente dati inviati da HyperFrames** [Proposta V-2]: il suo programma manda di serie statistiche d'uso anonime a PostHog; nei progetti dove il modulo è acceso Plutonio le spegne.
4. **Trascrizione locale con Whisper solo quando serve** [Proposta V-4]: un pulsante nella scheda del modulo, non un'installazione automatica (scarica alcuni GB).

**Fuori:** Ricerca e Dati (1.6.4); Remotion, video-use, OpenFilm, Higgsfield restano nel catalogo a richiesta (documento 05 §4); gli hook H6–H11 restano spenti; nessun aggiornamento di versione dei plugin già installati.

## 2. Fonti verificate

| Fatto | Fonte |
|---|---|
| `heygen-com/hyperframes` all'ultimo commit `2d7ee50` (2026-12-13), plugin 0.10.41, **Apache-2.0**; su NZXT c'è la 0.10.21 (base `7601485`) | clone, 2026-12-13 [Fatto] |
| HyperFrames: 9 skill; la principale (`hyperframes`), `media-use` e `remotion-to-hyperframes` contengono programmi; le skill fanno avviare `npx hyperframes` | clone, 2026-12-13 [Fatto] |
| Il programma `hyperframes` ha **statistiche d'uso attive di serie** verso `https://us.i.posthog.com`; si spengono con `HYPERFRAMES_NO_TELEMETRY` o `DO_NOT_TRACK` nell'ambiente, o con `hyperframes telemetry disable` | `packages/cli/src/telemetry/{transport,policy,config}.ts`, 2026-12-13 [Fatto] |
| `kajisho5/ffmpeg-skill` all'ultimo commit `041d3f3` (2026-12-12), 4.40.16, **MIT**; su NZXT c'è la 4.40.11. Nessuna statistica d'uso, nessuna rete propria; la trascrizione usa un motore installato a parte (Whisper o simili) | `PRIVACY.md`, `.claude-plugin/plugin.json`, 2026-12-13 [Fatto] |
| `artemnovitckii/claude-animation-skills` al commit `53f914f` (2026-12-06), 1.1.0, MIT: 11 skill con programmi; il suo kit (HyperFrames, three.js, Playwright) si prepara con `install.sh` / `kit/setup.sh` in **bash**, mai eseguiti su NZXT | clone, 2026-12-13 [Fatto] → su Windows probabilmente non funziona [INF] |
| Whisper è già una voce della base (programma `openai-whisper` 20250625 con `uv`, MIT); FFmpeg 9.1 con WinGet; ElevenLabs già collegato come connettore (accesso fatto l'8 dicembre) | `ecosystem-base.json`, memoria del progetto [Fatto] |

## 3. Che cosa entra nel modulo

### 3.1 `Video e Audio` — plugin `plutonio-mod-video-audio`

| Parte | Contenuto | Note |
|---|---|---|
| Specialista `video` | prepara la composizione HTML, il copione, i sottotitoli e l'elenco dei passi; strumenti Read, Glob, Grep, Write, WebFetch (**niente comandi**) | i comandi (`npx hyperframes`, FFmpeg) li lancia la sessione principale, con i permessi di sempre |
| Kit | **nessuna guida riconfezionata**: le skill utili di HyperFrames e FFmpeg Skill hanno programmi e arrivano col loro plugin; copiarne il testo farebbe un doppione | [INF] il generatore deve accettare un modulo senza testi |
| Per progetto | `hyperframes`, `ffmpeg-skill` | interruttori nella scheda Moduli, come Impeccable |
| Connettore | ElevenLabs resta com'è (già in ambito utente); lo specialista chiede prima di ogni uso che spende crediti | nessun cambio |
| Programma a richiesta | Whisper (se V-4 sì) | pulsante «Installa Whisper» |
| Hook di Plutonio | H7 resta **spento** fino alla Misura | come deciso il 12 dicembre |

### 3.2 Plugin già accesi dappertutto

Correzione già unita con la PR 21: quando si accende in un progetto un plugin che è acceso per tutto Claude Code, Plutonio lo **spegne prima per tutti** e poi lo accende nel progetto. Nella 1.6.3 vale per tutti i plugin `per_project` del modulo (oggi solo per quelli installati da Plutonio). Per HyperFrames e FFmpeg Skill succede al primo «Accendi … qui».

### 3.3 Statistiche di HyperFrames (V-2)

Quando Plutonio accende HyperFrames in un progetto, aggiunge in `<progetto>/.claude/settings.local.json` la voce `env.HYPERFRAMES_NO_TELEMETRY = "1"` (Claude Code la passa ai comandi che lancia), dopo la copia di sicurezza del file; allo spegnimento la toglie. [INF: da provare in cloud con Claude Code vero che la variabile arrivi ai comandi.] Non cambia nulla fuori dal progetto.

## 4. Come funziona

- Stesso meccanismo delle 1.6.0–1.6.2: plugin di modulo generato, accensione per tutto Claude Code o per progetto, copia di `settings.local.json`, registro.
- `hyperframes` e `ffmpeg-skill` entrano nell'elenco fisso dei plugin altrui accendibili per progetto.
- Le voci della base HyperFrames, FFmpeg Skill, Animation Skills, Whisper prendono `rollout: "1.6.3"` e il blocco `module`: «Ripara» non le reinstalla né le riaccende.
- **Tabella del settore** `video-audio-social`: «se è disponibile `plutonio-mod-video-audio:video`, affidagli la preparazione di video, sottotitoli e voce; i comandi di resa li lanci tu dopo il suo piano».

## 5. Spazio

Lo specialista aggiunge un agente (≈ 400 caratteri [INF]). Spegnere per tutti HyperFrames, FFmpeg Skill, Animation Skills e le due di Video Lens toglie circa 23 descrizioni da ogni progetto che non fa video [Fatto: 9 + 1 + 11 + 2 skill; caratteri da misurare con il contatore in `r163 -Step after`].

## 6. Rischi

- HyperFrames spinge verso servizi HeyGen facoltativi a pagamento: lo specialista non li propone come necessari.
- La resa di HyperFrames scarica Chrome/Chromium e usa Node 22+ (presente su NZXT [INF: da controllare in `r163`]).
- Clonare una voce con ElevenLabs ha implicazioni legali: lo specialista usa solo voci di libreria o la tua, mai quella di altri.
- Whisper occupa alcuni GB (PyTorch e modelli): per questo solo a richiesta.

## 7. Prove

| Caso | Che cosa | Dove |
|---|---|---|
| T-112 | Modulo senza guide: plugin con il solo specialista, `validate --strict`, niente programmi copiati | cloud, Claude Code vero |
| T-113 | Plugin altrui acceso per tutti: accenderlo nel progetto lo spegne prima per tutti, poi lo accende lì; spento fuori | cloud, profilo separato |
| T-114 | `HYPERFRAMES_NO_TELEMETRY` scritto in `settings.local.json` all'accensione (con copia), tolto allo spegnimento, visto dai comandi lanciati da Claude Code | cloud, Claude Code vero |
| T-115 | Pulsante Whisper (se V-4 sì): usa l'installatore dei programmi già provato, versione fissata | cloud, `uv` vero in cartella temporanea |
| T-116 | Sul PC: Video acceso nel progetto di prova con HyperFrames e FFmpeg Skill, spenti fuori; Animation Skills e Video Lens spenti (se V-3 sì); Standard invariato | `r163 -Step after` |

Nessuna prova usa l'abbonamento né rende un video.

## 8. Scelte da approvare

- **V-1. HyperFrames e FFmpeg Skill solo nei progetti video** [consigliata: sì]. Oggi sono accesi dappertutto. Restano installati; si accendono dalla scheda Moduli dove li vuoi.
- **V-2. Spegnere le statistiche d'uso di HyperFrames nei progetti dove è acceso** [consigliata: sì]. Non cambia nulla nel funzionamento.
- **V-3. Spegnere per tutti Animation Skills e le due skill di Video Lens** [consigliata: sì]. Animation Skills chiede una preparazione in bash mai fatta su Windows, quindi probabilmente oggi non funziona; Video Lens è tra le voci a richiesta. Restano installati e si riaccendono da Installati.
- **V-4. Whisper solo a richiesta** [consigliata: sì, con un pulsante]. Alternativa: installarlo subito con «Ripara» (alcuni GB).

## 9. Ordine del lavoro

1. Documenti (D-65, FR-070…072, NFR-25, T-112…T-116). 2. Seed del modulo e modulo senza guide. 3. Plugin altrui per progetto e spegnimento per tutti generale. 4. Variabile di HyperFrames. 5. Pulsante Whisper. 6. Versione 1.6.3, `r163_windows.ps1 -Step update|after`, PR (unione col tuo sì). 7. Sul PC: build, update, «Ripara», Video acceso nel progetto di prova, spegnimenti di V-3, after.

## 10. Come si torna indietro

«Spegni» nella scheda Moduli (stesso ambito); «Riattiva» in Installati per quanto spento per tutti; copie di `settings.local.json`; reinstallare la 1.6.2 (conservata in `.tmp\r163\rollback`). Nessuna migrazione del database.
