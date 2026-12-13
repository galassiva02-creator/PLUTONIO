# Blueprint di Plutonio 1.9.0 — Plutonio in ogni progetto (anche nei progetti di claude.ai)

**Versione:** 0.2 · **Data:** 2026-12-13 · **Stato:** SCELTA di Valerio il 2026-12-13 17:25 UTC: **solo la Strada A** (thread sul computer). La Strada B resta descritta qui sotto solo come riferimento, **non si fa**.
**Origine:** richiesta di Valerio del 13 dicembre 2026, 17:20 UTC: «voglio che Plutonio funzioni in qualsiasi progetto […] anche su progetti preesistenti nella sezione Code […] e non con una nuova chat».
Valgono D-34 (scrittura solo sul repository privato dell'ecosistema, token a grana fine solo per quello), D-40 e D-54 (consenso permanente solo per le voci nominate della base), D-56 (nessun hook senza registro), H6–H11 spenti fino alla Misura. Non tocca il restyling grafico, che è la 1.8.0 (altro thread, prove T-132…T-139): questa è la versione successiva.

> Sigle: **[Fatto]** = letto alla fonte o provato, con la data; **[INF]** = inferenza; **[Proposta]** = scelta che aspetta il sì.

## 0. Perché oggi Plutonio non lavora in questo progetto

- Plutonio installa tutto **nel Claude Code di NZXT**: plugin `plutonio` (orchestratore e agenti, solo testo) e `plutonio-hooks` in ambito user, regola `~/.claude/rules/plutonio.md`, hook `plutonio-hook.exe`, connettore locale `plutonio-brain`, moduli accesi per progetto con `--scope local` [Fatto, codice `app/ecosystem/src/bridge.rs`, 2026-12-13].
- Un progetto di claude.ai (come «PLUTONIO») fa lavorare il coordinatore e i thread **in container nel cloud**, non sul PC. Quei container partono da zero: non leggono `~/.claude` di NZXT, quindi né plugin, né regola, né hook, né Second Brain [Fatto, doc «Projects», sezione *How a project is organized*: «Cloud threads don't pick up anything from the Claude Code setup on your own machine», letta il 2026-12-13].
- Il **collegamento alla cartella** `K:\Claude AI\plutonio` dà al thread nel cloud solo la lettura e la scrittura dei file: non avvia il Claude Code del PC, quindi non carica Plutonio [Fatto, stesso documento: il thread «sul tuo computer» è un'altra cosa, vedi §2].

## 1. Che cosa si ottiene

Due strade che si sommano.

**Strada A — thread sul tuo computer (subito, senza codice).** In qualsiasi progetto, anche già esistente, un thread può girare **su NZXT** invece che nel cloud. Quel thread è una sessione del Claude Code di NZXT nella cartella del progetto, collegata con Remote Control: usa **tutto Plutonio** (orchestratore, agenti, regola, hook, moduli accesi per quel progetto, Second Brain).
- Come si chiede: nel progetto, menu **+** → **Work locally** (o «Lavora in una cartella locale» nell'app desktop), oppure scrivendo «fallo sul mio computer».
- Su NZXT è già pronto: le cartelle `plutonio`, `AGTech.it`, `OSM`, `app dieta giulia`, `FloraHub` risultano già servite da Remote Control [Fatto, elenco dei dispositivi del progetto, 2026-12-13 17:25 UTC]. Serve Claude Code 2.1.302 o più recente [Fatto, doc].
- Limiti: funziona solo con NZXT acceso e l'app desktop aperta; il coordinatore del progetto resta nel cloud (sceglie e riassume, non usa Plutonio); il thread locale parte con le istruzioni del progetto ma **senza** la memoria del progetto [Fatto, doc «Run a thread on your own computer»].
- Da fare in Plutonio (piccolo, [Proposta]): una riga nella Panoramica «Thread dei progetti sul PC: pronto / manca» (versione di Claude Code e Remote Control acceso, in sola lettura) e un capitolo nella guida.

**Strada B — «Plutonio Cloud» (versione 1.9.0, con codice).** Una copia del plugin `plutonio` adatta al cloud, collegata **al tuo account claude.ai**: da lì arriva da sola in **ogni** sessione e thread nel cloud, in tutti i progetti, anche quelli senza repository e quelli già esistenti (dal thread successivo).
1. Plutonio genera `plutonio` in edizione cloud: solo testo (orchestratore, tabelle per settore, agenti, la regola corta dentro l'orchestratore), con le skill precaricate scelte fra quelle che il cloud ha davvero (quelle del tuo account claude.ai), senza percorsi del PC, senza Second Brain, senza hook.
2. La pubblica, firmata, in una cartella `cloud/` del repository privato dell'ecosistema (`plutonio-ecosistema`), come marketplace `plutonio-cloud` [Proposta V-1].
3. Tu lo aggiungi **una volta** su claude.ai: Personalizza → Plugin → Aggiungi → dal repository GitHub (o, se il repository privato non viene accettato, «Carica plugin» con lo zip che prepara Plutonio).
4. Su NZXT non cambia nulla: quando un plugin dell'account ha lo stesso nome di uno installato sul PC, Claude Code usa quello del PC e segna la copia dell'account come «non caricata» [Fatto, doc «Plugin loading», *Name conflicts* punto 5]. Plutonio lo controlla e lo mostra nella Panoramica.

**Che cosa resta solo sul PC (Strada A):** hook H1–H5 (sono un programma Windows; e nei thread cloud dei progetti gli hook del repository non partono [Fatto, doc «Projects», tabella *What threads pick up*]), Second Brain (connettore locale), moduli accesi per progetto, RTK, regole di permesso.

**Fuori:** hook in cloud, Second Brain raggiungibile dal cloud, moduli in cloud (eventuale 1.9.x dopo la Misura); nessun componente nuovo nella base; nessuna prova con l'abbonamento.

## 2. Fonti verificate (13 dicembre 2026)

| Fatto | Fonte |
|---|---|
| I thread cloud dei progetti non prendono nulla dal Claude Code del PC; caricano `CLAUDE.md`, `.claude/rules/`, skill/agenti/comandi del repository, ma **non** hook, permessi, `env` e `.mcp.json` del repository | https://code.claude.com/docs/en/claude-projects.md (*How a project is organized*, *What threads pick up from your repositories*) |
| Un thread può girare sul proprio computer via Remote Control e usa file, strumenti, connettori, **impostazioni di Claude Code con hook e permessi** di quel PC; parte con le istruzioni del progetto ma non con la memoria; menu **+** → *Work locally*; serve 2.1.302+ | stesso documento, *Run a thread on your own computer* |
| Remote Control: la sessione gira in locale con «MCP servers, tools, and project configuration» | https://code.claude.com/docs/en/remote-control.md |
| I plugin attivati sull'account claude.ai (Personalizza → Plugin) arrivano come `<nome>@synced` nelle sessioni cloud e nei thread dei progetti, e anche nel terminale | https://code.claude.com/docs/en/plugins/loading.md (*Plugins synced from claude.ai*); doc «Projects», *Get skills, plugins…* |
| Stesso nome: vince il plugin installato sul PC, la copia dell'account risulta «non caricata» | plugins/loading.md, *Name conflicts* |
| Su claude.ai si aggiunge un marketplace da repository GitHub, o si carica uno zip (fino a 200 MB); agenti e hook si caricano in Claude Code | https://claude.com/docs/plugins/platform-support.md (copia del 2026-10-23) |
| Le sessioni cloud non registrano i marketplace dichiarati in `.claude/settings.json` del repository | plugins/loading.md e https://code.claude.com/docs/en/cloud-environments.md (*What carries over*) |
| In questo thread cloud sono già attivi i plugin del tuo account (skills-main, zizi-skills, marketing, design…): la sincronizzazione funziona davvero | elenco delle skill di questa sessione, 2026-12-13 [Fatto] |
| Repository privato accettato da claude.ai come marketplace | **unknown** — si prova al passo B3; altrimenti zip |
| Hook di un plugin dell'account nei thread cloud | **unknown** — non serve in 1.9.0 (nessun hook in cloud) |

## 3. Come funziona, in breve (Strada B)

- Nuovo generatore `bridge::render_cloud` accanto a `render`: stessi dati (`routing.json`, agenti), skill precaricate solo fra quelle dell'elenco «cloud» (lette dalla sezione Plugin di claude.ai che Plutonio già conosce come `@synced`), regola corta incorporata nella skill `orchestratore`, nessun riferimento a `plutonio-brain`, a percorsi Windows o a programmi locali. `allowed_path` uguale a oggi (solo `.md` e `plugin.json`).
- Pubblicazione con lo stesso canale dell'ecosistema (API dei contenuti di GitHub, token D-34): `cloud/.claude-plugin/marketplace.json` + `cloud/plutonio/…`, con firma come gli altri file dell'ecosistema.
- Panoramica: riga «Plutonio Cloud»: pubblicato (versione e data) / sul PC vince la copia locale / da aggiungere su claude.ai (con il link alla pagina).
- Ogni volta che la base o `routing.json` cambiano, Plutonio rigenera e ripubblica (non distruttivo, D-40).

## 4. Rischi

- **Due orchestratori diversi** (PC e cloud) che divergono: stessa fonte `routing.json`, versione scritta in entrambi, controllo nella Panoramica.
- **Privacy:** il plugin cloud contiene solo testo di Plutonio e nomi di skill; mai memoria, lezioni del Second Brain, percorsi, token. Prova automatica (T-142).
- **Sicurezza ridotta in cloud** (niente hook): il container è isolato e i thread chiedono il sì per le azioni delicate; nessun connettore o programma aggiunto dal plugin cloud.
- **Repository privato non accettato da claude.ai:** si passa allo zip caricato a mano (aggiornamento non automatico: Plutonio avvisa quando lo zip è vecchio).
- Strada A: thread fermo se NZXT dorme; si consiglia «Tieni sveglio il computer per Remote Control» nell'app desktop.

## 5. Prove

- **T-140** (A): in questo progetto un thread «sul mio computer» in `K:\Claude AI\plutonio` esegue `claude plugin list` e trova `plutonio`, `plutonio-hooks` e la regola; la Panoramica dice «pronto». Sola lettura, nessun abbonamento extra.
- **T-141** (B): il plugin cloud generato contiene solo file ammessi, nessun percorso `K:\`/`C:\`, nessun `plutonio-brain`, nessuna skill assente dall'elenco cloud.
- **T-142** (B): controllo di riservatezza: nessun token, email, testo del Second Brain nei file pubblicati.
- **T-143** (B, su NZXT): con il plugin aggiunto all'account, `claude plugin list` mostra `plutonio` del PC attivo e `plutonio@synced` non caricato.
- **T-144** (B, nel cloud): un thread nuovo di questo progetto vede la skill `plutonio:orchestratore` e gli agenti; un progetto senza repository idem.
- Regressione: `cargo test --workspace --exclude plutonio-desktop`, e2e, schemi, `check_ui_text.py`.

## 6. Scelte da approvare

- **Strade:** A subito e B come 1.9.0 [Proposta, consigliata]; oppure solo A; oppure solo B.
- **V-1:** plugin cloud pubblicato nel repository privato `plutonio-ecosistema` (cartella `cloud/`) con il token già in uso, e aggiunto da te una volta su claude.ai [Proposta].
- **V-2:** in 1.9.0 niente Second Brain né moduli in cloud: per quelli si usa il thread sul PC [Proposta].

## 7. Ordine del lavoro

1. A: T-140 in un thread sul PC (col tuo sì sulla scheda di Remote Control); riga nella Panoramica e capitolo della guida.
2. B: generatore cloud, pubblicazione, Panoramica, prove T-141/T-142 in cloud; PR.
3. Su NZXT: `build_windows.ps1`, `r19_windows.ps1 -Step update`, «Pubblica Plutonio Cloud»; tu aggiungi il marketplace su claude.ai; T-143 e T-144.
4. Vale-Lab: nulla da fare per B (arriva dall'account); A quando Plutonio 1.7 è installato lì.

## 8. Come si torna indietro

- A: basta non scegliere «Work locally»; per spegnere, l'interruttore Remote Control nell'app desktop.
- B: su claude.ai si spegne o si toglie il plugin `plutonio` dall'account; Plutonio smette di pubblicare con un pulsante; sul PC non cambia nulla.
