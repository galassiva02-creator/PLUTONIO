# Guida d'uso di Plutonio 1.0

> Per chi usa Plutonio, senza termini tecnici. Descrive solo ciò che è stato provato sul PC di Valerio, con Windows 11 e Claude Code, tra il 7 e l'8 dicembre 2026. Le prove sono in `docs/release-1.0-results.md` e nei risultati delle singole fasi.

## 1. A che cosa serve

Plutonio prepara e tiene in ordine Claude Code. Per farlo:
- prende da GitHub skill, plugin e agenti, in sola lettura;
- li controlla (sicurezza, licenze, doppioni);
- installa in Claude Code solo quelli che passano i controlli;
- aggiunge i connettori e i programmi che servono;
- tiene una memoria dei progetti, il Second Brain.

Il lavoro vero lo fai in Claude Code. Plutonio gli mette a disposizione due cose:
- l'orchestratore, cioè il plugin `plutonio`;
- il collegamento al Second Brain, cioè il connettore `plutonio-brain`.

## 2. Primo avvio (Quick Setup)

1. Apri Plutonio. Se la configurazione non è completa, la panoramica mostra «Completa la configurazione»: premilo.
2. Premi **«Controlla il computer»**. Plutonio guarda sei cose (computer, Claude Code, Second Brain, orchestratore, componenti, controllo finale) e per ognuna dice «A posto», «Da fare» o «Non possibile».
3. Se Claude Code manca, premi **«Installa Claude Code»**: si apre l'installatore ufficiale. Windows può chiederti un permesso. Alla fine chiudi e riapri Plutonio.
4. Se Claude Code non ha un accesso attivo, premi **«Accedi a Claude»**: si apre la pagina d'accesso e entri tu, nel browser, con il tuo account Claude. Su un altro computer puoi usare anche un altro account. Plutonio non vede la password.
5. Se vuoi, incolla il **token GitHub di sola lettura**. Senza token GitHub concede solo 60 richieste l'ora, e la configurazione completa ne chiede di più. Per crearlo vai su github.com, in Impostazioni → Developer settings → Fine-grained tokens. Scegli «Public repositories» e nessun altro permesso. Il token resta protetto su questo computer.
6. Premi **«Prepara tutto»**. Plutonio prende i componenti previsti, li controlla, installa quelli che passano i controlli, poi aggiunge connettori e programmi. Infine installa il plugin `plutonio` e il connettore del Second Brain. Per ogni voce vedi l'esito: «Fatto», «Già a posto», «In attesa», «Non riuscito» o «Bloccato dai controlli», sempre con il motivo. Per tutta la base ci vogliono alcuni minuti; lascia l'app aperta.
7. Ai connettori che usano un tuo account (Figma, ElevenLabs, Hostinger) manca il tuo accesso. Lo fai tu in Claude Code, con il comando `/mcp`. Per n8n devi scrivere prima l'indirizzo del tuo n8n nel riquadro «Connettori».

«Prepara tutto» si può ripetere quando vuoi: ciò che è già a posto non si reinstalla.

## 3. Che cosa ti chiede e che cosa no

Dopo il tuo primo «Prepara tutto», tutta la configurazione già decisa si fa in automatico: la base, le dipendenze, i controlli e gli aggiornamenti che non tolgono nulla (regola D-40). Plutonio ti chiede il sì soltanto in due casi:
- **un componente nuovo**, fuori dalla base: ti dice che cos'è e che cosa aggiunge;
- **una rimozione da Claude Code**: ti dice quale, perché e che cosa succede dopo.

Puoi fermare l'automatico in qualunque momento con «Ferma la configurazione automatica».

## 4. Le sei sezioni

1. **Quick Setup**: primo avvio, «Prepara tutto», connettori, programmi, componenti previsti. Qui c'è anche «Installati fuori dalla base», con i plugin da togliere (solo col tuo sì).
2. **Crea e importa**: descrivi a parole che cosa ti serve e Plutonio prepara una skill o un plugin (al massimo 5 domande). Qui puoi anche importare da GitHub, da una cartella o da un file .zip, e gestire le raccolte firmate.
3. **Fonti, catalogo e installati**: i repository letti, il catalogo con lo stato di ogni componente e ciò che è installato in Claude Code. «Altro in Claude Code» mostra ciò che c'era già e permette di toglierlo col tuo sì (la rimozione si può annullare).
4. **Verifiche**: lo stato del sistema e i controlli dei componenti.
5. **Second Brain**: documenti, ricerca, domande con le fonti citate, lezioni (si salvano solo se le approvi).
6. **Impostazioni e dati**: autonomia, copie di sicurezza e ripristino, cartelle e progetti, computer collegati, registro attività.

La **panoramica** si apre all'avvio. Mostra lo stato vero di Claude Code, dell'orchestratore, del Second Brain, dei connettori e dei componenti. Con «Verifica completa» Plutonio rifà i controlli; quello pratico dell'orchestratore usa l'abbonamento (D-43).

## 5. Lavorare in Claude Code

- L'**orchestratore** (plugin `plutonio`) usa solo i componenti che Plutonio ha installato e che hanno passato i controlli.
- Il connettore **`plutonio-brain`** fa leggere a Claude il Second Brain, ma solo dei progetti a cui hai dato il consenso. Quando Claude propone una nota, questa compare in Plutonio, nel Second Brain, e si salva solo se la approvi.

## 6. Limiti noti della 1.0

- Plutonio funziona solo su Windows. Senza firma digitale, Windows mostra l'avviso di SmartScreen quando lo installi.
- Il controllore dei compiti a volte dice «non verificato» quando la risposta può essere letta in più modi: è voluto, così Plutonio non dichiara riuscito ciò che non può confermare.
- `ffmpeg-skill` resta bloccata dai controlli di sicurezza.
- Copiare le skill in Gemini CLI funziona, ma l'uso vero in Gemini non è provato: l'accesso personale a Gemini non è più disponibile (D-29a). Codex non è provato.
- Il collegamento tra più computer è provato su un repository finto. Quello vero si attiva quando crei il repository privato dell'ecosistema e il suo token.
- MiroFish, Remotion, RVM e Video Use non hanno un canale d'installazione ufficiale: restano da installare a mano.
