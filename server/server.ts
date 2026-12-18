// Сервер универсального моста к Figma. Не знает ни про Figma, ни про проекты:
// передаёт JSON между агентом и плагином.
//
// Плагин внутри Figma не принимает входящих соединений, поэтому сам приходит за
// заданиями (долгий опрос). Снаружи это скрыто: POST /call блокируется до ответа.
//
//   GET  /ping              жив ли мост, виден ли плагин, какой файл открыт (без токена)
//   POST /call              {op, args, timeout?} → результат плагина
//   POST /enqueue           {op, args} → {id}, для долгих заданий
//   GET  /result/{id}       результат или {pending: true}
//   GET  /next?wait=25      [плагин] следующее задание
//   POST /result            [плагин] ответ на задание
//   POST /hello             [плагин] сведения об открытом файле
//
// Запуск: node server/server.ts   (Node ≥ 22.18 запускает TypeScript сам)

import { createServer } from 'node:http';
import type { IncomingMessage, ServerResponse } from 'node:http';
import { randomBytes } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync, chmodSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

type Job = { id: string; op: string; args: unknown };
type Result = { id: string; ok: boolean; result?: unknown; error?: string };

const HOST = process.env.BRIDGE_HOST ?? '127.0.0.1';
const PORT = Number(process.env.BRIDGE_PORT ?? 8788);
const HERE = dirname(fileURLToPath(import.meta.url));
const TOKEN_FILE = process.env.BRIDGE_TOKEN_FILE ?? join(HERE, '..', '.bridge-token');
const MAX_BODY = 256 * 1024 * 1024;

let TOKEN: string;
if (existsSync(TOKEN_FILE)) {
  TOKEN = readFileSync(TOKEN_FILE, 'utf8').trim();
} else {
  TOKEN = randomBytes(4).toString('hex');
  writeFileSync(TOKEN_FILE, TOKEN);
  chmodSync(TOKEN_FILE, 0o600);
}

// Каждый запущенный плагин (по одному на открытый файл) — отдельная сессия со своей очередью.
type Session = { id: string; hello: any; seen: number; jobs: Job[]; waiter: ((j: Job | null) => void) | null };
const sessions = new Map<string, Session>();
const results = new Map<string, Result>();
const waiters = new Map<string, (r: Result) => void>();   // синхронные /call
const jobMeta = new Map<string, { s: Session; op: string }>();   // чей ответ и на какую операцию
const ALIVE_MS = 40_000;

function session(id: string): Session {
  let s = sessions.get(id);
  if (!s) { s = { id, hello: null, seen: 0, jobs: [], waiter: null }; sessions.set(id, s); }
  return s;
}
const alive = () => [...sessions.values()].filter((s) => Date.now() - s.seen < ALIVE_MS);
const describe = (s: Session) => ({ session: s.id, file: s.hello?.file?.name ?? null,
  page: s.hello?.file?.currentPage ?? null, alive: Date.now() - s.seen < ALIVE_MS });

/** Куда отправить задание: явно названный файл (id или часть названия) или единственный подключённый. */
function pick(want?: string): { s?: Session; error?: string; list?: unknown[] } {
  const list = alive();
  if (want) {
    const w = want.toLowerCase();
    const hit = list.filter((x) => x.id === want || (x.hello?.file?.name ?? '').toLowerCase().includes(w));
    if (hit.length === 1) return { s: hit[0] };
    return { error: hit.length ? `под «${want}» подходит несколько файлов` : `нет подключённого файла «${want}»`, list: list.map(describe) };
  }
  if (list.length === 1) return { s: list[0] };
  if (!list.length) return { error: 'плагин не подключён: откройте нужный файл в Figma и запустите «Figma Bridge»' };
  return { error: 'на связи несколько файлов — укажите session (id или часть названия)', list: list.map(describe) };
}

const send = (res: ServerResponse, code: number, body: unknown) => {
  const data = Buffer.from(JSON.stringify(body));
  res.writeHead(code, {
    'content-type': 'application/json; charset=utf-8',
    'content-length': data.length,
    'access-control-allow-origin': '*',
    'access-control-allow-headers': 'content-type, x-token',
    'access-control-allow-methods': 'GET, POST, OPTIONS',
  });
  res.end(data);
};

const readBody = (req: IncomingMessage): Promise<any> =>
  new Promise((resolve, reject) => {
    const chunks: Buffer[] = [];
    let size = 0;
    req.on('data', (c: Buffer) => {
      size += c.length;
      if (size > MAX_BODY) { reject(new Error('слишком большой запрос')); req.destroy(); return; }
      chunks.push(c);
    });
    req.on('end', () => {
      try { resolve(JSON.parse(Buffer.concat(chunks).toString() || '{}')); } catch (e) { reject(e); }
    });
    req.on('error', reject);
  });

