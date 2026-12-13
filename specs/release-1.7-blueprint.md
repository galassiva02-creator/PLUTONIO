# Blueprint di Plutonio 1.7.0 — Più computer, base aggiornabile, pulizia in blocco, guida

**Versione:** 1.0 · **Data:** 2026-12-13 · **Stato:** APPROVATO da Valerio il 2026-12-13 15:22 UTC (D-67), con le scelte consigliate V-1 e V-2.
**Origine:** passo 7 del piano `nuova-architettura/12-piano-di-implementazione.md`; registro `approvazioni-valerio.md` risposta 3 (Vale-Lab rimandato: «si sistemerà con Plutonio stesso, aggiungendo la funzione per eliminare tutte le skill e i componenti che non servono») e ordine 1.4 → 1.5 → 1.6 → 1.7 → Misura (12 dicembre 16:34 UTC). Scelta di Valerio del 13 dicembre 15:20 UTC: **prima tutto su NZXT, Vale-Lab come ultimo passo**.
Valgono D-34 (ecosistema su repository GitHub privato, token a grana fine solo per quel repository, DPAPI, un file firmato per PC), D-40 e D-54 (consenso permanente solo per le voci nominate della base), D-56 (nessun hook o programma senza registro), D-59 (si spegne o si toglie solo ciò che sceglie Valerio), D-62 (moduli solo dalla scheda Moduli), H6–H11 spenti fino alla Misura.
**Materiale letto (2026-12-13):** codice `app/multipc` (ecosistema, allineamento, firme), `app/dist/src/base_manifest.rs` (formato firmato della 1.2.0, T-67), `app/ecosystem/src/space.rs` (contatore e spegnimento della 1.3.0), `execution/scripts/package_windows.ps1`; schermata «Computer collegati» di Plutonio su NZXT (13 dicembre 15:25 UTC); note su Vale-Lab del 9 dicembre.

> Sigle: **[Fatto]** = letto alla fonte o provato, con la data; **[INF]** = inferenza; **[Proposta]** = scelta che aspetta il sì.

## 0. Da dove si parte

- **NZXT non fa ancora parte di un ecosistema**: la scheda «Computer collegati» è vuota, nessun repository e nessuna chiave salvati [Fatto, schermata del 13 dicembre].
- La **base** (`ecosystem-base.json`, 130 voci) e i **moduli** (`modules.json`) sono dentro il programma: per cambiarli oggi serve una versione nuova dell'app [Fatto]. Il formato firmato della base esiste dalla 1.2.0 (`base-manifest.json`, firma Ed25519 con dominio proprio), ma nessuno lo scarica né lo usa ancora [Fatto].
- Il contatore della 1.3.0 propone cosa **spegnere**; togliere (disinstallare) si fa una voce alla volta dalla tabella Installati [Fatto].
- **Vale-Lab** ha Plutonio 1.0.3 o 1.0.4 (9 dicembre), installato **prima** dell'incidente del 12 dicembre e della messa in sicurezza: può avere gli stessi campioni pericolosi trovati su NZXT [INF]. Non ha Rust né il repository: l'app si costruisce su NZXT e si copia [Fatto].

## 1. Che cosa si ottiene

Su NZXT (provato prima di toccare Vale-Lab):

