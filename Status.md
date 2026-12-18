# Status — что сделано

Новые записи — сверху.

## 2026-12-18 — `find` без списка страниц

- `find` больше не возвращает список страниц в каждом ответе — только с `pages: true`.
  Список есть и в `hello`. Обновлены шапка `plugin/code.js` и SKILL.md.
- Плагин Figma подсказывает, что делать: без токена проверяет `/ping` и пишет, жив ли мост
  и где взять токен (`.bridge-token`); при ошибке токена сам разворачивает окно. Окно 300×190.
- Генераторы JOWI (`~/Documents/Figma/jowi-designs/tools`, 82 файла) берут клиент через
  переходник `jowi-designs/tools/fb.ts` → `client/fb.ts` этого репозитория, а не из старой копии.

Проверено: `node --check` для `plugin/code.js` и скрипта `ui.html`; переходник грузится,
`ping` отвечает; `screens-lib`, `resto-lib`, `admin-lib`, `holding-lib` импортируются.
- Плагин в Figma переимпортирован из `plugin/manifest.json` этой папки; старая копия
  `~/Documents/Figma/figma-bridge` убрана в Корзину (как `figma-bridge-old-copy`).

Проверено в Figma: `find` без `pages` — без списка страниц, с `pages: true` — со списком.
После удаления старой копии переходник JOWI и мост отвечают.
Не проверено глазами: подсказки в окне плагина (плагин подключился сам, токен сохранён).

## 2026-12-18 — старый репозиторий удалён

- `timurashurov12/figma` удалён с GitHub вместе с PR #1. Мост живёт только здесь.
  Локальная папка `~/Documents/Figma` не тронута.

## 2026-12-18 — `.mcp.json` работает и в папке проекта

- Путь к MCP-серверу: `${CLAUDE_PLUGIN_ROOT:-.}/mcp/server.ts`. У установленного плагина
  берётся корень плагина, в открытой папке проекта — текущая папка. Раньше в папке проекта
  сервер падал с `Connection closed`: переменная пустая, путь получался `/mcp/server.ts`.

Проверено: `node ./mcp/server.ts` без `CLAUDE_PLUGIN_ROOT` отвечает на `figma_status`;
`claude plugin validate` — пройдено. Подключение в Claude Code ждёт одобрения сервера
проекта при следующем запуске.

## 2026-12-18 — переезд в отдельный репозиторий

- Мост перенесён из `timurashurov12/figma` (папка `figma-bridge/`) в `timurashurov12/figma-bridge`
  вместе с историей коммитов этой папки.
- Пробник `probe/` удалён: мост работает через операции, а не через присланный код.
- Плагин ставится по ссылке: `/plugin marketplace add timurashurov12/figma-bridge`.
- Контейнер `figma-bridge-universal` теперь запускается из этой папки.
- Добавлено описание маркетплейса (предупреждение валидатора ушло).

## 2026-12-18 — плагин для Claude Code

- `mcp/server.ts` — MCP-сервер без зависимостей поверх `client/fb.ts`. Инструменты:
  `figma_status`, `figma_call`, `figma_batch`, `figma_export`.
- Если мост на 8788 не отвечает, MCP-сервер сам запускает `server/server.ts` и гасит его
  при выходе. Постоянно держать мост запущенным больше не нужно.
- `.claude-plugin/plugin.json`, `.claude-plugin/marketplace.json`, `.mcp.json` — плагин
  ставится через `/plugin marketplace add` + `/plugin install`.
- `skills/figma-bridge/SKILL.md` — операции, адреса, $-обёртки и приёмы работы.
- README.md переписан; добавлены CLAUDE.md, Status.md, Plan.md.

Проверено:
- с контейнером: `figma_status` видит файл «JOWI App», `figma_call hello` вернул страницы;
- без контейнера: мост поднялся сам, после выхода порт освободился;
- `claude plugin validate` — пройдено (предупреждение: нет описания маркетплейса).

Не проверено: установка плагина в Claude Code и работа инструментов из сессии.

## До 2026-12-18 — мост

- `server/server.ts` — сервер на 8788 с токеном, долгим опросом и сессиями по открытым файлам.
- `plugin/` — плагин Figma с операциями `hello`, `get`, `set`, `call`, `create`, `find`,
  `tree`, `export`, `checkpoint`, `select`, `batch` и $-обёртками.
- `client/fb.ts` — клиент для скриптов и консоли.
- `docker-compose.yml` — контейнер `figma-bridge-universal`.
