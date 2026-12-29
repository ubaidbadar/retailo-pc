import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

export const root = fileURLToPath(new URL('..', import.meta.url));

/** The one place that says which store server this Windows app is for (store.config.json). */
export default function readConfig() {
  const { server, name } = JSON.parse(readFileSync(root + 'store.config.json', 'utf8'));
  const url = new URL(server);
  if (url.protocol !== 'https:' || url.pathname !== '/' || url.port) throw new Error('store.config.json: "server" must be a plain https address, like https://store.example.com');
  if (!name?.trim()) throw new Error('store.config.json: "name" is empty');
  if (url.host === 'store.example.com') console.warn('store.config.json still has the example address. The app will not find a server.');
  return { server: url.origin, host: url.host, name: name.trim() };
}
