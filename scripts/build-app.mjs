/** Compiles the Windows app around dist/ and makes its installer, with the store's own name. Runs on Windows. */
import { execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import readConfig, { root } from './config.mjs';

const { name } = readConfig();
const extra = join(root, 'src-tauri/target.conf.json');
writeFileSync(extra, JSON.stringify({ productName: name }));
execFileSync('npx', ['--yes', '@tauri-apps/cli@2.12.0', 'build', '--config', extra], { cwd: root, stdio: 'inherit', shell: true });
