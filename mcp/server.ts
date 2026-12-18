// MCP-сервер моста к Figma для Claude Code. Без зависимостей: JSON-RPC по stdio.
//
// Ничего нового не умеет — отдаёт агенту операции плагина через готовый client/fb.ts.
// Если мост на 8788 не отвечает (контейнер не запущен), поднимает server/server.ts сам,
// дочерним процессом, и гасит его при выходе. Токен общий: ../.bridge-token.
//
// Запуск: node mcp/server.ts   (Claude Code запускает его сам по .mcp.json)

import { spawn } from 'node:child_process';
import type { ChildProcess } from 'node:child_process';
import { createInterface } from 'node:readline';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { writeFileSync } from 'node:fs';
import { call, ping, use, BridgeError } from '../client/fb.ts';

const HERE = dirname(fileURLToPath(import.meta.url));
const BRIDGE = join(HERE, '..', 'server', 'server.ts');
const MAX_TEXT = 100_000;   // длинные ответы (tree, find) обрезаем, чтобы не забить контекст
const log = (...a: unknown[]) => console.error('[figma-bridge]', ...a);   // stdout занят протоколом

// ── мост: есть — пользуемся, нет — поднимаем ────────────────────
let child: ChildProcess | null = null;

async function bridgeUp(): Promise<boolean> {
  try { return (await ping())?.ok === true; } catch { return false; }
}

async function ensureBridge() {
  if (await bridgeUp()) return;
  if (!child || child.exitCode !== null) {
    log('мост не отвечает, запускаю', BRIDGE);
    child = spawn(process.execPath, [BRIDGE], { stdio: 'ignore' });
    child.on('exit', (code) => { log('мост завершился, код', code); });
  }
  for (let i = 0; i < 25; i++) {
    await new Promise((r) => setTimeout(r, 200));
    if (await bridgeUp()) return;
  }
  throw new BridgeError('не удалось запустить мост (server/server.ts): порт 8788 занят чем-то другим?');
}

const stopChild = () => { if (child && child.exitCode === null) child.kill(); };
process.on('exit', stopChild);
process.on('SIGINT', () => process.exit(0));
process.on('SIGTERM', () => process.exit(0));

// ── инструменты ────────────────────────────────────────────────
const SESSION = {
  type: 'string',
  description: 'Какой открытый файл: часть названия или id сессии. Не нужен, если подключён один файл.',
};

const TOOLS = [
  {
    name: 'figma_status',
    description: 'Жив ли мост, подключён ли плагин в Figma и какие файлы открыты. Вызывать первым.',
    inputSchema: { type: 'object', properties: {} },
  },
  {
    name: 'figma_call',
    description: 'Выполнить одну операцию плагина в открытом файле Figma: hello, get, set, call, create, '
      + 'find, tree, export, checkpoint, select. Формат args и $-обёртки — в скилле figma-bridge.',
    inputSchema: {
      type: 'object',
      properties: {
        op: { type: 'string', enum: ['hello', 'get', 'set', 'call', 'create', 'find', 'tree', 'export', 'checkpoint', 'select'] },
        args: { type: 'object', description: 'Аргументы операции.' },
        session: SESSION,
        timeout: { type: 'number', description: 'Сколько ждать ответа, секунд (по умолчанию 180).' },
      },
      required: ['op'],
    },
  },
  {
    name: 'figma_batch',
    description: 'Несколько операций за одно задание. Шаг — {"do": "<op>", ...args, "as": "имя"}; '
      + 'результат шага доступен дальше как {"$ref":"имя"}. atomic: при ошибке удалить всё созданное.',
    inputSchema: {
      type: 'object',
      properties: {
        steps: { type: 'array', items: { type: 'object' } },
        atomic: { type: 'boolean' },
        quiet: { type: 'boolean', description: 'Вернуть только число выполненных шагов.' },
        session: SESSION,
        timeout: { type: 'number' },
      },
      required: ['steps'],
    },
  },
  {
    name: 'figma_export',
    description: 'Показать узел картинкой (PNG/JPG приходит прямо в ответе) и/или сохранить его в файл '
      + '(PNG, JPG, SVG, PDF). Без scale масштаб подбирается так, чтобы длинная сторона была до 1600 px.',
    inputSchema: {
      type: 'object',
      properties: {
        target: { type: 'string', description: 'Адрес узла: id:12:34, page, page:Имя, $ссылка.' },
        path: { type: 'string', description: 'Куда сохранить (абсолютный путь). Без path — только показать.' },
        scale: { type: 'number', description: 'Масштаб. Без него — до 1600 px по длинной стороне, не больше 2.' },
        format: { type: 'string', enum: ['PNG', 'JPG', 'SVG', 'PDF'] },
        session: SESSION,
      },
      required: ['target'],
    },
  },
];

