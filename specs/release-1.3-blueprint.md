# Blueprint di Plutonio 1.3.0 — Contatore dello spazio e snellimento

**Versione:** 0.1 · **Data:** 2026-12-12 · **Stato:** APPROVATO da Valerio il 2026-12-12 13:59 UTC (D-59), con le scelte consigliate V-1 e V-2.
**Origine:** passo 2 del piano `nuova-architettura/12-piano-di-implementazione.md` («Passo 2 — Dimagrimento»), approvato il 2026-12-12 (risposta 6). Approvazione 9 del registro `nuova-architettura/approvazioni-valerio.md`: per i plugin di claude.ai Plutonio propone uno per uno e decide Valerio; il contatore usa come riferimento 200.000 token finché Valerio non conferma il modello da 1 milione. Valgono le decisioni D-40 (caso B: un sì per ogni rimozione), D-54, D-55, D-56 e D-58.
**Materiale letto (2026-12-12):** `12-piano-di-implementazione.md` passo 2; `09-memoria-e-contesto.md` §5.3; `04-pacchetto-standard.md` §8 e §15; `05-pacchetto-avanzato.md` §2; `07-sistema-hook.md` §9; il codice di `app/installer/src/existing.rs`, `app/ecosystem/src/health.rs`, `app/core/src/consent.rs` (`entry_gate`); gli esiti della 1.2 su NZXT (`docs/release-1.2-results.md`).

> Questo documento **progetta**: niente di quanto descritto qui è implementato o provato. Gli esiti andranno in `docs/release-1.3-results.md` solo dopo le prove. Sigle: **[Fatto]** = letto alla fonte o nel codice, con la data; **[INF]** = inferenza da verificare; **[Proposta]** = scelta che aspetta il sì.

## 1. Che cosa si ottiene con la 1.3.0

1. **Un contatore dello spazio nella Panoramica.** Plutonio conta, in sola lettura e senza avviare Claude, quanto spazio occupano in Claude Code le descrizioni delle skill accese, gli agenti, gli hook e il testo che Claude carica sempre. Mostra verde, giallo o rosso e da dove viene il peso, plugin per plugin.
2. **Proposte di spegnimento** in un ordine fisso: prima i plugin più pesanti non usati, poi i doppioni, poi le voci diventate Specialistiche o Escluse con la 1.2.0. Per i plugin arrivati da claude.ai Plutonio li mostra soltanto: li spegni tu.
3. **Prima si spegne, poi si toglie.** Spegnere usa `claude plugin disable` ed è reversibile con «Riaccendi» (`claude plugin enable`). Togliere resta il caso B: un sì per voce, con il motivo e le conseguenze. Nella 1.3.0 Plutonio **non propone rimozioni nuove**: si spegne e si misura, e si toglie solo dopo che il registro d'uso (passo 4) avrà detto che cosa usi davvero.
4. **I moduli si vedono.** Le voci Avanzate sono raggruppate per modulo nel contatore e in Quick Setup, ognuna con il suo peso. I plugin di modulo generati arrivano con il passo 6 (1.6.0).
5. **Due correzioni viste sul PC il 12 dicembre:** dopo un aggiornamento la Panoramica rifà subito il controllo rapido, invece di mostrare per un'ora quello della versione precedente; lo script d'aggiornamento conserva solo l'installatore precedente, non tutti.

**Fuori dalla 1.3.0:** nuovo plugin `plutonio` e orchestratore corto (1.4.0), `plutonio-hooks` e registro d'uso H4 (1.5.0), plugin di modulo (1.6.0), canale firmato della base (1.7.0), qualunque rimozione nuova, qualunque modifica diretta a `settings.json` di Claude Code (vedi §9, decisione V-2).

## 2. Fonti verificate il 2026-12-12

