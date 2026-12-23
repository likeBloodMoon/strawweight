// The smallest honest Electron app: one window, one line of text, nothing else.
const { app, BrowserWindow } = require('electron');

app.whenReady().then(() => {
  const win = new BrowserWindow({ width: 560, height: 640 });
  win.loadFile('index.html');
});

app.on('window-all-closed', () => app.quit());
