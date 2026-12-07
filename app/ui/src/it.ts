// Testi dell'interfaccia in italiano. Tenerli qui permette di aggiungere altre lingue.
export const t = {
  nav: { home: "Inizio", builder: "Crea", import: "Importa", sources: "Sorgenti", catalog: "Catalogo", installed: "Installati", programs: "Altri programmi", collections: "Raccolte", automations: "Automazioni", projects: "Progetti", tasks: "Compiti", brain: "Second Brain", checks: "Verifiche", data: "Impostazioni e dati", audit: "Registro attività" },
  unknown: "non noto",
  origin: {
    extracted: "letto dalla fonte",
    declared: "dichiarato dall'autore",
    inferred: "dedotto da Plutonio",
    user: "inserito da te",
    none: "origine non indicata",
  } as Record<string, string>,
  type: {
    skill: "Skill", rule_context: "Regola di contesto", agent: "Agent", plugin: "Plugin", mcp_server: "Server MCP",
    hook: "Hook", command: "Comando", workflow: "Workflow", cli_tool: "Strumento da riga di comando",
    framework_sdk: "Framework o SDK", connector_service: "Connettore", runtime_host: "Runtime", model: "Modello",
    documentation: "Documentazione", output_style: "Stile di output", lsp_server: "Server LSP", monitor: "Monitor",
    executable: "Eseguibile", unknown: "Tipo non noto",
  } as Record<string, string>,
  state: {
    discovered: "Scoperto", imported: "Importato", parsed: "Letto", analyzing: "In analisi", reviewed: "Analizzato",
    approved: "Approvato", restricted: "Approvato con limiti", rejected: "Rifiutato",
  } as Record<string, string>,
  trust: {
    untrusted: "Non verificato", reviewed: "Controllato", trusted_source: "Fonte fidata", generated_by_plutonio: "Creato da Plutonio",
  } as Record<string, string>,
  portability: {
    host_specific: "Solo per un host", cross_agent: "Per più agenti", multi_host_declared: "Più host dichiarati", unknown: "Non nota",
  } as Record<string, string>,
  role: {
    agent_harness: "Struttura dell'agente", cross_cutting: "Trasversale", domain: "Di dominio", host_specific: "Specifico dell'host", integration: "Integrazione",
  } as Record<string, string>,
  profile: {
    assisted: "Assistito",
    balanced: "Bilanciato",
    controlled_autonomy: "Autonomo controllato",
  } as Record<string, string>,
  profileHelp: {
    assisted: "Plutonio legge e analizza; ogni modifica la chiede a te.",
    balanced: "Plutonio prepara e analizza da solo; installazioni, permessi e costi li chiede a te.",
    controlled_autonomy: "Plutonio installa da solo ciò che è già approvato e senza codice eseguibile; il resto lo chiede a te.",
  } as Record<string, string>,
  action: {
    "store.created": "Archivio creato", "store.migration": "Dati aggiornati a una nuova versione",
    "catalog.loaded": "Componenti caricati da file", "component.archived": "Componente archiviato",
    "project.created": "Progetto creato", "project.updated": "Progetto modificato", "project.archived": "Progetto archiviato",
    "settings.changed": "Impostazione cambiata", "backup.created": "Backup creato", "backup.restore": "Ripristino di un backup",
    "approval.decided": "Decisione su una richiesta di conferma",
    "import.previewed": "Anteprima di un'importazione", "import.started": "Importazione avviata",
    "import.completed": "Importazione conclusa", "import.failed": "Importazione non riuscita", "import.cancelled": "Importazione annullata",
    "source.checked": "Controllo degli aggiornamenti", "finding.status_changed": "Segnalazione rivista", "component.roles_changed": "Ruoli corretti a mano",
    "verification.started": "Verifica avviata", "verification.completed": "Verifica conclusa",
    "verification.cancelled": "Verifica annullata", "verification.failed": "Verifica non riuscita",
    "component.decided": "Decisione su un componente",
    "builder.package_saved": "Pacchetto generato salvato nel catalogo", "builder.package_exported": "Pacchetto generato esportato",
    "install.planned": "Operazione su Claude Code preparata", "install.approval": "Conferma di un'operazione su Claude Code",
    "install.confirmation_required": "Operazione in attesa della tua conferma", "install.refused": "Installazione rifiutata",
    "install.installed": "Installato in Claude Code", "install.disabled": "Disattivato in Claude Code", "install.removed": "Rimosso da Claude Code",
    "install.failed": "Operazione su Claude Code non riuscita", "install.rolled_back": "Operazione annullata, tutto come prima",
    "install.recovery_required": "Operazione annullata in parte: serve un tuo intervento", "install.health_check": "Controllo di un plugin installato",
    "install.package_prepared": "Componente preparato per l'installazione",
  } as Record<string, string>,
  outcome: { ok: "Riuscito", denied: "Non autorizzato", failed: "Non riuscito" } as Record<string, string>,
  installAction: {
    install: "Installa", update: "Aggiorna", enable: "Riattiva", disable: "Disattiva", remove: "Rimuovi", rollback_version: "Torna alla versione precedente",
  } as Record<string, string>,
  installReason: {
    install: "Il profilo di autonomia in vigore chiede la tua conferma per questa azione.",
    first_install: "È la prima installazione: Plutonio aggiunge il suo elenco di plugin alle impostazioni di Claude Code.",
    new_permission: "Questa versione chiede permessi nuovi rispetto a quella installata.",
    remove: "Rimuovere toglie il plugin da Claude Code.",
    rollback_version: "Tornare alla versione precedente sostituisce quella attuale.",
    restore_settings: "Verrebbe ripristinato un file di impostazioni dalla copia di sicurezza.",
    manual_change: "Alcuni file installati da Plutonio sono stati modificati a mano.",
  } as Record<string, string>,
  installStep: {
    write_marketplace_files: "Copia dei file nella cartella di Plutonio", update_marketplace_index: "Aggiornamento dell'elenco di Plutonio",
    marketplace_add: "Aggiunta dell'elenco di Plutonio a Claude Code", plugin_install: "Installazione in Claude Code",
    plugin_update: "Aggiornamento in Claude Code", plugin_enable: "Riattivazione in Claude Code", plugin_disable: "Disattivazione in Claude Code",
    plugin_uninstall: "Disinstallazione da Claude Code", remove_marketplace_files: "Cancellazione dei file di Plutonio", marketplace_remove: "Rimozione dell'elenco di Plutonio",
  } as Record<string, string>,
  installStepStatus: {
    pending: "non eseguito", ok: "fatto", failed: "non riuscito", compensated: "annullato", compensation_failed: "non annullato", skipped: "saltato",
  } as Record<string, string>,
  installState: {
    installed: "Attivo", disabled: "Disattivato", removed: "Rimosso", failed: "Non riuscito, nulla è cambiato",
    rolled_back: "Non riuscito: tutto è tornato come prima", recovery_required: "Non riuscito: serve un tuo intervento",
  } as Record<string, string>,
  installCheck: {
    listed: "Claude Code lo elenca", version: "Versione giusta", enabled_state: "Attivo o no come previsto", components: "Componenti presenti",
    marketplace_hashes: "File non modificati", settings_equivalent: "Impostazioni come previsto",
  } as Record<string, string>,
  fileChange: { added: "nuovo", changed: "modificato", removed: "tolto", unchanged: "uguale" } as Record<string, string>,
  actor: { user: "Tu", plutonio: "Plutonio", adapter: "Adapter" } as Record<string, string>,
  surface: {
    hook: "Hook", script: "Script", mcp_command: "Comando di un server MCP", monitor: "Monitor in background",
    bin: "Eseguibile", install_script: "Script di installazione", package_lifecycle: "Script del pacchetto",
  } as Record<string, string>,
  sourceKind: { github: "GitHub", local_dir: "Cartella", archive: "File .zip", generated: "Creato da Plutonio" } as Record<string, string>,
  builderStatus: {
    understanding: "Sta capendo", asking: "Aspetta la tua risposta", spec_ready: "Richiesta chiara", planning: "Prepara il piano",
    plan_ready: "Piano pronto", generating: "Sta costruendo", verifying: "Sta verificando", done: "Pacchetto pronto",
    failed: "Interrotta", cancelled: "Fermata da te",
  } as Record<string, string>,
  buildMode: {
    find: "Basta un componente che c'è già", configure: "Si adatta un componente che c'è già", compose: "Si uniscono componenti che ci sono già",
    generate: "Si crea da zero", hybrid: "Si riusano componenti e si crea il resto",
  } as Record<string, string>,
  verifyStatus: { pending: "Verifica in corso", ready: "Pronto", ready_with_limits: "Pronto, con limiti", failed: "Non ha superato la verifica" } as Record<string, string>,
  verifyStatusHelp: {
    pending: "",
    ready: "Tutti i controlli sono passati. Puoi salvarlo nel catalogo o esportarlo.",
    ready_with_limits: "Si può usare, ma qualche controllo ha dato condizioni o non si è potuto fare: leggi i dettagli qui sotto.",
    failed: "Non si salva e non si esporta. Leggi il motivo qui sotto e prova a riformulare la richiesta.",
  } as Record<string, string>,
  checkStatus: { ok: "Passato", limits: "Con limiti", not_verified: "Non fatto", failed: "Non passato", unsupported: "Non previsto" } as Record<string, string>,
  provenance: { original: "Copiato dal catalogo, senza modifiche", derived: "Derivato", generated: "Scritto da Plutonio con Claude" } as Record<string, string>,
  rule: {
    prompt_injection: "Istruzioni che cercano di comandare l'agente",
    data_exfiltration: "Possibile invio di dati all'esterno",
    plaintext_credential: "Credenziale scritta in chiaro",
    unpinned_version: "Versione non fissata",
    install_script: "Script di installazione",
    path_escape: "Percorso che esce dalla cartella",
    unreadable_format: "File non leggibile",
    license_conflict: "Licenze in conflitto",
    ignored_by_host: "File che Claude Code non carica",
    external_source_not_fetched: "Sorgente esterna non scaricata",
  } as Record<string, string>,
  severity: { high: "Alta", medium: "Media", low: "Bassa", info: "Informativa" } as Record<string, string>,
  findingStatus: { open: "Da vedere", seen: "Vista", false_positive: "Falso allarme" } as Record<string, string>,
  fileRole: { definition: "definizione", manifest: "manifest", support: "file di supporto", script: "script", reference: "riferimento" } as Record<string, string>,
  phase: {
    avvio: "Avvio", scaricamento: "Scaricamento da GitHub", inventario: "Elenco dei file", riconoscimento: "Riconoscimento dei componenti",
    salvataggio: "Salvataggio", concluso: "Concluso",
  } as Record<string, string>,
  verdict: {
    compatible: "Compatibile", compatible_with_conditions: "Compatibile con condizioni", redundant: "Doppione",
    conflicting: "In conflitto", not_verifiable: "Non verificabile", blocked: "Bloccato",
    not_audited: "Non ancora verificato", stale: "Da rifare (regole cambiate)",
  } as Record<string, string>,
  verdictHelp: {
    compatible: "Nessun problema trovato dalle regole. Non è una garanzia di sicurezza.",
    compatible_with_conditions: "Funziona solo se sono soddisfatte le condizioni elencate.",
    redundant: "Fa la stessa cosa di un altro componente già nel catalogo.",
    conflicting: "Può entrare in contrasto con un altro componente.",
    not_verifiable: "Le regole non bastano a dire come si comporterà.",
    blocked: "Trovato un problema serio: si può solo rifiutare.",
  } as Record<string, string>,
  effect: {
    info: "Informazione", condition: "Condizione", redundant: "Doppione", conflict: "Conflitto",
    not_verifiable: "Non verificabile", block: "Blocca",
  } as Record<string, string>,
  decision: { approved: "Approvato", restricted: "Approvato con limiti", rejected: "Rifiutato", none: "Non ancora deciso" } as Record<string, string>,
  decideAction: { approved: "Approva", restricted: "Approva con limiti", rejected: "Rifiuta" } as Record<string, string>,
  conditionKind: {
    program: "Programma richiesto", env_var: "Variabile d'ambiente", credential: "Credenziale", package_unpinned: "Pacchetto senza versione fissata",
    network: "Accesso alla rete", windows_shell: "Su Windows serve Git Bash", unix_path: "Percorso Unix", permission: "Permesso",
    configuration: "Configurazione", host_config_change: "Modifica la configurazione dell'host", destructive_command: "Comando distruttivo",
  } as Record<string, string>,
  redistribution: { allowed: "Ridistribuibile", allowed_with_conditions: "Ridistribuibile con condizioni", blocked: "Non ridistribuibile" } as Record<string, string>,
  check: {
    execution_test: "Prova di esecuzione", semantic_comparison: "Confronto del significato", security_guarantee: "Garanzia di sicurezza",
  } as Record<string, string>,
  relation: { duplicates: "Doppione", conflicts_with: "In conflitto", contains: "Contiene" } as Record<string, string>,
  scope: { all: "Tutto il catalogo", source: "Una sorgente", component: "Un componente", unverified: "Solo i non verificati" } as Record<string, string>,
  runStatus: { running: "In corso", completed: "Conclusa", failed: "Non riuscita", cancelled: "Annullata" } as Record<string, string>,
  auditRule: {
    "F-01": "Manifest del plugin leggibile", "F-02": "Percorsi del manifest", "F-03": "Intestazione leggibile", "F-04": "Descrizione presente",
    "F-05": "Agent caricabile", "F-06": "Evento di hook documentato", "F-07": "Tipo di gestore noto", "F-08": "Gestore completo",
    "F-09": "Gestore ammesso all'avvio", "F-10": "Script citati presenti", "F-11": "Server MCP completo", "F-12": "Server MCP caricabile",
    "F-13": "Server LSP completo", "F-14": "Campi sconosciuti", "F-15": "Monitor completo",
    "D-01": "Programmi richiesti", "D-02": "Variabili d'ambiente", "D-03": "Pacchetti senza versione fissata", "D-04": "Domini di rete",
    "W-01": "Shell su Windows", "W-02": "Percorsi Unix",
    "L-01": "Licenza non nota", "L-02": "Licenza diversa dal repository", "L-03": "Attribuzioni del NOTICE",
    "S-01": "Istruzioni che comandano l'agente", "S-02": "Invio di dati all'esterno", "S-03": "Credenziale in chiaro",
    "S-04": "Tentativo di autoapprovazione", "S-05": "Comandi distruttivi", "S-06": "Modifica della configurazione dell'host",
    "S-07": "Codice offuscato", "S-08": "Scarica ed esegue", "S-09": "Accesso alla radice o alla cartella utente",
    "R-01": "Contenuto identico", "R-02": "Testo molto simile", "R-03": "Stesso nome", "R-04": "Descrizioni sovrapposte",
    "C-01": "Istruzioni opposte", "C-02": "Hook sullo stesso evento",
  } as Record<string, string>,
  permAction: {
    read: "Lettura", write: "Scrittura", execute: "Esecuzione", network: "Rete", secrets: "Segreti", account: "Account", admin: "Amministrazione",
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