| Fatto | Fonte |
|---|---|
| Nell'elenco delle skill `description` + `when_to_use` sono tagliati a 1.536 caratteri per skill (soglia cambiabile con `skillListingMaxDescChars`) | code.claude.com/docs/en/skills, campi del frontmatter e «Skill descriptions are cut short» [Fatto] |
| Lo spazio dell'elenco è l'**1% della finestra di contesto** del modello. Quando lo supera, Claude Code toglie le descrizioni partendo dalle skill che usi meno; i nomi restano tutti | stessa pagina [Fatto] |
| `disable-model-invocation: true` toglie la descrizione dal contesto (la skill si apre solo con `/nome`) | stessa pagina [Fatto] |
| La riga «Skills» di `/context` mostra la dimensione dopo il taglio (da Claude Code 2.1.196); `/doctor` dà una stima e i contributi maggiori; `/skill-doctor` trova le skill non usate | stessa pagina [Fatto] |
| `skillOverrides` con `"name-only"` nelle impostazioni elenca una skill senza descrizione | stessa pagina [Fatto] |
| `claude plugin disable [plugin] [--scope user\|project\|local] [--json]` e `claude plugin enable <plugin> [--scope …] [--json]` | `claude plugin --help`, Claude Code 2.1.346 in cloud [Fatto]; sul PC c'è la 2.1.339, da riverificare con lo script (§8) |
| `claude plugin details <nome>` mostra i componenti di un plugin e il **costo previsto in token** | `claude plugin --help`, 2.1.346 [Fatto]; presenza nella 2.1.339 da verificare sul PC |
| `claude plugin list --json` dà `installPath` e `enabled` | già in uso in `existing.rs` (verificato il 2026-12-08) [Fatto] |

Con 200.000 token l'1% vale 2.000 token, cioè circa 8.000 caratteri [INF: circa 4 caratteri per token]. Da qui le soglie del §3.

## 3. Il contatore [Proposta]

**Come conta.** Legge `claude plugin list --json` (plugin accesi e loro cartella), le skill personali in `~/.claude/skills` (comprese quelle sincronizzate da claude.ai) e gli agenti. Per ogni skill accesa somma `description` + `when_to_use`, tagliati a 1.536 caratteri. Non conta le skill con `disable-model-invocation: true`. Non avvia Claude e non usa l'abbonamento. È lo stesso metodo dell'inventario dell'11 dicembre (706 skill, 246.895 caratteri).

**Righe e soglie** (riferimento 200.000 token, approvazione 9):

| Riga | Verde | Giallo | Rosso |
|---|---|---|---|
| Caratteri delle descrizioni delle skill accese | ≤ 6.400 | 6.401–8.000 (entra tutto, senza margine) | > 8.000 (Claude Code ne toglie qualcuna) |
| Numero di skill accese | ≤ 40 | 41–80 | > 80 |
| Descrizioni degli agenti | ≤ 20.000 caratteri | ≤ 60.000 | > 60.000 |
| Hook all'avvio (`SessionStart`) | ≤ 2 | 3–4 | ≥ 5 |
| Hook a ogni richiesta (`UserPromptSubmit`) | 0 (oggi; dalla 1.5.0 solo H5) | 1 | ≥ 2 |
| Testo sempre caricato (regole senza `paths:`, `CLAUDE.md` personale) | ≤ 4.000 caratteri | ≤ 10.000 | > 10.000 |
| Connettori | tutti rispondono | qualcuno da autorizzare | qualcuno non si avvia |

Le soglie sulle skill vengono dalla regola ufficiale dell'1%. Quelle su agenti, hook e testo sono prudenze da tarare con le prove [INF]. Con il modello da 1 milione le soglie delle descrizioni diventano 32.000 e 40.000 (scelta che fai tu nelle Impostazioni, se un giorno lo confermi).

**Accanto ai colori:** la ripartizione per plugin (nome, numero di skill, caratteri, percentuale), chi l'ha installato (Plutonio, claude.ai, altro), i doppioni (stessa skill in più plugin), il modulo per le voci Avanzate. Se sul PC c'è `claude plugin details`, il contatore confronta i suoi numeri con quelli del costo previsto e scrive la differenza.

**Dove:** una scheda nuova «Spazio in Claude Code» nella Panoramica, che conta nel controllo rapido. Il contatore rosso porta l'area a «Attenzione», non a «Non funzionante»: Claude Code funziona lo stesso, solo che alcune descrizioni non arrivano.

## 4. Proposte di spegnimento [Proposta]

Ordine (come in `09` §5.3):

