// Ponte minimo e tipizzato (vedi src/types.ts): il renderer non ha accesso a Node.
'use strict';
const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('plutonio', {
  search: (query) => ipcRenderer.invoke('search', query),
  runTool: (name) => ipcRenderer.invoke('run_tool', name),
  benchMode: () => ipcRenderer.invoke('bench_mode'),
  markReady: () => ipcRenderer.invoke('mark_ready'),
  benchDone: (results) => ipcRenderer.invoke('bench_done', results),
});