function enqueue(s: Session, job: Job) {
  if (s.waiter) { const w = s.waiter; s.waiter = null; w(job); } else s.jobs.push(job);
}

function nextJob(s: Session, waitSec: number, isGone: () => boolean): Promise<Job | null> {
  const ready = s.jobs.shift();
  if (ready) return Promise.resolve(ready);
  return new Promise((resolve) => {
    const done = (j: Job | null) => { clearTimeout(timer); clearInterval(watch); resolve(j); };
    const timer = setTimeout(() => { if (s.waiter === done) s.waiter = null; done(null); }, waitSec * 1000);
    const watch = setInterval(() => { if (isGone()) { if (s.waiter === done) s.waiter = null; done(null); } }, 1000);
    // Если этот же плагин пришёл второй раз (старый запрос завис), отпускаем прежний.
    if (s.waiter) s.waiter(null);
    s.waiter = done;
  });
}

const server = createServer(async (req, res) => {
  const url = new URL(req.url ?? '/', 'http://x');
  const path = url.pathname;
  if (req.method === 'OPTIONS') return send(res, 204, {});

  if (req.method === 'GET' && path === '/ping') {
    const list = alive();
    return send(res, 200, {
      ok: true, pluginAlive: list.length > 0,
      pluginSeen: Math.max(0, ...[...sessions.values()].map((x) => x.seen)) / 1000,
      file: list.length === 1 ? (list[0].hello?.file ?? null) : null,
      sessions: [...sessions.values()].map(describe),
    });
  }
  if (req.headers['x-token'] !== TOKEN) return send(res, 403, { error: 'bad token' });

  try {
    if (req.method === 'GET') {
      if (path === '/sessions') return send(res, 200, [...sessions.values()].map(describe));
      if (path === '/next') {
        const wait = Math.min(55, Number(url.searchParams.get('wait') ?? 25));
        const sess = session(url.searchParams.get('sid') ?? 'default');
        sess.seen = Date.now();
        let gone = false;
        res.on('close', () => { gone = true; });
        const job = await nextJob(sess, wait, () => gone);
        sess.seen = Date.now();
        if (job && gone) { sess.jobs.unshift(job); return; }   // не доставлено — вернуть в очередь
        return send(res, 200, job ?? {});
      }
      if (path.startsWith('/result/')) {
        return send(res, 200, results.get(path.split('/').pop()!) ?? { pending: true });
      }
      return send(res, 404, { error: 'not found' });
    }

    const body = await readBody(req);
    if (path === '/enqueue' || path === '/call') {
      const target = pick(body.session);
      if (!target.s) return send(res, path === '/call' ? 409 : 409, { ok: false, error: target.error, sessions: target.list });
      const id: string = body.id ?? randomBytes(6).toString('hex');
      const job: Job = { id, op: body.op, args: body.args ?? {} };
      jobMeta.set(id, { s: target.s, op: job.op });
      console.log(`→ ${id}: ${job.op} [${target.s.hello?.file?.name ?? target.s.id}]`);
      if (path === '/enqueue') { enqueue(target.s, job); return send(res, 200, { id }); }
      const timeoutMs = Number(body.timeout ?? 180) * 1000;
      const answer = new Promise<Result | null>((resolve) => {
        const timer = setTimeout(() => { waiters.delete(id); resolve(null); }, timeoutMs);
        waiters.set(id, (r) => { clearTimeout(timer); resolve(r); });
      });
      enqueue(target.s, job);
      const r = await answer;
      if (!r) {
        return send(res, 504, { id, ok: false, error: 'плагин не ответил: открыт ли он в Figma и подключён ли' });
      }
      return send(res, 200, r);
    }
    if (path === '/result') {
      const r = body as Result;
      const meta = jobMeta.get(r.id);
      if (meta) {
        jobMeta.delete(r.id);
        // ответ на hello — свежие сведения о файле этой сессии
        if (meta.op === 'hello' && r.ok && r.result) meta.s.hello = { ...(meta.s.hello ?? {}), ...(r.result as object) };
      }
      const w = waiters.get(r.id);
      if (w) { waiters.delete(r.id); w(r); } else results.set(r.id, r);
      console.log(`← ${r.id}: ${r.ok ? 'ok' : 'ОШИБКА ' + String(r.error ?? '').slice(0, 120)}`);
      return send(res, 200, { ok: true });
    }
    if (path === '/hello') { const x = session(body.sid ?? 'default'); x.hello = body; x.seen = Date.now(); return send(res, 200, { ok: true }); }
    return send(res, 404, { error: 'not found' });
  } catch (e) {
    return send(res, 400, { error: String((e as Error).message ?? e) });
  }
});

server.listen(PORT, HOST, () => {
  console.log(`Мост слушает http://${HOST}:${PORT}`);
  console.log(`Токен для плагина: ${TOKEN}`);
});