async function runTool(name: string, a: any): Promise<unknown> {
  await ensureBridge();
  if (name === 'figma_status') return ping();
  use(a.session);
  if (name === 'figma_call') return call(a.op, a.args ?? {}, a.timeout ?? 180);
  if (name === 'figma_batch') {
    return call('batch', { steps: a.steps, atomic: a.atomic, quiet: a.quiet }, a.timeout ?? 180);
  }
  if (name === 'figma_export') return exportTool(a);
  throw new Error('нет инструмента ' + name);
}

const MAX_SIDE = 1600;              // длинная сторона картинки по умолчанию
const MAX_IMAGE = 4 * 1024 * 1024;  // больше — не показываем, только сохраняем

/** Картинка прямо в ответе: агент видит результат за один вызов. */
async function exportTool(a: any): Promise<Content> {
  const format = a.format ?? 'PNG';
  let scale = a.scale;
  if (scale == null && (format === 'PNG' || format === 'JPG')) {
    const box = await call('get', { target: a.target, props: ['width', 'height'] });
    const side = Math.max(box.width ?? 0, box.height ?? 0) || MAX_SIDE;
    scale = Math.min(2, MAX_SIDE / side);
  }
  const [res] = await call('export', { target: a.target, scale: scale ?? 1, format });
  const b64: string = typeof res.bytes === 'string' ? res.bytes : res.bytes.$bytes;
  const bytes = Buffer.from(b64, 'base64');
  const info: any = { id: res.id, name: res.name, format, scale: scale ?? 1, bytes: bytes.length };
  if (a.path) { writeFileSync(resolve(a.path), bytes); info.saved = resolve(a.path); }

  const content: Content = [];
  if (format === 'PNG' || format === 'JPG') {
    if (bytes.length <= MAX_IMAGE) {
      content.push({ type: 'image', data: b64, mimeType: format === 'PNG' ? 'image/png' : 'image/jpeg' });
    } else {
      info.note = 'картинка слишком большая для ответа — уменьшите scale или смотрите часть узла';
    }
  }
  content.push({ type: 'text', text: asText(info) });
  return content;
}

type Content = ({ type: 'text'; text: string } | { type: 'image'; data: string; mimeType: string })[];
const isContent = (v: unknown): v is Content =>
  Array.isArray(v) && v.length > 0 && v.every((x) => x && typeof x === 'object' && 'type' in x);

function asText(v: unknown) {
  let t = JSON.stringify(v, null, 1) ?? 'null';
  if (t.length > MAX_TEXT) {
    t = t.slice(0, MAX_TEXT) + `\n… обрезано (${t.length} символов). Сузьте запрос: depth, limit, fields.`;
  }
  return t;
}

// ── JSON-RPC по stdio ──────────────────────────────────────────
const write = (m: object) => process.stdout.write(JSON.stringify({ jsonrpc: '2.0', ...m }) + '\n');

async function handle(msg: any) {
  const { id, method, params } = msg;
  if (id === undefined) return;   // уведомления (initialized, cancelled) ответа не требуют
  try {
    if (method === 'initialize') {
      return write({ id, result: {
        protocolVersion: params?.protocolVersion ?? '2025-06-18',
        capabilities: { tools: {} },
        serverInfo: { name: 'figma-bridge', version: '1.0.0' },
      } });
    }
    if (method === 'ping') return write({ id, result: {} });
    if (method === 'tools/list') return write({ id, result: { tools: TOOLS } });
    if (method === 'tools/call') {
      try {
        const out = await runTool(params.name, params.arguments ?? {});
        const content = params.name === 'figma_export' && isContent(out) ? out : [{ type: 'text', text: asText(out) }];
        return write({ id, result: { content } });
      } catch (e) {
        // ошибка операции — это ответ для агента, а не сбой протокола
        return write({ id, result: { isError: true, content: [{ type: 'text', text: String((e as Error).message ?? e) }] } });
      }
    }
    write({ id, error: { code: -32601, message: 'нет метода ' + method } });
  } catch (e) {
    write({ id, error: { code: -32603, message: String((e as Error).message ?? e) } });
  }
}

createInterface({ input: process.stdin }).on('line', (line) => {
  if (!line.trim()) return;
  let msg;
  try { msg = JSON.parse(line); } catch { return write({ id: null, error: { code: -32700, message: 'не JSON' } }); }
  handle(msg);
}).on('close', () => process.exit(0));
