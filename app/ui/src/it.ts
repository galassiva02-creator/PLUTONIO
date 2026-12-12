// Testi dell'interfaccia in italiano. Tenerli qui permette di aggiungere altre lingue.
export const t = {
  nav: { setup: "Quick Setup", create: "Crea e importa", library: "Fonti, catalogo e installati", checks: "Verifiche", brain: "Second Brain", settings: "Impostazioni e dati" } as Record<string, string>,
  unknown: "non noto",
  origin: {
    extracted: "letto nella fonte",
    declared: "dichiarato dall'autore",
    inferred: "dedotto da Plutonio",
    user: "inserito da te",
    none: "provenienza non indicata",
  } as Record<string, string>,
  type: {
    skill: "Skill", rule_context: "Regola di contesto", agent: "Agente", plugin: "Plugin", mcp_server: "Connettore (MCP)",
    hook: "Azione automatica (hook)", command: "Comando", workflow: "Procedura", cli_tool: "Programma da terminale",
    framework_sdk: "Libreria per sviluppatori", connector_service: "Servizio esterno", runtime_host: "Programma per agenti", model: "Modello di intelligenza artificiale",
    documentation: "Documentazione", output_style: "Stile delle risposte", lsp_server: "Aiuto per il codice (LSP)", monitor: "Controllo in sottofondo",
    executable: "Programma eseguibile", unknown: "Tipo non noto",
  } as Record<string, string>,
  state: {
    discovered: "Scoperto", imported: "Importato", parsed: "Letto", analyzing: "In verifica", reviewed: "Verificato, da decidere",
    approved: "Approvato", restricted: "Approvato con limiti", rejected: "Rifiutato",
  } as Record<string, string>,
  trust: {
    untrusted: "Non ancora controllato", reviewed: "Controllato", trusted_source: "Da una fonte fidata", generated_by_plutonio: "Creato da Plutonio",
  } as Record<string, string>,
  portability: {
    host_specific: "Funziona con un solo programma", cross_agent: "Funziona con più programmi", multi_host_declared: "L'autore dice che funziona con più programmi", unknown: "Non nota",
  } as Record<string, string>,
  role: {
    agent_harness: "Metodo di lavoro di Claude", cross_cutting: "Utile in ogni lavoro", domain: "Per un argomento preciso", host_specific: "Legato a un solo programma", integration: "Collegamento con altri servizi",
  } as Record<string, string>,
  profile: {
    assisted: "Assistito",
    balanced: "Bilanciato",
    controlled_autonomy: "Autonomo controllato",
  } as Record<string, string>,
  profileHelp: {
    assisted: "Plutonio legge e controlla. Prima di ogni modifica ti chiede il permesso.",
    balanced: "Plutonio prepara e controlla da solo. Ti chiede il permesso per installare, per dare permessi e per tutto ciò che costa.",
    controlled_autonomy: "Plutonio installa da solo ciò che hai già approvato e che non contiene programmi. Per tutto il resto ti chiede il permesso.",
  } as Record<string, string>,
  action: {
    "store.created": "Archivio creato", "health.check": "Controllato lo stato di Plutonio", "store.migration": "Dati aggiornati alla nuova versione di Plutonio",
    "catalog.loaded": "Componenti caricati da un file", "component.archived": "Componente archiviato",
    "project.created": "Progetto creato", "project.updated": "Progetto modificato", "project.archived": "Progetto archiviato",
    "settings.changed": "Impostazione cambiata", "backup.created": "Copia di sicurezza creata", "backup.restore": "Dati ripristinati da una copia di sicurezza",
    "approval.decided": "Hai risposto a una richiesta di conferma",
    "import.previewed": "Anteprima prima di importare", "import.started": "Importazione avviata",
    "import.completed": "Importazione conclusa", "import.failed": "Importazione non riuscita", "import.cancelled": "Importazione annullata",
    "source.checked": "Cercati aggiornamenti della fonte", "finding.status_changed": "Segnalazione rivista", "component.roles_changed": "Ruoli corretti a mano",
    "verification.started": "Verifica avviata", "verification.completed": "Verifica conclusa",
    "verification.cancelled": "Verifica annullata", "verification.failed": "Verifica non riuscita",
    "component.decided": "Hai deciso su un componente", "component.auto_decided": "Componente previsto approvato in automatico (regola D-40)", "consent.standing_granted": "Hai avviato la configurazione standard in automatico", "consent.standing_revoked": "Hai fermato la configurazione automatica",
    "builder.package_saved": "Pacchetto generato salvato nel catalogo", "builder.package_exported": "Pacchetto generato esportato",
    "install.planned": "Modifica a Claude Code preparata", "install.approval": "Hai confermato una modifica a Claude Code",
    "install.confirmation_required": "Modifica in attesa della tua conferma", "install.refused": "Installazione rifiutata",
    "install.installed": "Installato in Claude Code", "install.disabled": "Disattivato in Claude Code", "install.removed": "Rimosso da Claude Code",
    "install.failed": "Modifica a Claude Code non riuscita", "install.rolled_back": "Modifica annullata: tutto è tornato come prima",
    "install.recovery_required": "Modifica annullata solo in parte: serve il tuo intervento", "install.health_check": "Controllato che un plugin installato funzioni",
    "install.package_prepared": "Componente preparato per l'installazione",
    "security.incident": "Incidente di sicurezza registrato", "expected.retired": "Voce tolta dalla base: ritirata dai dati",
    "consent.grant_retired": "Consenso automatico ritirato", "cleanup.previewed": "Guardato l'elenco della Pulizia", "cleanup.applied": "Pulizia fatta", "cleanup.restored": "Pulizia annullata: tutto com'era",
    "connector.stale_removed": "Connettore registrato con una cartella sbagliata: tolto per rimetterlo giusto",
  } as Record<string, string>,
  outcome: { ok: "Riuscito", denied: "Non autorizzato", failed: "Non riuscito" } as Record<string, string>,
  installAction: {
    install: "Installa", update: "Aggiorna", enable: "Riattiva", disable: "Disattiva", remove: "Rimuovi", rollback_version: "Torna alla versione precedente",
  } as Record<string, string>,
  installReason: {
    install: "Con il profilo di autonomia che hai scelto, questa azione richiede la tua conferma.",
    first_install: "È la prima installazione: Plutonio aggiunge a Claude Code il proprio elenco di plugin.",
    new_permission: "Questa versione chiede permessi che quella installata non aveva.",
    remove: "Il plugin verrà tolto da Claude Code.",
    rollback_version: "La versione precedente prenderà il posto di quella attuale.",
    restore_settings: "Un file di impostazioni di Claude Code verrà rimesso com'era, dalla copia di sicurezza.",
    manual_change: "Qualcuno ha modificato a mano alcuni file installati da Plutonio.",
  } as Record<string, string>,
  installStep: {
    write_marketplace_files: "Copia dei file nella cartella di Plutonio", update_marketplace_index: "Aggiornamento dell'elenco di plugin di Plutonio",
    marketplace_add: "Aggiunta dell'elenco di plugin di Plutonio a Claude Code", plugin_install: "Installazione in Claude Code",
    plugin_update: "Aggiornamento in Claude Code", plugin_enable: "Riattivazione in Claude Code", plugin_disable: "Disattivazione in Claude Code",
    plugin_uninstall: "Disinstallazione da Claude Code", remove_marketplace_files: "Cancellazione dei file di Plutonio", marketplace_remove: "Rimozione dell'elenco di plugin di Plutonio",
  } as Record<string, string>,
  installStepStatus: {
    pending: "non fatto", ok: "fatto", failed: "non riuscito", compensated: "annullato", compensation_failed: "non è stato possibile annullarlo", skipped: "saltato",
  } as Record<string, string>,
  installState: {
    installed: "Attivo", disabled: "Disattivato", removed: "Rimosso", failed: "Non riuscito: non è cambiato nulla",
    rolled_back: "Non riuscito: tutto è tornato come prima", recovery_required: "Non riuscito: serve un tuo intervento",
  } as Record<string, string>,
  installCheck: {
    listed: "Claude Code lo vede", version: "La versione è quella giusta", enabled_state: "È attivo (o spento) come previsto", components: "Ci sono tutte le parti",
    marketplace_hashes: "Nessuno ha modificato i file", settings_equivalent: "Le impostazioni sono come previsto",
  } as Record<string, string>,
  fileChange: { added: "nuovo", changed: "modificato", removed: "tolto", unchanged: "invariato" } as Record<string, string>,
  actor: { user: "Tu", plutonio: "Plutonio", adapter: "Plutonio (collegamento a Claude Code)" } as Record<string, string>,
  surface: {
    hook: "Azione automatica (hook)", script: "Script", mcp_command: "Programma di un connettore (MCP)", monitor: "Controllo che gira in sottofondo",
    bin: "Programma eseguibile", install_script: "Script di installazione", package_lifecycle: "Script che parte durante l'installazione del pacchetto",
  } as Record<string, string>,
  sourceKind: { github: "GitHub", local_dir: "Cartella del computer", archive: "File .zip", generated: "Creato da Plutonio" } as Record<string, string>,
  builderStatus: {
    understanding: "Sto capendo la richiesta", asking: "Aspetto la tua risposta", spec_ready: "Richiesta chiara", planning: "Preparo il piano",
    plan_ready: "Piano pronto", generating: "Sto costruendo", verifying: "Sto controllando", done: "Pacchetto pronto",
    failed: "Interrotta per un errore", cancelled: "Fermata da te",
  } as Record<string, string>,
  buildMode: {
    find: "Basta un componente che c'è già", configure: "Basta adattare un componente che c'è già", compose: "Si mettono insieme componenti che ci sono già",
    generate: "Si crea da zero", hybrid: "Si riusano alcuni componenti e si crea il resto",
  } as Record<string, string>,
  verifyStatus: { pending: "Controllo in corso", ready: "Pronto", ready_with_limits: "Pronto, con qualche limite", failed: "Non ha superato i controlli" } as Record<string, string>,
  verifyStatusHelp: {
    pending: "",
    ready: "Ha superato tutti i controlli. Puoi salvarlo nel catalogo o esportarlo.",
    ready_with_limits: "Si può usare, ma alcuni controlli hanno posto condizioni o non si sono potuti fare. Leggi i dettagli qui sotto.",
    failed: "Non si può salvare né esportare. Leggi il motivo qui sotto e prova a scrivere la richiesta in un altro modo.",
  } as Record<string, string>,
  checkStatus: { ok: "Superato", limits: "Superato con limiti", not_verified: "Non fatto", failed: "Non superato", unsupported: "Non previsto" } as Record<string, string>,
  provenance: { original: "Copiato dal catalogo, senza modifiche", derived: "Adattato da un componente del catalogo", generated: "Scritto da Plutonio con Claude" } as Record<string, string>,
  rule: {
    prompt_injection: "Istruzioni nascoste che cercano di comandare Claude",
    data_exfiltration: "Possibile invio di dati all'esterno",
    plaintext_credential: "Credenziale scritta in chiaro",
    unpinned_version: "Versione non bloccata (può cambiare da sola)",
    install_script: "Script di installazione",
    path_escape: "Prova a uscire dalla propria cartella",
    unreadable_format: "File non leggibile",
    license_conflict: "Licenze in conflitto",
    ignored_by_host: "File che Claude Code non legge",
    external_source_not_fetched: "Parte che sta in un altro posto e non è stata scaricata",
  } as Record<string, string>,
  severity: { high: "Grave", medium: "Media", low: "Lieve", info: "Solo informazione" } as Record<string, string>,
  findingStatus: { open: "Da guardare", seen: "Già vista", false_positive: "Falso allarme" } as Record<string, string>,
  fileRole: { definition: "definizione", manifest: "file di descrizione", support: "file di supporto", script: "script", reference: "materiale di consultazione" } as Record<string, string>,
  phase: {
    avvio: "Avvio", scaricamento: "Scarico da GitHub", inventario: "Elenco dei file", riconoscimento: "Riconosco i componenti",
    salvataggio: "Salvo nel catalogo", concluso: "Finito",
  } as Record<string, string>,
  verdict: {
    compatible: "Compatibile", compatible_with_conditions: "Compatibile, a certe condizioni", redundant: "Doppione",
    conflicting: "In conflitto", not_verifiable: "Non verificabile", blocked: "Bloccato",
    not_audited: "Non ancora verificato", stale: "Da verificare di nuovo (le regole sono cambiate)",
  } as Record<string, string>,
  verdictHelp: {
    compatible: "I controlli non hanno trovato problemi. Non è però una garanzia di sicurezza.",
    compatible_with_conditions: "Funziona solo se valgono le condizioni elencate.",
    redundant: "Fa la stessa cosa di un altro componente che è già nel catalogo.",
    conflicting: "Può andare in contrasto con un altro componente.",
    not_verifiable: "I controlli non bastano per dire come si comporterà.",
    blocked: "C'è un problema serio: si può solo rifiutare.",
  } as Record<string, string>,
  effect: {
    info: "Informazione", condition: "Condizione", redundant: "Doppione", conflict: "Contrasto",
    not_verifiable: "Non verificabile", block: "Bloccante",
  } as Record<string, string>,
  decision: { approved: "Approvato", restricted: "Approvato con limiti", rejected: "Rifiutato", none: "Non ancora deciso" } as Record<string, string>,
  decideAction: { approved: "Approva", restricted: "Approva con limiti", rejected: "Rifiuta" } as Record<string, string>,
  conditionKind: {
    program: "Serve un programma", env_var: "Serve un'impostazione del sistema (variabile d'ambiente)", credential: "Serve una password o una chiave", package_unpinned: "Pacchetto con versione non bloccata",
    network: "Usa Internet", windows_shell: "Su Windows serve Git Bash", unix_path: "Percorso pensato per Mac o Linux", permission: "Permesso",
    configuration: "Serve una configurazione", host_config_change: "Cambia le impostazioni di Claude Code", destructive_command: "Comando che può cancellare dati",
  } as Record<string, string>,
  redistribution: { allowed: "Si può condividere", allowed_with_conditions: "Si può condividere, a certe condizioni", blocked: "Non si può condividere" } as Record<string, string>,
  check: {
    execution_test: "Prova facendolo funzionare", semantic_comparison: "Confronto del significato", security_guarantee: "Garanzia di sicurezza",
  } as Record<string, string>,
  relation: { duplicates: "Doppione di", conflicts_with: "In contrasto con", contains: "Contiene" } as Record<string, string>,
  scope: { all: "Tutto il catalogo", source: "Una fonte", component: "Un componente", unverified: "Solo quelli non ancora verificati" } as Record<string, string>,
  runStatus: { running: "In corso", completed: "Finita", failed: "Non riuscita", cancelled: "Annullata" } as Record<string, string>,
  auditRule: {
    "F-01": "File di descrizione del plugin leggibile", "F-02": "Percorsi nel file di descrizione", "F-03": "Intestazione leggibile", "F-04": "C'è una descrizione",
    "F-05": "Agente leggibile da Claude Code", "F-06": "Azione automatica su un evento che esiste", "F-07": "Tipo di azione automatica conosciuto", "F-08": "Azione automatica completa",
    "F-09": "Azione automatica ammessa all'avvio", "F-10": "Gli script citati ci sono", "F-11": "Connettore (MCP) completo", "F-12": "Connettore (MCP) leggibile da Claude Code",
    "F-13": "Aiuto per il codice (LSP) completo", "F-14": "Voci sconosciute", "F-15": "Controllo in sottofondo completo",
    "D-01": "Programmi che servono", "D-02": "Impostazioni del sistema che servono", "D-03": "Pacchetti con versione non bloccata", "D-04": "Siti Internet usati",
    "W-01": "Comandi che su Windows richiedono Git Bash", "W-02": "Percorsi pensati per Mac o Linux",
    "L-01": "Licenza non nota", "L-02": "Licenza diversa da quella del repository", "L-03": "Crediti agli autori (file NOTICE)",
    "S-01": "Istruzioni nascoste che comandano Claude", "S-02": "Invio di dati all'esterno", "S-03": "Password o chiave scritta in chiaro",
    "S-04": "Cerca di darsi i permessi da solo", "S-05": "Comandi che possono cancellare dati", "S-06": "Cambia le impostazioni di Claude Code",
    "S-07": "Codice nascosto o illeggibile", "S-08": "Scarica un programma e lo avvia", "S-09": "Accede a tutto il disco o alla tua cartella personale",
    "R-01": "Contenuto identico", "R-02": "Testo molto simile", "R-03": "Stesso nome", "R-04": "Descrizioni quasi uguali",
    "C-01": "Istruzioni opposte", "C-02": "Azioni automatiche sullo stesso evento",
  } as Record<string, string>,
  permAction: {
    read: "Leggere file", write: "Scrivere file", execute: "Avviare programmi", network: "Usare Internet", secrets: "Usare password o chiavi", account: "Usare un tuo account", admin: "Permessi di amministratore",
  } as Record<string, string>,
};

export function label(map: Record<string, string>, key: string | null | undefined): string {
  if (!key || key === "unknown") return map["unknown"] ?? t.unknown;
  return map[key] ?? key;
}

export function when(iso: string | null | undefined): string {
  if (!iso) return "mai";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString("it-IT", { dateStyle: "medium", timeStyle: "short" });
}

export function size(bytes: number): string {
  if (bytes < 1024) return `${bytes} byte`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} kB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}
