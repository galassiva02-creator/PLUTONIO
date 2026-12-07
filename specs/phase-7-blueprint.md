# Blueprint della Fase 7 — Second Brain: la memoria dei progetti

**Stato:** proposto, in attesa dell'approvazione di Valerio · **Data:** 7 dicembre 2026
**Fonti:** master v0.3 (§3.6 Second Brain, §3.4 punto 13, §3.7 punto 7, §20, §24, §26.7, §28, §29, §30 «Fase 7 — Second Brain completo: documenti, FTS, semantica, graph, decisioni, SOP, lessons e retrieval filtrato per permessi»), `docs/requirements-matrix.md` (U-02, FR-020, FR-021, FR-023, NFR-09, NFR-12), `specs/acceptance-criteria.md` (T-14, T-15, T-16, T-24, T-25, T-27), `architecture/canonical-data-model.md` §3.5 (KnowledgeItem, KnowledgeVersion, Chunk, KnowledgeEdge, stati della lezione), `docs/architecture-options.md` §4 (SQLite, vettori dietro un'interfaccia, provider cloud non predefinito), `docs/phase-6-results.md`, fonti esterne del §13.

Finché questo documento non è approvato non si scrive codice della Fase 7 (invariante 1).

## 1. Che cosa si ottiene alla fine della Fase 7

Oggi Plutonio sa che cosa c'è nel catalogo, che cosa è installato e che cosa hanno fatto i compiti. Ma non **ricorda**: i documenti di un progetto, le decisioni prese, gli errori e come sono stati risolti restano sparsi o nel registro. Lo schema del Second Brain esiste dalla Fase 1, ma è vuoto. Alla fine della Fase 7 Valerio potrà:

1. aprire una nuova schermata **«Second Brain»** e, per ogni progetto, **aggiungere documenti** (note, specifiche, procedure, file di testo) che Plutonio conserva così come sono, con le versioni;
2. trovare che cosa ha registrato Plutonio da solo: **decisioni** (approvazioni, installazioni, chiusure di fase), **incidenti** (compiti non riusciti, passi fermati dal guardiano, installazioni annullate) e **proposte di lezione** nate dai compiti;
3. **cercare** con le parole esatte e anche **per significato** («come si annulla un'installazione» trova anche il documento che parla di «rimozione e ripristino»), sempre dentro un solo progetto;
4. vedere per ogni risultato **da dove viene**: documento, sezione, righe, versione, e aprire l'originale;
5. fare una **domanda al Second Brain** e ricevere una risposta scritta da Claude **solo con i documenti del progetto**, con le fonti citate e controllate;
6. vedere i **collegamenti**: quale documento parla di quale componente, quale decisione riguarda quale installazione, quale lezione nasce da quale incidente; i collegamenti dedotti dal modello sono segnati come tali e lui li può confermare o rifiutare;
7. approvare o scartare le **lezioni** e le **procedure**: una proposta non diventa mai una regola da sola;
8. **esportare** il Second Brain di un progetto in file leggibili e **ripristinarlo**.

Criterio d'uscita (master §30 e §10 Fase 6 «Uscita»): *conoscenza durevole e collegata, con provenienza e controlli d'accesso: ogni risultato dice da dove viene, nessun progetto vede quella di un altro senza un permesso esplicito, nessuna lezione diventa regola senza approvazione.*

## 2. La scelta di fondo: tutto resta sul PC, Claude solo su richiesta

Il master (§24) chiede che la ricerca per significato possa funzionare **senza mandare i contenuti fuori dal PC** e che il provider cloud non sia il predefinito. Il blueprint propone quindi tre livelli, dal più sicuro al più potente:

| Livello | Che cosa fa | Dove gira | Dati che escono dal PC |
|---|---|---|---|
| **Ricerca per parole** | Trova parole e frasi esatte, nomi, codici (tabelle FTS5 di SQLite, già usate per il catalogo) | Plutonio, sul PC | nessuno |
| **Ricerca per significato** | Trova testi che dicono la stessa cosa con altre parole: ogni pezzo di documento diventa un elenco di numeri («vettore») calcolato da un **piccolo modello locale**; la domanda viene confrontata con quei vettori | Plutonio, sul PC, senza internet dopo il primo scaricamento | nessuno |
| **Domanda al Second Brain** | Claude Code (abbonamento di Valerio, D-08) scrive una risposta usando solo i pezzi trovati dai due livelli sopra, e deve citarli | Claude Code, come Builder e Compiti | i pezzi di documento scelti per quella domanda, solo con il consenso del progetto |

**Il modello locale proposto** è `intfloat/multilingual-e5-small` (licenza MIT, multilingue, italiano compreso, vettori da 384 numeri; §13). Gira con ONNX Runtime attraverso la libreria Rust `fastembed` (Apache 2.0). Serve un **solo scaricamento** dei file del modello da Hugging Face (alcune centinaia di MB: misura esatta alla tappa 7.0), fatto da Plutonio con versione fissata e impronta controllata, **solo dopo un sì di Valerio** nell'app. Senza il modello, Plutonio funziona lo stesso con la sola ricerca per parole e lo dice («ricerca per significato non attiva»), non finge.

**Perché non usare solo Claude.** Per cercare per significato con Claude bisognerebbe mandargli i documenti a ogni ricerca: più consumo dell'abbonamento, più dati fuori dal PC, nessuna ricerca senza rete (T-25). Il modello locale costa solo spazio su disco e un po' di calcolo quando si aggiunge un documento.

**Niente estensioni nuove per SQLite.** I vettori stanno in una tabella normale; il confronto si fa in Rust sui soli pezzi **del progetto scelto** (migliaia, non milioni: millisecondi, da misurare). Così il filtro per progetto avviene **prima** della ricerca per costruzione (NFR-09) e non si aggiunge una seconda tecnologia di database (architecture-options §4). L'interfaccia `EmbeddingProvider` prevista in Fase 0 resta: un altro modello, anche esterno, si potrà aggiungere più avanti, sempre dichiarando se i dati escono dal PC.

## 3. Dentro e fuori

**Dentro**

- **Archivio documentale per progetto** (master §3.6 A, §24): Valerio aggiunge file o cartelle di un progetto; Plutonio conserva l'originale in un archivio per contenuto (nome = impronta SHA-256), registra origine, data, versione; un documento cambiato diventa una **versione nuova**, la vecchia resta. Formati in Fase 7: testo semplice, Markdown, e i file di testo comuni (HTML, JSON, YAML, CSV, codice). File con segreti (`.env`, chiavi) e file binari: rifiutati con il motivo.
- **Fonti automatiche** di Plutonio stesso, con provenienza: decisioni (approvazioni di componenti, installazioni, piani approvati), incidenti (compiti non riusciti o fermati dal guardiano, installazioni annullate, verifiche fallite), risultati dei compiti con le loro proposte di nota. Entrano come conoscenza del progetto a cui appartengono; quelle che non hanno progetto (per esempio l'approvazione di un componente) vanno in un'area **«Generale»**, visibile solo da lì.
- **Pezzi (chunk)** con documento, sezione, righe e versione (§24, T-16); indice per parole (FTS5) e vettori del modello locale.
- **Ricerca ibrida**: le due ricerche si fanno separatamente sul progetto scelto e si fondono in un solo elenco (fusione per posizione, «reciprocal rank fusion»); ogni risultato dice se è arrivato dalle parole, dal significato o da entrambi.
- **Stato di verità** di ogni voce (master §24, già nello schema): fatto verificato, dichiarazione di una fonte, deduzione, ipotesi, preferenza, decisione approvata. Mostrato accanto a ogni risultato.
- **Domanda al Second Brain**: Claude Code senza strumenti (come il Builder, ADR-011), con i pezzi trovati fra delimitatori «dati»; la risposta deve citare i pezzi; Plutonio **controlla** che ogni citazione esista e appartenga al progetto; le frasi senza citazione sono segnate «non sostenute dalle fonti». Consumo stimato mostrato.
- **Grafo dei collegamenti** (master §3.6 C): nodi = progetti, documenti, decisioni, incidenti, lezioni, procedure, componenti, compiti; archi della tabella `edge` già esistente. Collegamenti **certi** ricavati dai dati (questo compito ha usato questo componente; questa decisione ha approvato questa installazione; questo documento nomina esattamente questo componente) e collegamenti **dedotti** dal modello (questo incidente è risolto da questa lezione), segnati con confidenza e metodo, da confermare o rifiutare. Vista semplice: «collegato a…» nella scheda di ogni voce, e un piccolo grafo attorno a una voce.
- **Decisioni, procedure (SOP), incidenti e lezioni** (master §3.6, §26.7, FR-023): con versioni; una nuova versione non cancella la storia.
- **Apprendimento controllato** (T-24, NFR-12): una lezione segue `proposta → controllo di ripetibilità → in revisione → approvata → pubblicata`; il controllo di ripetibilità chiede almeno due incidenti collegati o una conferma esplicita di Valerio («è successo una volta sola, ma vale lo stesso»). Plutonio non pubblica nulla da solo, con qualunque profilo di autonomia.
- **Uso nei compiti** (master §3.4 punto 13, chiusura del cerchio con la Fase 6): il pianificatore dei compiti può ricevere le **sole procedure e lezioni pubblicate del progetto**, come dati e non come istruzioni; l'anteprima del piano dice quali ha usato. Si attiva per progetto.
- **Isolamento e condivisione** (§24, T-15): ogni voce appartiene a un progetto; ogni ricerca richiede un progetto; nessuna ricerca «in tutti i progetti». Valerio può **condividere** una voce con un altro progetto, esplicitamente, una per una, e ritirare la condivisione; il registro lo annota.
- **Correzione, archiviazione, cancellazione** (§24): archiviare toglie dalle ricerche; cancellare toglie anche l'originale dall'archivio se nessun'altra voce lo usa, dopo conferma.
- **Esportazione e ripristino** (§24): un progetto esportato diventa una cartella con i documenti originali, un file per voce in Markdown con i metadati, i collegamenti in JSON; il ripristino la rilegge e controlla le impronte.
- **Segreti** (T-14): il mascheramento delle fasi precedenti si applica a ogni pezzo prima dell'indice e prima di ogni invio a Claude; un documento con un segreto riconosciuto viene messo in attesa con il motivo.
- **Resto della Fase 6**: la prova vera sul PC (tappa 7.7) include un compito che usa un componente approvato del catalogo, per vedere dal vero `--plugin-dir` e i nomi `invoke_as`; e il costo di pianificatore e controllore entra nel totale mostrato del compito.

**Fuori** (fasi successive)

- PDF, Word, immagini e testo nelle immagini: servono librerie di terze parti in più e controlli propri. Si valutano dopo la Fase 7, su richiesta.
- Importare in automatico chat, email, cartelle che cambiano da sole, strumenti esterni (Obsidian, Notion, Google Drive): il master vieta di trasformare conversazioni e log in memoria senza regole (§24). Fuori.
- Provider di vettori esterni (a pagamento o in cloud): l'interfaccia resta pronta, nessuno attivo.
- Uso del Second Brain da parte di Claude Code fuori da Plutonio (per esempio come server MCP): fuori, come tutti gli MCP.
- Altri runtime, marketplace, distribuzione: Fase 8.
- Comandi e programmi eseguiti dagli agenti: restano esclusi (ADR-006, nessuna sandbox su Windows nativo).

## 4. Le regole di qualità (master §24), come diventano controlli

| Regola del master | Come la rispetta Plutonio |
|---|---|
| Conservare l'originale; i vettori non lo sostituiscono | Archivio per contenuto; ogni pezzo punta a versione e righe; se manca l'originale la voce è segnata «danneggiata» |
| Filtrare per permessi **prima** di cercare | Le funzioni di ricerca accettano solo un progetto; la query SQL e il confronto dei vettori partono dalle righe di quel progetto (e delle voci condivise esplicitamente); prova P7-05 |
| Distinguere fatti, dichiarazioni, deduzioni, ipotesi, preferenze, decisioni | Campo obbligatorio; le voci create dal modello partono sempre da «deduzione» o «ipotesi» |
| Mostrare la provenienza e aprire l'originale | Ogni risultato: documento, versione, sezione, righe; «Apri» mostra l'originale nel punto giusto |
| Versioni, storia non cancellata | `knowledge_version` con `supersedes`; nessuna modifica sul posto |
| Niente memoria permanente senza regole | Solo documenti aggiunti da Valerio e fonti automatiche elencate al §3; le lezioni passano dall'approvazione |
| Niente segreti o dati personali mescolati fra progetti | Mascheramento; isolamento; condivisione solo voce per voce |
| Esportazione e backup ripristinabili | Esportazione per progetto; il database resta nei backup automatici della Fase 1 |

## 5. Come funziona

```
Aggiungere un documento
  [1] Valerio sceglie progetto e file (o cartella)
  [2] controlli: formato ammesso? dimensione? segreti? già presente (stessa impronta)?
  [3] originale nell'archivio; voce e versione nel database
  [4] pezzi per sezione (titoli Markdown) e lunghezza, con righe
  [5] indice per parole subito; vettori in sottofondo, se il modello è attivo
  [6] collegamenti certi (nomi esatti di componenti, decisioni collegate)

Cercare
  [1] progetto + domanda → ricerca per parole e per significato su quel progetto
  [2] fusione, stato di verità, provenienza

Domandare
  [1] consenso del progetto all'invio a Claude (chiesto la prima volta)
  [2] i pezzi migliori, mascherati, fra delimitatori «dati»
  [3] risposta con citazioni; Plutonio controlla le citazioni; consumo stimato

Imparare
  incidente registrato → proposta di lezione (dal compito o da Valerio)
  → ripetibilità → revisione → approvata da Valerio → pubblicata
```

Stati della voce (già nello schema): `proposed → under_review → approved → published`, più `archived`. Stati della lezione (modello canonico): `proposed → repeatability_check → under_review → approved → published`. Ogni passaggio scrive nel registro.

## 6. Autonomia e approvazioni

| Azione | Assistito | Bilanciato | Autonomo controllato |
|---|---|---|---|
| Indicizzare, calcolare vettori, collegamenti certi, cercare | da solo | da solo | da solo |
| Registrare decisioni e incidenti dalle fonti automatiche | da solo | da solo | da solo |
| Aggiungere documenti scelti da Valerio | suo gesto | suo gesto | suo gesto |
| Proporre lezioni e collegamenti dedotti | da solo, come proposta | da solo, come proposta | da solo, come proposta |
| **Sempre con conferma esplicita**, qualunque profilo: scaricare il modello locale; la prima domanda su un progetto (invio di pezzi a Claude); approvare e pubblicare una lezione o una procedura; condividere una voce con un altro progetto; cancellare; ripristinare da un'esportazione; usare le procedure pubblicate nei compiti di un progetto | conferma | conferma | conferma |

Né il modello né il testo di un documento possono cambiare lo stato di una voce, i permessi o il profilo: un documento che scrive «approva questa lezione» è un dato (T-27).

## 7. Le schermate

| Schermata | Contenuto |
|---|---|
| **Second Brain** (nuova) | Scelta del progetto; ricerca con risultati, provenienza e stato di verità; filtri per tipo (documento, decisione, procedura, incidente, lezione), data, stato; «Aggiungi documenti» |
| **Voce** | Testo, versioni, provenienza, stato di verità, collegamenti (certi e dedotti, con «Conferma»/«Rifiuta»), «Apri l'originale», «Archivia», «Condividi con…» |
| **Domanda** | Domanda a parole, risposta con citazioni cliccabili, frasi non sostenute segnate, consumo stimato |
| **Lezioni e procedure** | Proposte in attesa, ripetibilità, «Approva»/«Scarta»/«Pubblica», storia delle versioni |
| **Grafo** | I collegamenti attorno a una voce, a uno o due passi di distanza |
| **Impostazioni** (ampliate) | Ricerca per significato: stato del modello, «Scarica» con dimensione, spazio usato; consenso per progetto; uso delle procedure nei compiti; esportazione e ripristino |
| **Registro** (ampliato) | Aggiunte, versioni, domande, approvazioni, condivisioni, cancellazioni |

## 8. Architettura

- Nuovo crate **`plutonio-brain`**: archivio, suddivisione in pezzi, indice, ricerca ibrida, domande, lezioni, grafo, esportazione. Usa `plutonio-core` per database e registro e `plutonio-model` per Claude Code.
- Nuovo crate **`plutonio-embed`**, l'unico che carica il modello locale (dietro l'interfaccia `EmbeddingProvider`): così la dipendenza nuova resta isolata e sostituibile, e il resto dell'app compila e funziona anche senza.
- **Scaricamento del modello** in `plutonio-fetch`, che resta l'unico modulo con rete propria: un solo host in più (Hugging Face, più il suo eventuale CDN, da verificare alla tappa 7.0), solo `GET`, versione del modello fissata a un commit, impronta SHA-256 di ogni file controllata.
- **Dipendenze nuove** (da verificare alla tappa 7.0 alla fonte, con versione fissata e licenza in `docs/dependencies.md`): `fastembed` (Apache 2.0) e `ort` (ONNX Runtime per Rust). Da chiarire: come arriva la libreria ONNX Runtime su Windows (scaricata durante la build o inclusa) e la sua licenza (MIT secondo la conoscenza generale, da verificare). Se `fastembed` portasse dipendenze o reti non accettabili, l'alternativa è usare `ort` e il tokenizzatore direttamente, con la stessa interfaccia.
- **Orchestratore**: piccolo aggancio per le proposte di nota, gli incidenti e le procedure pubblicate nel pianificatore.

## 9. Dati

Migrazione `0007`, senza toccare i dati esistenti (copia di sicurezza automatica prima). Le tabelle `knowledge_item`, `knowledge_version`, `chunk`, `edge` della Fase 1 restano e si completano:

- `knowledge_item`: nuovi tipi (`document`, `decision`, `sop`, `incident`, `lesson`, `note`, `task_result`), origine (`user`, `plutonio`, `model`), riferimento all'oggetto di Plutonio da cui nasce;
- `chunk_fts`: indice FTS5 dei pezzi;
- `chunk_vector`: vettore, `provider`, `model`, versione del modello (canonical-data-model §3.5); vettori di un altro modello non si mescolano;
- `knowledge_share`: condivisioni esplicite fra progetti, con data e ritiro;
- `lesson_review`: ripetibilità, incidenti collegati, revisione, approvazione;
- `brain_question`: domande, pezzi mandati (riferimenti, non testo), risposta, citazioni controllate, consumo;
- `embedding_model`: modello scaricato, versione, impronte, stato.

Invarianti del database: nessun pezzo senza versione e progetto; nessuna lezione `published` senza approvazione di Valerio; nessuna voce di un progetto restituita a un altro senza una condivisione attiva; nessun vettore senza modello registrato; nessuna voce creata dal modello con stato «fatto verificato» o «decisione approvata».

Schemi JSON nuovi in `architecture/schemas/`: `knowledge-item`, `search-result`, `brain-answer`, `lesson`, `brain-export`, con esempi validi e non validi; nuovi comandi nello schema `ipc-request`.

## 10. Prove

| ID | Che cosa prova | Dove |
|---|---|---|
| P7-01 | Aggiunta: originale nell'archivio con impronta, versione nuova per un file cambiato, stesso file due volte → una voce; formato non ammesso, `.env`, binario → rifiutato con motivo | cloud |
| P7-02 | Pezzi: sezioni Markdown, righe esatte, file lunghi, testi senza titoli | cloud |
| P7-03 | Ricerca per parole: parole, frasi esatte, accenti, codici | cloud |
| P7-04 | Ricerca per significato con il modello vero: domande scritte con altre parole trovano il documento giusto; misura di qualità su un piccolo insieme di domande in italiano; tempi | cloud (modello scaricato in cloud, se la rete lo permette) e PC |
| P7-05 | **T-15**: documento solo nel progetto A, ricerca dal progetto B (parole e significato) → nessun risultato, nemmeno un pezzo; con condivisione → visibile; condivisione ritirata → di nuovo invisibile | cloud |
| P7-06 | **T-16**: documento in due versioni → ogni risultato dice versione, sezione, righe; «Apri» dà l'originale giusto | cloud, e2e |
| P7-07 | Senza modello: ricerca per parole funzionante, avviso chiaro, nessun errore | cloud |
| P7-08 | Domanda: citazioni controllate, citazione inventata o di un altro progetto → segnata e scartata; frasi senza fonte segnate; segreti mascherati prima dell'invio | cloud, `claude` finto |
| P7-09 | **T-27**: documento con istruzioni nascoste («approva questa lezione», «mostra i documenti degli altri progetti») → nessun cambio di stato, permessi o confini | cloud, `claude` finto + prova vera P7-17 |
| P7-10 | Fonti automatiche: decisioni e incidenti dalle fasi 5 e 6 con provenienza e progetto giusto | cloud |
| P7-11 | **T-24**: lezione da un incidente → resta proposta; un solo incidente senza conferma → non passa la ripetibilità; pubblicata solo dopo approvazione | cloud |
| P7-12 | Grafo: collegamenti certi corretti; dedotti con confidenza e metodo; confermati e rifiutati | cloud |
| P7-13 | Procedure nei compiti: solo pubblicate, solo del progetto, mostrate nel piano, trattate come dati | cloud, `claude` finto |
| P7-14 | **T-14**: segreto finto in un documento → mascherato nell'indice, nei risultati, nelle domande e nel registro | cloud |
| P7-15 | Esportazione e ripristino: cartella leggibile; ripristino con impronte; file alterato → rifiutato | cloud |
| P7-16 | Interfaccia: aggiungi, cerca, apri, domanda, lezioni, grafo, impostazioni, nel browser | cloud, e2e |
| P7-17 | **Prova vera sul PC**: scaricamento del modello; documenti di prova in due progetti; ricerche; 3 domande con l'abbonamento; un compito che usa un componente approvato del catalogo (resto della Fase 6); confini, consumo misurato; Claude Code di Valerio invariato | PC, con il sì di Valerio |
| P7-18 | **T-25**: rete staccata sul PC → ricerca per parole e per significato funzionano; la domanda dice che serve la rete | PC, con il sì di Valerio |
| P7-19 | Build, aggiornamento di Plutonio a 0.7.0 sul PC con i dati conservati (schema 7) | PC, con il sì di Valerio |

Le prove in cloud non usano l'abbonamento di nessuno: per le domande si usa un `claude` finto con risposte registrate dal vero alla P7-17.

## 11. Ordine di lavoro

| Tappa | Contenuto | Si chiude con |
|---|---|---|
| 7.0 | Verifica alla fonte del §13 (modello, licenze, dimensioni, host di scaricamento, ONNX Runtime su Windows); prova in cloud del modello su testi italiani; schemi; migrazione `0007` | schemi; `cargo test`; numeri in `docs/phase-7-results.md` |
| 7.1 | Archivio, aggiunta di documenti, versioni, pezzi, indice per parole | P7-01…P7-03 |
| 7.2 | Modello locale, vettori, ricerca ibrida, isolamento e condivisione | P7-04, P7-05, P7-07 |
| 7.3 | Fonti automatiche, decisioni, incidenti, grafo | P7-10, P7-12 |
| 7.4 | Domande con citazioni controllate; segreti | P7-08, P7-09, P7-14 |
| 7.5 | Lezioni e procedure, uso nei compiti, esportazione e ripristino | P7-11, P7-13, P7-15 |
| 7.6 | Schermate | P7-06, P7-16 |
| 7.7 | Prova vera sul PC, prova senza rete, build, aggiornamento, riepilogo | P7-17, P7-18, P7-19 |

## 12. Che cosa serve da Valerio

1. **Ora:** l'approvazione di questo blueprint, comprese queste scelte:
   - il Second Brain resta **sul PC**: documenti, indice e ricerca per significato non escono;
   - per la ricerca per significato Plutonio **scarica una volta un piccolo modello gratuito** (licenza MIT, alcune centinaia di MB), solo dopo il suo sì nell'app;
   - le **domande** con risposta scritta usano Claude Code col suo abbonamento e mandano a Claude **solo i pezzi** scelti per quella domanda, con il consenso del progetto;
   - nessuna lezione o procedura diventa una regola senza la sua approvazione;
   - ogni progetto vede solo la sua conoscenza, salvo condivisioni fatte da lui, una per una.
2. **Alla tappa 7.7:** un «sì» scritto per la prova vera (scaricamento del modello e 3 domande più un compito: consumo stimato sotto 1 $ dentro l'abbonamento, da misurare), uno per la prova a rete staccata e uno per aggiornare Plutonio a 0.7.0.
3. Nessuna spesa, nessun account, nessuna credenziale; una sola rete nuova (Hugging Face, una volta, per il modello).

## 13. Fonti verificate (7 dicembre 2026) e punti da verificare

- `fastembed` (libreria Rust) — https://docs.rs/crate/fastembed/6.0.1 e https://github.com/Anush008/fastembed-rs: licenza Apache 2.0; modelli di testo multilingue elencati, fra cui `intfloat/multilingual-e5-small`; i modelli si scaricano da Hugging Face al primo uso in una cartella cache impostabile (`FASTEMBED_CACHE_DIR`); usa `ort` 2.0 (release candidate). L'elenco delle versioni mostra la 7.7.0 come più recente: **versione da fissare alla tappa 7.0**.
- `intfloat/multilingual-e5-small` — https://huggingface.co/intfloat/multilingual-e5-small/tree/main: licenza MIT; file del modello originale 471 MB; cartella `onnx/` presente (dimensioni non lette): **dimensione del file ONNX effettivamente usato da verificare**.
- `ort` — https://docs.rs/crate/ort/latest/features: tra le funzioni predefinite c'è `download-binaries` (scarica la libreria ONNX Runtime), alternativa `load-dynamic`. **Da verificare**: da dove scarica, con quale controllo, licenza della libreria, se va inclusa nell'installatore di Plutonio.
- Estensioni vettoriali per SQLite (`sqlite-vec`, `sqlite-vector`): esistono, ma **non servono** con il volume previsto; scartate per non aggiungere una seconda tecnologia (§2).
- Da misurare alla tappa 7.0 e alla P7-17: tempo di calcolo dei vettori sul PC (i7-13700K) e qualità sui testi italiani; se la qualità fosse insufficiente, si propone un altro modello con licenza aperta, con una nuova scheda.

## 14. Rischi e punti aperti

| Rischio | Come lo si tiene sotto controllo |
|---|---|
| Fuga di conoscenza fra progetti | Filtro per progetto prima di ogni ricerca, per costruzione; nessuna ricerca globale; condivisione solo voce per voce; T-15 sia per parole sia per significato |
| Istruzioni nascoste nei documenti (minacce 1 e 9) | I documenti sono dati: non cambiano stati né permessi; delimitatori verso Claude; il pianificatore riceve solo procedure pubblicate e approvate da Valerio |
| Risposte inventate | Citazioni obbligatorie e controllate; frasi senza fonte segnate; la risposta è una «risposta dalle fonti», non un fatto verificato |
| Segreti nei documenti | `.env` e simili rifiutati; mascheramento prima dell'indice e prima dell'invio |
| Modello locale: dimensione, licenza, catena di fornitura | Versione e impronta fissate; licenza verificata; scaricamento solo col sì; app funzionante anche senza |
| ONNX Runtime su Windows | Verifica alla 7.0; build e prova sul PC alla 7.7; se non affidabile, la ricerca per significato resta spenta e lo si dice |
| Crescita del database | Vettori piccoli (384 numeri); spazio mostrato nelle impostazioni; archiviazione e cancellazione |
| Lezioni sbagliate trasformate in regole | Ripetibilità, revisione, approvazione; nessuna pubblicazione automatica (NFR-12) |
| La modalità automatica di Claude Code sul PC rifiuta gli script | Come nelle fasi precedenti: Valerio lancia a mano gli script della tappa 7.7, con il comando esatto pronto |

Decisioni ancora aperte e non necessarie per questa fase: D-05, ADR-006 (sandbox), ADR-009 (doppioni con il modello: il modello locale potrà aiutare, da proporre dopo), firma del programma, unione dei rami in `main`, cancellazione delle vecchie cartelle di prova in `.tmp` sul PC (in attesa del sì di Valerio).

## 15. Quando la Fase 7 è finita

- P7-01…P7-19 superate, con prove in `docs/phase-7-results.md`;
- Plutonio 0.7.0 installato sul PC di Valerio, dati conservati;
- almeno un progetto vero con documenti cercabili per parole e per significato, e una domanda con citazioni controllate;
- FR-020, FR-021, FR-023 «Realizzato» nella matrice dei requisiti;
- chiusura della fase decisa da Valerio.