1. **Pulizia in blocco** (la funzione che hai chiesto per Vale-Lab). Nella scheda «Spazio in Claude Code» ogni plugin e skill fuori dalla base ha una casella; «Togli quelli scelti» mostra un solo riepilogo (quali, perché, che cosa si perde) e li toglie tutti con **un solo sì**. I plugin si disinstallano con `claude plugin uninstall`, le skill sciolte si **spostano** in una cartella di copia (mai cancellate); «Rimetti com'era» per ognuna. Mai toccati: Plutonio, la base Standard, i moduli, i plugin di claude.ai (`@synced`, si spengono solo su claude.ai).
2. **Base aggiornabile senza nuova versione dell'app.** «Aggiorna la base» legge `ecosystem-base.json` e `modules.json` dalla cartella del repository sul PC (quella che aggiorni con `git pull`), controlla schema e commit fissati, mostra «N voci cambiate» con il dettaglio, la **firma con la chiave di NZXT** e la usa al posto di quella interna; la base precedente resta conservata e «Rimetti la base di prima» la ripristina. Le voci nuove seguono le regole di sempre (S-08, `rollout`, D-40: non distruttivo in automatico; ciò che è nuovo fuori dalla base o che toglie chiede il sì). **Mai** basi prese da hook, componenti o pagine web.
3. **Inventario** nella Panoramica: hook, connettori, plugin e regole di permesso di Claude Code in un'unica pagina con la data e un'impronta corta, da confrontare fra i due PC.
4. **Ecosistema pronto**: NZXT crea l'ecosistema sul repository privato e pubblica, firmati, la base in uso, le esclusioni dello Standard, i moduli accesi «per tutto Claude Code» e l'inventario.
5. **Guida e tutorial** rifatti dopo le prove: una scheda per componente (che cos'è, quando serve, come si richiama, comprese le skill di Matt Pocock che si usano solo a chiamata) e un tutorial in 12 passi per chi non programma; PDF rigenerato e messo nel pacchetto di installazione.
6. Le due correzioni già fatte dopo la 1.6.4 (Panoramica che contava le voci dei moduli, scritta dei pulsanti Exa e Firecrawl).

Ultimo passo, su Vale-Lab (quando ci sei davanti):

7. **Controllo in sola lettura** come quello fatto su NZXT il 12 dicembre (campioni pericolosi, plugin, hook, connettori). Se trova i campioni, si mettono in quarantena come su NZXT, col tuo sì.
8. Installazione della 1.7.0 dal pacchetto preparato su NZXT, primo avvio guidato, «Collegati a un ecosistema esistente», «Allinea»: stessa base e stesse scelte; `plutonio`, `plutonio-hooks` e la regola si **rigenerano sul posto** (i percorsi cambiano da un PC all'altro).
9. **Pulizia in blocco** di ciò che non serve su Vale-Lab, scelto da te nell'elenco.
10. Inventario uguale fra i due PC (prima prova vera di T-36).

Restano **locali**, mai condivisi: memoria di Claude Code, registri degli hook H3 e H4, accessi ai connettori, cartelle dei progetti e moduli accesi per progetto [Proposta V-2], token e chiavi.

**Fuori:** la Misura (dopo la 1.7.0, come deciso); H6–H11 restano spenti; nessun nuovo componente nella base.

## 2. Fonti verificate

| Fatto | Fonte |
|---|---|
| L'ecosistema usa l'API dei contenuti di GitHub su un repository privato, con un token a grana fine limitato a quel repository (Contents lettura e scrittura), protetto con DPAPI; un file firmato Ed25519 per PC | D-34; `app/multipc/src/remote.rs`, `token.rs`, `signed.rs` [Fatto, 13 dicembre] |
| Le modifiche condivise oggi: `component.excluded`, `component.included`, `component.approved`, `component.wanted` | `app/multipc` (`record_change`, prove `p9_02`, `p9_03`) [Fatto] |
| Formato della base firmata: `base-manifest.json` con impronta SHA-256 e dimensione di ogni file, dominio `PLUTONIO-BASE-v1`, firma della chiave delle raccolte | `app/dist/src/base_manifest.rs`, T-67 [Fatto] |
| `claude plugin uninstall` e `claude plugin disable` | usati da Plutonio dalla 1.3.0 (Claude Code 2.1.346) [Fatto] |
| Il pacchetto per un altro PC (installatore, guida, LEGGIMI) si prepara con `package_windows.ps1`, senza rete e senza copiare dati o chiavi | script [Fatto] |

Da verificare alla prima tappa: comportamento di `claude plugin uninstall` su un plugin `@synced` (atteso: rifiutato, quindi escluso dall'elenco) [INF].

## 3. Come funziona, in breve

### 3.1 Pulizia in blocco
- Elenco = tutto ciò che il contatore vede **fuori** dalla base Standard e dai moduli, con peso, ultimo uso (se noto) e motivo della proposta.
- Un solo riepilogo, un solo sì (D-40 caso B, «quale, perché, conseguenze»), poi le rimozioni una dopo l'altra con il resoconto; un errore su una voce non ferma le altre.
- Copia di sicurezza prima di ogni scrittura (`settings.json`, `installed_plugins.json`, cartelle di skill spostate in `data/removed/<data>/`).

### 3.2 Base aggiornabile
- Fonte: **solo** una cartella che scegli (di norma `K:\Claude AI\plutonio\app`) oppure, sugli altri PC, l'ecosistema, e solo se la base è firmata da un PC membro accettato.
- Controlli: schema valido, ogni voce installabile con commit intero e licenza nota (S-08), nessun indirizzo di connettore fuori dagli elenchi fissi dell'installatore, versione dello schema compatibile con l'app.
- La base in uso diventa `data/base/ecosystem-base.json` + `modules.json` + `base-manifest.json`; la base interna resta come riserva.

### 3.3 Allineamento
- Modifiche nuove condivise: `base.published` (manifesto firmato + file), `module.user` (modulo acceso o spento per tutto Claude Code), `inventory.published` (riepilogo dell'inventario: nomi e impronta, nessun valore di configurazione).
- Su un PC che riceve: anteprima «che cosa cambierebbe», poi «Allinea» con un solo avvio per ciò che è già nella base (D-40); ciò che toglie chiede il sì.

## 4. Rischi

- **Un canale di aggiornamento in più**: si accetta solo una base firmata da un PC membro, con tutti i controlli della §3.2; nessun download automatico; ogni cambio finisce nel registro.
- **Token di scrittura sul repository dell'ecosistema**: già deciso (D-34); vale solo per quel repository e non esce dal PC.
- **Vale-Lab mai controllato dopo l'incidente**: il controllo in sola lettura viene **prima** di ogni installazione.
- **Pulizia in blocco**: è una rimozione (serve il tuo sì, una volta per elenco); tutto si rimette com'era.

## 5. Prove

| Caso | Che cosa | Dove |
|---|---|---|
| T-122 | Pulizia in blocco: elenco senza Standard, moduli, Plutonio e `@synced`; un solo sì; plugin tolti e skill spostate; «Rimetti com'era» per ognuna | cloud, Claude Code vero in profilo separato |
| T-123 | Base dalla cartella: firma, «N voci cambiate», base in uso sostituita, base precedente ripristinabile | cloud |
| T-124 | Base rifiutata se: firma sbagliata, file cambiato, voce senza commit intero, indirizzo di connettore non ammesso, schema più nuovo dell'app | cloud |
| T-125 | Ecosistema: base, moduli «per tutto Claude Code» e inventario pubblicati firmati; un secondo PC finto li riceve e «Allinea» rigenera `plutonio`, `plutonio-hooks` e la regola con i suoi percorsi | cloud, GitHub finto |
| T-126 | Inventario: hook, connettori, plugin, regole di permesso; stessa impronta su due profili uguali, diversa se cambia una voce | cloud |
| T-127 | Interfaccia: caselle e riepilogo della pulizia, «Aggiorna la base», «Inventario» | e2e |
| T-128 | NZXT: aggiornamento, base presa dalla cartella e firmata, ecosistema creato, inventario, nessun cambio inatteso in Claude Code | `r17 -Step after` |
| T-129 | Vale-Lab: controllo in sola lettura prima di installare | `r17 -Step check` su Vale-Lab |
| T-36 / T-130 | Vale-Lab collegato e allineato; inventario uguale a NZXT (salvo ciò che resta locale); pulizia in blocco fatta | `r17 -Step after` su Vale-Lab |

Nessuna prova usa l'abbonamento.

## 6. Scelte da approvare

- **V-1. Ecosistema sul repository GitHub privato** [consigliata: sì, è già la scelta D-34]. Ti chiederò di creare un repository privato vuoto (per esempio `plutonio-ecosistema`) e un token a grana fine solo per quello (permesso «Contents: lettura e scrittura»), da incollare in Plutonio su NZXT; ti darò i passi esatti. Alternativa: cartella condivisa (OneDrive o chiavetta), senza token ma da copiare a mano.
- **V-2. I moduli accesi per progetto restano su ogni PC** [consigliata: sì]. Le cartelle dei progetti sono diverse sui due PC; si condividono solo i moduli accesi «per tutto Claude Code». Alternativa: abbinare i progetti per nome.

## 7. Ordine del lavoro

1. Documenti (D-67, FR-076…080, NFR-27, T-122…T-130). 2. Pulizia in blocco. 3. Base aggiornabile. 4. Inventario. 5. Ecosistema (modifiche nuove, «Allinea» con rigenerazione sul posto). 6. Interfaccia. 7. Versione 1.7.0, `r17_windows.ps1 -Step update|base|after|check`, PR (unione col tuo sì). 8. Su NZXT: build, update, «Ripara», repository e token (V-1), «Aggiorna la base», crea l'ecosistema, after (T-128). 9. Guida e tutorial, PDF, `package_windows.ps1`. 10. Su Vale-Lab, con te davanti: check (T-129), installazione dal pacchetto, primo avvio, collegamento, «Allinea», pulizia in blocco scelta da te, after (T-130).

## 8. Come si torna indietro

«Rimetti com'era» per ogni voce tolta; «Rimetti la base di prima»; uscita dall'ecosistema dalla scheda «Computer collegati»; reinstallare la 1.6.4 (conservata in `.tmp\r17\rollback`). Una migrazione del database solo se serve per le tabelle nuove (base in uso, rimozioni in blocco), con copia prima.
