/**
 * Builds the app from ./web into dist/, in one file: the window must open without internet, so the script and the styles
 * are written into index.html and nothing is fetched to start.
 */
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import readConfig, { root } from './config.mjs';

const { server, website, name } = readConfig();
const web = join(root, 'web');
execFileSync(process.execPath, [join(web, 'node_modules/vite/bin/vite.js'), 'build'], {
  cwd: web,
  stdio: 'inherit',
  env: { ...process.env, STORE_DESKTOP_BUNDLE: '1', VITE_API_URL: server, VITE_APP_URL: website, VITE_APP_NAME: name },
});

const page = join(root, 'dist/index.html');
let html = readFileSync(page, 'utf8');
const scripts = [...html.matchAll(/<script\b[^>]*\bsrc="(\/assets\/[^"]+\.js)"[^>]*><\/script>/g)];
const styles = [...html.matchAll(/<link\b[^>]*\bhref="(\/assets\/[^"]+\.css)"[^>]*>/g)];
if (scripts.length !== 1 || styles.length !== 1) throw new Error(`Expected one script and one stylesheet, found ${scripts.length} and ${styles.length}`);
// The replacements are functions: the code has "$&" in it, which a plain replacement string would act on.
const [[scriptTag, script]] = scripts;
const [[styleTag, style]] = styles;
html = html.replace(scriptTag, () => `<script type="module">${readFileSync(join(root, 'dist', script), 'utf8').replace(/<\/script/gi, '<\\/script')}</script>`);
html = html.replace(styleTag, () => `<style>${readFileSync(join(root, 'dist', style), 'utf8').replace(/<\/style/gi, '<\\/style')}</style>`);
writeFileSync(page, html);
console.log(`dist/index.html is complete (${Math.round(Buffer.byteLength(html) / 1024)} KB), for ${server}`);