1. **Plugin pesanti non usati.** Oggi ECC: 328 skill, 41% dei caratteri e 29 hook [Fatto: inventario dell'11 dicembre]. Finché non c'è il registro d'uso (1.5.0), «non usato» si legge dalle conversazioni salvate degli ultimi 30 giorni, come nell'audit dell'11 dicembre, in sola lettura. Il risultato è marcato [INF] nell'app.
2. **Doppioni.** Si spegne la copia che non è nella base; se entrambe sono fuori, quella del plugin più pesante. Esempi di oggi: emil e `skills-main` (20 skill uguali), `agent-skills` e `zizi-skills` (5), `design-system`, `prototype` e `content-strategy` presenti tre volte.
3. **Voci diventate Specialistiche o Escluse con la 1.2.0** e già installate (la 1.2.0 le lascia com'erano): ECC, gstack, CLI-Anything, Agency Agents e le altre del catalogo §5.
4. **Plugin di claude.ai** (small-business, marketing, design, productivity, zizi-skills, skills-main…): Plutonio mostra peso e doppioni e ti dice quali conviene spegnere. **Li spegni tu** in Claude Code o su claude.ai (approvazione 9). Plutonio non li tocca.
5. **Connettori** che non si avviano o mai autorizzati: solo segnalati. Toglierli è caso B e non si propone nella 1.3.0.

**Come si conferma** [Proposta, decisione V-1]: Plutonio mostra l'elenco delle proposte, ognuna con peso, motivo e «che cosa perdi» (le skill che spariscono dall'elenco). Tu scegli con le caselle, poi premi «Spegni i selezionati». Ogni voce spenta ha «Riaccendi». Il registro attività scrive chi, che cosa, quando e il comando usato.

**Che cosa Plutonio non fa:** non spegne nulla da solo, non spegne i plugin di claude.ai, non spegne il plugin `plutonio` né le voci Standard, non scrive in `settings.json` di Claude Code. Usa solo `claude plugin disable/enable` in ambito `user`, cioè dove sono installati.

## 5. Moduli nell'interfaccia [Proposta]

Il campo `module` della base (1.2.0) diventa un gruppo visibile: in Quick Setup e nel contatore le voci Avanzate sono raggruppate nei 7 moduli, con il peso del modulo («Video e audio: 4 voci, circa 3.100 caratteri»). Nella 1.3.0 si spegne e si riaccende **voce per voce**. «Accendi modulo» per tutto Claude Code o per un progetto arriva con il passo 6.

## 6. Correzioni dal PC

1. **Controllo dopo l'aggiornamento.** La Panoramica oggi rifà il controllo rapido solo se l'ultimo ha più di 60 minuti. Il 12 dicembre, dopo l'aggiornamento alla 1.2.1, ha mostrato per un'ora il controllo della 1.2.0. Il controllo salvato porterà la versione di Plutonio: se è diversa da quella in uso, si rifà subito.
2. **Installatori precedenti.** `r12 -Step update` ha copiato in `rollback` tutti gli installatori dalla 0.1.0. Lo script nuovo (`r13`) conserva solo quello della versione installata prima.

## 7. Prove (casi di accettazione T-69…T-75)

| Caso | Che cosa prova | Dove |
|---|---|---|
| T-69 (SK-01) | Il contatore dà gli stessi numeri del conteggio dell'inventario su una cartella di prova con plugin, skill personali, skill con `disable-model-invocation` e descrizioni oltre 1.536 caratteri | cargo, Linux |
| T-70 | Soglie e colori: verde, giallo, rosso su casi limite (6.400, 6.401, 8.000, 8.001); riferimento da 1 milione | cargo |
| T-71 | Proposte: ordine fisso, doppioni riconosciuti, mai proposte per Standard, `plutonio` e plugin di claude.ai (questi solo «da spegnere tu») | cargo |
| T-72 | «Spegni» e «Riaccendi» con Claude Code vero in un profilo separato (`CLAUDE_CONFIG_DIR`): il plugin risulta spento e poi acceso, nient'altro cambia nelle impostazioni | cargo con `claude` vero, Linux; poi sul PC in profilo separato |
| T-73 | Panoramica: scheda «Spazio in Claude Code», colori e ripartizione; caselle e «Spegni i selezionati» | e2e |
| T-74 | Controllo rapido rifatto quando cambia la versione | cargo + e2e |
| T-75 | Sul PC: contatore confrontato con `/context` e con `claude plugin details` (se c'è), in sola lettura; poi lo spegnimento che scegli tu; Claude Code cambia solo per i plugin spenti | `r13_windows.ps1` |

Prove della piattaforma: `cargo test --workspace --exclude plutonio-desktop`, e2e, schemi, `check_ui_text.py`.

## 8. Script per il PC: `execution/scripts/r13_windows.ps1`

- `-Step count`: sola lettura. Versione di Claude Code; presenza di `plugin disable/enable/details`; contatore calcolato dall'esempio Rust sulla cartella vera di Claude Code (senza cambiarla); rapporto `.tmp\r13\count-report.json`. Il confronto con `/context` lo fai tu in Claude Code (ti dico che cosa scrivere) oppure lo leggo con computer use. Non usa l'abbonamento.
- `-Step update`: come `r12` (installatore precedente conservato, impronte di Claude Code, schema 9 invariato, dati conservati).
- `-Step after`: contatore di nuovo; impronte di Claude Code cambiate **solo** in `enabledPlugins` per i plugin che hai scelto di spegnere; registro attività con una riga per ogni spegnimento.

Li lanci tu in PowerShell, ciascuno col tuo sì.

## 9. Decisioni per Valerio prima del codice

- **V-1. Come confermi lo spegnimento** [consigliata: elenco con caselle e un solo «Spegni i selezionati»; ogni voce si riaccende con un clic]. In alternativa, un sì separato per ogni voce. Spegnere è reversibile e non è una rimozione, quindi basta la scelta nell'elenco.
- **V-2. `skillOverrides` «solo nome»** [consigliata: non nella 1.3.0]. È un'impostazione ufficiale di Claude Code che lascia una skill nell'elenco ma senza descrizione: risparmia spazio senza spegnere nulla. Per usarla Plutonio dovrebbe scrivere direttamente in `settings.json`, cosa che oggi non fa (usa solo i comandi `claude plugin`). Si può riparlarne dopo aver misurato.

Non serve decidere di nuovo il riferimento del contatore: resta 200.000 token (approvazione 9).

## 10. Ordine di lavoro

1. 1.3.1: documenti (D-59, FR-048…FR-050, NFR-19, T-69…T-75).
2. 1.3.2: contatore nel core in sola lettura (`app/ecosystem/src/space.rs`), T-69, T-70.
3. 1.3.3: `PluginCommand::Disable/Enable` nell'installatore, T-72 con `claude` vero.
4. 1.3.4: proposte e registro, T-71.
5. 1.3.5: Panoramica, scheda «Spazio in Claude Code», moduli, controllo dopo l'aggiornamento, T-73, T-74.
6. 1.3.6: versione 1.3.0, `r13_windows.ps1`, esiti, PR (unione col tuo sì).
7. Sul PC: `-Step count`, build, `-Step update`, scelta degli spegnimenti nell'app, `-Step after` (T-75).

## 11. Rischi

- **Spegnere qualcosa che usavi senza saperlo.** Il registro d'uso arriva solo con la 1.5.0: per questo si spegne e non si toglie, e ogni voce ha «Riaccendi».
- **Il verde può restare irraggiungibile** se tieni accesi molti plugin di claude.ai: il contatore lo dice chiaramente e la scelta resta tua.
- **Il conto è una stima** (caratteri, non token; ordine dei tagli deciso da Claude Code). Per questo c'è il confronto con `/context` sul PC.
- **`claude plugin details` o `disable` potrebbero mancare nella 2.1.339** del PC: `-Step count` lo dice prima di tutto. Senza `disable` non si spegne nulla e si propone di aggiornare Claude Code (col tuo sì).

## 12. Ritorno indietro

`claude plugin enable` per ciò che è stato spento (anche dal pulsante «Riaccendi»); reinstallare la 1.2.1, che resta in `.tmp\r13\rollback`. Nessun dato cambia schema (resta il 9) [Proposta: nessuna migrazione; se servisse una tabella per gli spegnimenti, va nella migrazione 0010 con copia di sicurezza prima].
