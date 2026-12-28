const { app, BrowserWindow, ipcMain, screen } = require("electron");
const { writeFileSync } = require("node:fs");
app.setActivationPolicy?.("accessory");
app.whenReady().then(() => {
  ipcMain.on("report", (_, s) => writeFileSync(process.env.STATE, s));
  const { width } = screen.getPrimaryDisplay().bounds;
  const win = new BrowserWindow({ show: false, x: width - 3, y: 100, width: 700, height: 600, webPreferences: { preload: __dirname + "/preload.js" } });
  win.loadFile(process.env.PAGE); win.showInactive();
  process.on("SIGUSR2", () => win.minimize());
});
