# Guida ai testi di Plutonio

Richiesta di Valerio (2026-12-08 00:41 UTC): i testi in italiano delle schermate si capiscono poco. Vanno riscritti per una persona che usa Plutonio senza conoscere la tecnica, con grammatica corretta. Questa guida vale per ogni testo che la persona vede: schermate, pulsanti, avvisi e messaggi d'errore.

## Regole

1. **Si scrive a una persona.** Si dà del tu, con frasi complete, brevi e attive. Per esempio «Plutonio ha scaricato 12 file», non «Scaricamento completato».
2. **Prima che cosa succede, poi che cosa fare.** Un errore dice che cosa non è andato, se qualcosa è cambiato e che cosa può fare la persona.
3. **Una parola tecnica si spiega la prima volta, oppure si sostituisce** (vedi il glossario). I nomi propri restano: Claude Code, GitHub, Windows, Second Brain.
4. **Pulsanti:** un verbo all'imperativo seguito dall'oggetto, come «Installa il plugin» o «Annulla l'importazione». Non si usano sigle.
5. **Stati:** si usa un aggettivo o un participio che si capisce da solo, come «Attivo», «Da controllare» o «Non riuscito». Quando non basta, si aggiunge mezza frase.
6. **Niente codici interni** a vista (per esempio `F-01`, `sha256`, `scope`, `stale`). Se servono a un tecnico, vanno nei dettagli.
7. **Grammatica:** articoli e accenti corretti (è, perché, più, già, cioè), apostrofi giusti (un'altra, un altro), maiuscola solo all'inizio della frase e per i nomi propri. I puntini di sospensione si scrivono con «…».
8. **Numeri e date:** nel formato italiano, per esempio «8 dic 2026, 01:41», «1,5 MB».
9. **Coerenza:** la stessa cosa ha sempre lo stesso nome in tutte le schermate.

## Glossario

| Termine tecnico | Nei testi | Nota |
|---|---|---|
| host, runtime | programma (Claude Code, Gemini CLI, Codex) | |
| agent | agente | |
| hook | azione automatica (hook) | la parola tra parentesi solo la prima volta |
| MCP server | connettore (MCP) | |
| manifest | file di descrizione | |
| workflow | procedura | |
| commit | versione esatta | nei dettagli si può mostrare il codice |
| backup | copia di sicurezza | |
| scope user / local | per tutti i progetti / solo per questo progetto | |
| marketplace | elenco di plugin | |
| catalog | catalogo | |
| source | fonte | la voce di menu diventa «Fonti» |
| audit / verifica | verifica | il registro delle attività resta «Registro attività» |
| finding | segnalazione | |
| prompt injection | istruzioni nascoste che cercano di comandare Claude | |
| health check | controllo di funzionamento | |
| fingerprint, hash | impronta | |
| token | chiave di accesso (token) | |
| profile | profilo di autonomia | |

## Controllo automatico

`python3 execution/scripts/check_ui_text.py` cerca nei testi dell'interfaccia le parole vietate dal glossario e gli errori più comuni, per esempio «perchè», «pò» o «un'altro». Deve restituire 0 problemi prima di ogni commit che tocca i testi.
