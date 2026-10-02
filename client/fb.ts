// Клиент универсального моста к Figma. Не знает про проекты.
//
//   import { call, batch, exportNode } from './fb.ts';
//   await call('find', { scope: 'file', types: ['PAGE'] });
//
// Консоль:
//   node client/fb.ts ping | sessions | hello          (--file <часть названия> — выбрать файл)
//   node client/fb.ts call find '{"scope":"file","types":["PAGE"]}'
//   node client/fb.ts tree id:12:34 --depth 3
//   node client/fb.ts export id:12:34 out.png --scale 2
//   node client/fb.ts checkpoint "перед сборкой"

import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const URL_BASE = process.env.FIGMA_BRIDGE ?? 'http://127.0.0.1:8788';
const TOKEN_FILE = process.env.BRIDGE_TOKEN_FILE ?? join(HERE, '..', '.bridge-token');

export class BridgeError extends Error {}

const token = () => {
  try { return readFileSync(TOKEN_FILE, 'utf8').trim(); }
  catch { throw new BridgeError('нет токена: запустите server/server.ts, он его создаст'); }
};

async function req(path: string, payload?: unknown, timeoutMs = 200_000): Promise<any> {
  try {
    const r = await fetch(URL_BASE + path, {
      method: payload === undefined ? 'GET' : 'POST',
      headers: { 'x-token': token(), 'content-type': 'application/json' },
      body: payload === undefined ? undefined : JSON.stringify(payload),
      signal: AbortSignal.timeout(timeoutMs),
    });
    return await r.json();
  } catch (e) {
    if (e instanceof BridgeError) throw e;
    throw new BridgeError(`мост недоступен (${URL_BASE}): ${(e as Error).message}. Запущен ли server/server.ts?`);
  }
}

export const ping = () => req('/ping');
export const sessions = () => req('/sessions');

// Какой из открытых файлов трогаем: имя (или его часть) или id сессии. Если файл один — не нужен.
let SESSION: string | undefined = process.env.FIGMA_SESSION;
export const use = (file?: string) => { SESSION = file; };

/** Выполнить операцию плагина; ошибка плагина — исключение. */
export async function call(op: string, args: object = {}, timeoutSec = 180): Promise<any> {
  const r = await req('/call', { op, args, timeout: timeoutSec, session: SESSION }, (timeoutSec + 15) * 1000);
  if (!r.ok) {
    const list = r.sessions ? '\nНа связи: ' + r.sessions.map((x: any) => `${x.file ?? x.session} (${x.session})`).join('; ') : '';
    throw new BridgeError((r.error ?? 'неизвестная ошибка') + list);
  }
  return r.result;
}

export const batch = (steps: object[], opts: { atomic?: boolean; quiet?: boolean } = {}) =>
  call('batch', { steps, ...opts });

export async function exportNode(target: string, path: string, scale = 1, format = 'PNG') {
  const res = await call('export', { target, scale, format });
  const b = res[0].bytes;
  writeFileSync(path, Buffer.from(typeof b === 'string' ? b : b.$bytes, 'base64'));
  return path;
}

// ── консоль ─────────────────────────────────────────────────────
async function cli(argv: string[]) {
  const si = argv.indexOf('--file');
  if (si >= 0) { use(argv[si + 1]); argv.splice(si, 2); }
  const [cmd, ...rest] = argv;
  const opt = (name: string, d: string) => { const i = rest.indexOf(name); return i >= 0 ? rest[i + 1] : d; };
  let out: unknown;
  if (cmd === 'ping') out = await ping();
  else if (cmd === 'sessions') out = await sessions();
  else if (cmd === 'hello') out = await call('hello');
  else if (cmd === 'call') out = await call(rest[0], JSON.parse(rest[1] ?? '{}'));
  else if (cmd === 'tree') out = await call('tree', { target: rest[0] && !rest[0].startsWith('--') ? rest[0] : 'page', depth: Number(opt('--depth', '2')) });
  else if (cmd === 'export') out = { saved: await exportNode(rest[0], rest[1], Number(opt('--scale', '1')), opt('--format', 'PNG')) };
  else if (cmd === 'checkpoint') out = await call('checkpoint', { title: rest[0] });
  else { console.error('команды: ping | hello | call <op> [json] | tree [цель] | export <цель> <файл> | checkpoint <название>'); process.exit(2); }
  console.log(JSON.stringify(out, null, 1));
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  cli(process.argv.slice(2)).catch((e) => { console.error('Ошибка:', e.message); process.exit(1); });
}
