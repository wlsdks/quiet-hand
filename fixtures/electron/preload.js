const { contextBridge, ipcRenderer } = require("electron");
contextBridge.exposeInMainWorld("report", (s) => ipcRenderer.send("report", s));
