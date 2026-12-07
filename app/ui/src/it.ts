// Testi dell'interfaccia in italiano. Tenerli qui permette di aggiungere altre lingue.
export const t = {
  nav: { home: "Inizio", import: "Importa", sources: "Sorgenti", catalog: "Catalogo", projects: "Progetti", data: "Impostazioni e dati", audit: "Registro attività" },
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
  } as Record<string, string>,
  outcome: { ok: "Riuscito", denied: "Non autorizzato", failed: "Non riuscito" } as Record<string, string>,
  actor: { user: "Tu", plutonio: "Plutonio", adapter: "Adapter" } as Record<string, string>,
  surface: {
    hook: "Hook", script: "Script", mcp_command: "Comando di un server MCP", monitor: "Monitor in background",
    bin: "Eseguibile", install_script: "Script di installazione", package_lifecycle: "Script del pacchetto",
  } as Record<string, string>,
  sourceKind: { github: "GitHub", local_dir: "Cartella", archive: "File .zip" } as Record<string, string>,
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
