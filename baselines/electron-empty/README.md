# Baseline: an empty Electron window

One window showing the word "Hello". No framework, no dependencies besides
Electron itself. It exists so CI can weigh it with onemeg and publish the
number next to Jot's.

```
npm install
onemeg weigh node_modules/electron/dist/electron.exe --ship node_modules/electron/dist -- .
```
