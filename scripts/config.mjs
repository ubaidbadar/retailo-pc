import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

export const root = fileURLToPath(new URL('..', import.meta.url));

/** The one place that says which server and website this Windows app is for (store.config.json). */
export default function readConfig() {
  const { server, website, name } = JSON.parse(readFileSync(root + 'store.config.json', 'utf8'));
  const address = (value, field) => {
    const url = new URL(value);
    if (url.protocol !== 'https:' || url.pathname !== '/' || url.port) throw new Error(`store.config.json: "${field}" must be a plain https address, like https://store.example.com`);
    return url;
  };
  const api = address(server, 'server');
  // The server only accepts "desktop." before the website's address, so the two are given separately.
  const site = address(website, 'website');
  if (!name?.trim()) throw new Error('store.config.json: "name" is empty');
  if (api.host === 'store.example.com') console.warn('store.config.json still has the example address. The app will not find a server.');
  return { server: api.origin, website: site.origin, name: name.trim() };
}
