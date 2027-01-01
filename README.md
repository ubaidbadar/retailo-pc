# Retailo PC

The Windows app for a store's counter, stock, purchases, khata and cash book, made from Restora. It is the same app as [retailo-web](https://github.com/ubaidbadar/retailo-web) inside a Windows window, printing straight to Windows printers. Phones and other computers can print on it too, while the app is open there.

The server is [retailo-backend](https://github.com/ubaidbadar/retailo-backend).

Like Restora's desktop app, this repository carries its own copy of the web UI in `web/`, so it builds on its own. When the web app changes, copy the change into `web/` here too.

## Make the installer

1. In `store.config.json`, set `server` (the API's address), `website` (the web app's address) and `name`.
2. On GitHub: Actions › **Windows app** › Run workflow. Download the installer from the finished run.

On a Windows computer with Node 24 and Rust: `yarn install` in `web`, then `npm run build` here.

The installer is not signed, so Windows asks before the first start. Choose the receipt printer in Settings › Printing.

## Developers

```bash
npm run ui && npm test   # build the UI into dist/, then the Windows side's tests
```
