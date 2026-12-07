// Prova usa-e-getta (Fase 0): shell Electron con SQLite FTS5 (node:sqlite) e processi esterni ammessi da elenco.
'use strict';
const processStartEpochMs = Date.now() - process.uptime() * 1000;

const { app, BrowserWindow, ipcMain } = require('electron');
const path = require('node:path');
const fs = require('node:fs');
const os = require('node:os');
const { execFile } = require('node:child_process');
const { DatabaseSync } = require('node:sqlite');

/** Unici programmi che il renderer può far avviare (sempre e solo con `--version`). */
const ALLOWED_PROGRAMS = ['git', 'claude'];

/** Vocabolario identico a tauri-app/src-tauri/src/main.rs. */
const WORDS = [
  'plugin', 'skill', 'agente', 'memoria', 'orchestratore', 'sicurezza', 'permesso', 'catalogo',
  'versione', 'manifest', 'hook', 'server', 'strumento', 'progetto', 'analisi', 'verifica',
  'conflitto', 'duplicato', 'compatibile', 'installazione', 'rimozione', 'aggiornamento', 'licenza', 'fonte',
  'repository', 'documento', 'ricerca', 'indice', 'grafo', 'nodo', 'relazione', 'evento',
  'workflow', 'prompt', 'contesto', 'modello', 'risposta', 'domanda', 'utente', 'sessione',
  'profilo', 'configurazione', 'cartella', 'file', 'percorso', 'comando', 'processo', 'risultato',
  'errore', 'avviso', 'registro', 'audit', 'policy', 'rischio', 'sandbox', 'rete',
  'token', 'costo', 'tempo', 'qualita', 'test', 'prova', 'dati', 'schema',
];

const bi = process.argv.indexOf('--bench');
const benchOut = bi >= 0 ? process.argv[bi + 1] : null;
let readyEpochMs = null;

function buildDb() {
  const dir = process.env.PLUTONIO_DB_DIR || os.tmpdir();
  fs.mkdirSync(dir, { recursive: true });
  const p = path.join(dir, 'shellcmp-electron.db');
  for (const s of ['', '-wal', '-shm']) fs.rmSync(p + s, { force: true });
  const db = new DatabaseSync(p);
  db.exec('PRAGMA journal_mode=WAL; CREATE VIRTUAL TABLE docs USING fts5(title, body);');
  const ins = db.prepare('INSERT INTO docs(rowid, title, body) VALUES (?, ?, ?)');
  let x = 2463534242; // xorshift32, stesso seme di Tauri
  db.exec('BEGIN');
  for (let i = 1; i <= 2000; i++) {
    const w = [];
    for (let k = 0; k < 30; k++) {
      x ^= x << 13; x >>>= 0;
      x ^= x >>> 17;
      x ^= x << 5; x >>>= 0;
      w.push(WORDS[x % 64]);
    }
    ins.run(i, `Documento ${i}`, w.join(' '));
  }
  db.exec('COMMIT');
  return db;
}

/** Ogni parola diventa una stringa FTS5 tra virgolette: nessuna sintassi FTS dall'utente. */
function ftsQuery(q) {
  return q.split(/\s+/).filter(Boolean).map((t) => `"${t.replaceAll('"', '""')}"`).join(' ');
}

const t0 = performance.now();
const db = buildDb();
const dbInitMs = performance.now() - t0;
const countStmt = db.prepare('SELECT count(*) AS n FROM docs WHERE docs MATCH ?');
const searchStmt = db.prepare(
  "SELECT rowid AS id, title, snippet(docs, 1, '[', ']', '…', 10) AS snippet FROM docs WHERE docs MATCH ? ORDER BY rank LIMIT 20",
);

ipcMain.handle('search', (_e, query) => {
  if (typeof query !== 'string') throw new Error('query non valida');
  const t = performance.now();
  const m = ftsQuery(query);
  if (!m) return { hits: [], total: 0, backendMs: 0 };
  const total = Number(countStmt.get(m).n);
  const hits = searchStmt.all(m).map((r) => ({ id: Number(r.id), title: r.title, snippet: r.snippet }));
  return { hits, total, backendMs: performance.now() - t };
});

ipcMain.handle('run_tool', (_e, name) => {
  if (!ALLOWED_PROGRAMS.includes(name)) throw new Error(`programma non ammesso: ${name}`);
  const t = performance.now();
  return new Promise((resolve) => {
    execFile(name, ['--version'], { windowsHide: true, timeout: 30000 }, (err, stdout, stderr) => {
      resolve({
        program: name,
        ok: !err,
        exitCode: err ? (typeof err.code === 'number' ? err.code : null) : 0,
        stdout: String(stdout),
        stderr: String(stderr) || (err ? String(err.message) : ''),
        backendMs: performance.now() - t,
      });
    });
  });
});

ipcMain.handle('bench_mode', () => benchOut !== null);
ipcMain.handle('mark_ready', () => { readyEpochMs = Date.now(); });
ipcMain.handle('bench_done', (_e, results) => {
  if (benchOut) {
    const v = { shell: 'electron', processStartEpochMs, readyEpochMs, dbInitMs, results };
    fs.writeFileSync(benchOut, JSON.stringify(v, null, 2));
  }
  setImmediate(() => app.exit(0));
});

app.whenReady().then(() => {
  const win = new BrowserWindow({
    width: 900,
    height: 640,
    title: 'PLUTONIO – prova Electron',
    webPreferences: {
      preload: path.join(__dirname, 'preload.js'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
    },
  });
  win.removeMenu();
  win.loadFile(path.join(__dirname, 'dist', 'index.html'));
});

app.on('window-all-closed', () => app.quit());
