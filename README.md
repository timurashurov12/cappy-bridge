# Figma Bridge

Плагин Claude Code для работы с файлом, открытым в Figma Desktop. Claude читает, создаёт и
правит узлы, переменные и стили, выгружает картинки — без Figma MCP и его лимитов.

Мост универсальный: не знает про проекты, работает с любым файлом. Код в Figma не
пересылается — только операции Plugin API с JSON-аргументами.

```
Claude Code ──MCP──▶ mcp/server.ts ──HTTP──▶ server/server.ts :8788 ◀── долгий опрос ── plugin/ (в Figma)
```

Плагин в Figma не принимает входящих соединений, поэтому сам приходит за заданиями.
Снаружи это скрыто синхронным `POST /call`.

## Состав

| Путь | Что это |
|---|---|
| `server/server.ts` | Сервер моста на `127.0.0.1:8788`, без зависимостей. Очередь заданий на каждый открытый файл, доступ по токену. |
| `plugin/` | Плагин Figma «Figma Bridge»: забирает задания и выполняет операции. |
| `client/fb.ts` | Клиент для скриптов и консоли. |
| `mcp/server.ts` | MCP-сервер для Claude Code поверх `client/fb.ts`. |
| `skills/figma-bridge/` | Скилл: операции, адреса, $-обёртки, приёмы работы. |
| `.claude-plugin/`, `.mcp.json` | Манифест плагина Claude Code, маркетплейс и запуск MCP-сервера. |
| `docker-compose.yml` | Мост в контейнере `figma-bridge-universal`. |

Нужен Node.js 22.18+ (запускает TypeScript без сборки) и Figma Desktop.

## Установка

**1. Плагин в Figma.** Plugins → Development → Import plugin from manifest… →
`plugin/manifest.json`.

**2. Плагин в Claude Code.**

```
/plugin marketplace add timurashurov12/figma-bridge
/plugin install figma-bridge@figma-bridge
```

Из локальной копии: `/plugin marketplace add ~/Documents/projects/figma-bridge`.

**3. Подключение.** Откройте нужный файл в Figma и запустите **Figma Bridge**
(Plugins → Development). При первом запуске вставьте токен из `.bridge-token` и нажмите
«Подключить» — дальше плагин помнит его сам.

## Запуск моста

Отдельно запускать не обязательно. Если на 8788 никто не отвечает, MCP-сервер сам поднимает
`server/server.ts` и гасит его при выходе из Claude Code.

Чтобы мост работал постоянно (например, для скриптов без Claude Code):

```bash
docker compose up -d          # из папки figma-bridge
# или
node server/server.ts
```

Токен создаётся при первом запуске в `.bridge-token` (в git не попадает).

## Инструменты Claude Code

| Инструмент | Что делает |
|---|---|
| `figma_status` | Жив ли мост, подключён ли плагин, какие файлы открыты |
| `figma_call` | Одна операция: `hello`, `get`, `set`, `call`, `create`, `find`, `tree`, `export`, `checkpoint`, `select` |
| `figma_batch` | Несколько операций одним заданием, со ссылками между шагами и откатом созданного |
| `figma_export` | Показать узел картинкой прямо в ответе; с `path` — сохранить в PNG / JPG / SVG / PDF |

Если в Figma открыто несколько файлов с плагином, укажите `session` — часть названия файла.
Формат аргументов — в [skills/figma-bridge/SKILL.md](skills/figma-bridge/SKILL.md) и в шапке
`plugin/code.js`.

## Без Claude Code

```bash
node client/fb.ts ping
node client/fb.ts hello --file "JOWI"
node client/fb.ts call find '{"scope":"file","types":["PAGE"]}'
node client/fb.ts tree id:12:34 --depth 3
node client/fb.ts export id:12:34 out.png --scale 2
node client/fb.ts checkpoint "перед сборкой"
```

Из кода: `import { call, batch, exportNode } from './client/fb.ts'`.

## HTTP API сервера

| Запрос | Кто | Что |
|---|---|---|
| `GET /ping` | все, без токена | состояние моста и сессий |
| `POST /call` | агент | `{op, args, session?, timeout?}` → результат |
| `POST /enqueue`, `GET /result/{id}` | агент | долгие задания |
| `GET /sessions` | агент | открытые файлы |
| `GET /next`, `POST /result`, `POST /hello` | плагин | задания и ответы |

Все запросы, кроме `/ping`, — с заголовком `x-token`.

## Документы проекта

- [Status.md](Status.md) — что сделано.
- [Plan.md](Plan.md) — что делаем дальше.
- [CLAUDE.md](CLAUDE.md) — правила для Claude при работе с этим кодом.
