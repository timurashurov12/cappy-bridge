<p align="center">
  <img src="assets/logo.png" width="200" alt="Cappy Bridge — капибара на мостике">
</p>

<h1 align="center">Cappy Bridge</h1>

<p align="center">
  <b>Из Figma в код — один в один.</b><br>
  Плагин Claude Code: верстает по макету 1 к 1<br>и сам рисует экраны в открытом файле Figma.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-e8b04a" alt="MIT"></a>
  <a href="https://github.com/timurashurov12/cappy-bridge/releases"><img src="https://img.shields.io/github/v/release/timurashurov12/cappy-bridge?color=c4874f&label=релиз" alt="Релиз"></a>
  <img src="https://img.shields.io/badge/Rust-один%20файл-b7410e" alt="Rust, один файл">
  <img src="https://img.shields.io/badge/Claude%20Code-plugin-d97757" alt="Плагин Claude Code">
</p>

<p align="center">
  <a href="#чем-отличается-от-других">Сравнение</a> ·
  <a href="#быстрый-старт">Быстрый старт</a> ·
  <a href="#инструменты-claude-code">Инструменты</a> ·
  <a href="#команды">Команды</a> ·
  <a href="#установить-через-агента">Через агента</a> ·
  <a href="#другие-приложения">Другие приложения</a> ·
  <a href="#как-устроено">Как устроено</a>
</p>

---

## Что умеет

- **Рисует экраны.** Агент сам собирает экран в Figma одним вызовом — из компонентов,
  стилей и переменных вашего файла, а не хардкодом. В ответ получает картинку и сразу
  видит, что вышло.
- **Знает дизайн-систему файла.** Компоненты с вариантами, текстовые стили, цвета и тени —
  по именам, как они названы в Figma.
- **Вёрстка 1 к 1.** `figma_code` отдаёт эталонный HTML и CSS блока: раскладку, отступы, размеры, цвета
  и шрифты с именами токенов. `/cappy-bridge:build` верстает выделенный блок в вашем проекте.
- **Токены в CSS.** Переменные, режимы (светлая и тёмная тема), текстовые стили и тени —
  одним вызовом в готовый CSS.
- **Иконки и картинки пачкой.** Все SVG и PNG блока в папку проекта, без повторов.
- **Сверка с макетом.** Картинка «макет | результат | отличия», и у каждого отличия —
  узел макета, который его вызвал.
- **Правка макетов кодом.** `figma_execute` — JavaScript агента прямо в плагине: циклы, условия,
  сотни правок за один вызов; при ошибке созданное удаляется. Перед крупной правкой — точка отката.
- **Любой файл.** Мост ничего не знает про конкретные проекты и работает со всем, что открыто в Figma.
- **Локально и без лимитов.** Работает через Plugin API на вашем компьютере, а не через Figma MCP.
  Мост — один файл без зависимостей.

## Чем отличается от других

Похожие инструменты есть, но делают часть пути. Сравнение на декабрь 2026, по открытым описаниям
проектов; актуальные условия смотрите на их сайтах.

| | Cappy Bridge | Figma MCP (официальный) | Мосты через плагин (Talk to Figma MCP и др.) | Только чтение (Framelink и др.) |
|---|---|---|---|---|
| Читает макет для вёрстки | да | да | да | да |
| Рисует и правит в файле | да | да, на удалённом сервере | да | нет |
| Эталонный HTML и CSS с привязкой к узлам | да | код из макета | нет | нет |
| Сверка результата с макетом по узлам | да | нет | нет | нет |
| Код агента в плагине (code mode) | да | нет | у части проектов | нет |
| Нужны платный тариф Figma или токен API | нет | лимиты зависят от тарифа Figma | токен — у части проектов | токен API |
| Где работает | на вашем компьютере | облако Figma | на вашем компьютере | на вашем компьютере |

Главное отличие — полный цикл: агент рисует в Figma, верстает по эталону и сверяет результат
с макетом, пока не останется только шум сглаживания.

## Быстрый старт

Нужны Figma Desktop и Claude Code. Мост под вашу систему (Mac, Linux, Windows) плагин скачает
сам из [Releases](https://github.com/timurashurov12/cappy-bridge/releases) при первом запуске.

**1. Плагин в Figma.** Скачайте репозиторий — `git clone https://github.com/timurashurov12/cappy-bridge.git`
или архив Source code со страницы [Releases](https://github.com/timurashurov12/cappy-bridge/releases).

В Figma Desktop: Plugins → Development → Import plugin from manifest… →
`cappy-bridge/plugin/manifest.json`.

**2. Плагин в Claude Code.**

```
/plugin marketplace add timurashurov12/cappy-bridge
/plugin install cappy-bridge@cappy-bridge
```

**3. Подключение.** Откройте файл в Figma и запустите **Cappy Bridge** (Plugins → Development).
В первый раз выполните в Claude Code `/cappy-bridge:key` — ключ окажется в буфере обмена, —
вставьте его в плагин и нажмите «Подключить». Это один раз на компьютер.

**4. Готово.** Например:

- выделите блок в Figma и напишите `/cappy-bridge:build` — Claude сверстает его в вашем проекте;
- «Нарисуй в Figma экран входа из компонентов этого файла» — Claude соберёт экран сам.

## Установить через агента

Скажите своему агенту (Claude Code, Cursor, Codex…):

> Установи Cappy Bridge по инструкции из https://github.com/timurashurov12/cappy-bridge#установить-через-агента

**Для агента.** Выполни шаги по порядку, пользователя попроси только о шаге 3.

1. Мост и подключение:
   - **Claude Code** — плагином (мост скачается сам при первом запуске):
     ```bash
     claude plugin marketplace add timurashurov12/cappy-bridge
     claude plugin install cappy-bridge@cappy-bridge
     ```
   - **Другое приложение** (Mac, Linux, Git Bash на Windows) — `cursor`, `claude-desktop`,
     `windsurf`, `vscode`, `gemini` или `codex`:
     ```bash
     curl -fsSL https://raw.githubusercontent.com/timurashurov12/cappy-bridge/main/install.sh | sh -s -- cursor
     ```
   - **Windows** (PowerShell; для Claude Code — `claude-code`, без Git Bash):
     ```powershell
     & ([scriptblock]::Create((irm https://raw.githubusercontent.com/timurashurov12/cappy-bridge/main/install.ps1))) claude-code
     ```
     Если `cappy` сообщит, что файл настроек с комментариями, — впиши мост вручную по
     `~/.cappy-bridge/bin/cappy install --print`.
2. Плагин для Figma: `git clone https://github.com/timurashurov12/cappy-bridge.git` в папку,
   которую пользователь не удалит (например `~/cappy-bridge`).
3. Попроси пользователя: в Figma Desktop — Plugins → Development → Import plugin from manifest… →
   `<папка>/plugin/manifest.json`, затем открыть нужный файл и запустить **Cappy Bridge**.
4. Ключ: `~/.cappy-bridge/bin/cappy key --copy` (в Claude Code — `/cappy-bridge:key`). Ключ не
   выводи в ответ. Попроси вставить его в окно плагина и нажать «Подключить», затем перезапустить
   приложение-агента.
5. Проверка после перезапуска: инструмент `figma_status` — `pluginAlive: true`.

## Другие приложения

Мост работает по MCP, поэтому подходит не только для Claude Code: Claude Desktop, Cursor,
Windsurf, VS Code, Gemini CLI, Codex CLI.

1. Скачайте `cappy` для своей системы со страницы [Releases](https://github.com/timurashurov12/cappy-bridge/releases)
   (на Mac и Linux — `chmod +x`).
2. Подключите мост к приложениям — `cappy` сам впишет себя в их настройки:

```bash
cappy install            # какие приложения есть и где мост уже подключён
cappy install cursor     # или claude-code, claude-desktop, windsurf, vscode, gemini, codex, all
```

3. Ключ для плагина Figma — `cappy key --copy`, дальше как в шаге 3 быстрого старта.
4. Перезапустите приложение.

`cappy install` копирует себя в `~/.cappy-bridge/bin` и прописывает этот путь; старые настройки
сохраняет рядом с расширением `.bak`. Файлы настроек с комментариями не трогает — тогда
`cappy install --print` покажет, что вписать вручную. Отключить — `cappy uninstall cursor`.

Агент в любом приложении получает при подключении короткую инструкцию, команды build, compare,
tokens, spec (как MCP prompts) и полное руководство — ресурс `cappy://skill`.

## Как устроено

```
Claude Code ──MCP──▶ cappy mcp ──HTTP──▶ мост :8788 ◀── долгий опрос ── plugin/ (в Figma)
```

Плагин в Figma не принимает входящих соединений, поэтому сам приходит за заданиями.
Снаружи это скрыто синхронным `POST /call`. Код в Figma не пересылается — только операции
Plugin API с JSON-аргументами.

### Состав

| Путь | Что это |
|---|---|
| `src/` | Мост на Rust — один файл `cappy`: сервер на `127.0.0.1:8788` (очередь заданий на каждый открытый файл, доступ по ключу, запросы с веб-страниц отклоняются), MCP-сервер и консоль. |
| `plugin/` | Плагин Figma «Cappy Bridge»: забирает задания и выполняет операции. |
| `skills/cappy-bridge/` | Скилл: операции, адреса, $-обёртки, приёмы работы. |
| `.claude-plugin/`, `.mcp.json`, `bin/launch.sh` | Манифест плагина Claude Code, маркетплейс и запуск `cappy`. |

### Запуск моста

Мост запускает MCP-сервер плагина: при открытии сессии Claude Code `cappy mcp` сразу поднимает
мост на `127.0.0.1:8788` в своём процессе и гасит его при выходе. Если открыто несколько сессий,
мост подхватывает другая. Отдельно запускать не нужно.
Без Claude Code — `cappy serve`.

Ключ мост создаёт сам при первом запуске в `~/.cappy-bridge/token` (права 600). Его читают
`cappy` и плагин Figma; ключ из старого `~/.figma-bridge/token` переносится туда.
Запросы с заголовком `Origin` веб-страницы мост отклоняет: сайт в браузере не может управлять Figma.

## Инструменты Claude Code

| Инструмент | Что делает |
|---|---|
| `figma_status` | Жив ли мост, подключён ли плагин, какие файлы открыты |
| `figma_build` | Нарисовать экран или блок одним вызовом: дерево в короткой записи, похожей на CSS, из компонентов, стилей и токенов файла; в ответе — картинка и карта узлов |
| `figma_components` | Дизайн-система файла: компоненты с вариантами и свойствами, стили текста, заливок и теней — по именам |
| `figma_code` | Главный путь вёрстки: эталонный HTML и CSS узла 1 к 1 — flexbox по auto-layout, токены как `var(--…)`, `data-figma-id` у каждого элемента; с `dir` — ещё ассеты и `index.html` для сверки |
| `figma_call` | Готовая операция: `hello` (файл и страницы), `selection` — что выделено, `find`, `tree`, `spec` — всё для вёрстки блока 1 к 1 с именами токенов и стилей, `checkpoint` — точка отката, `select` — выделить и показать |
| `figma_execute` | JavaScript агента прямо в плагине: циклы, условия, много правок за один вызов. Доступны `figma` и помощники `$` (поиск по имени, заливки, переменные, шрифты); при ошибке созданное удаляется |
| `figma_tokens` | Все токены файла — переменные по наборам и режимам, текстовые стили, тени — в CSS или JSON |
| `figma_assets` | Все иконки (SVG) и картинки (PNG) узла одним вызовом в папку проекта; одинаковые — одним файлом |
| `figma_compare` | Сверка узла макета со скриншотом или страницей: картинка «макет \| результат \| отличия» и области отличий с узлами макета |
| `figma_export` | Показать узел картинкой прямо в ответе; с `path` — сохранить в PNG / JPG / SVG / PDF |

Если в Figma открыто несколько файлов с плагином, укажите `session` — часть названия файла.
Формат аргументов — в [skills/cappy-bridge/SKILL.md](skills/cappy-bridge/SKILL.md) и в шапке
`plugin/code.js`.

### Команды

| Команда | Что делает |
|---|---|
| `/cappy-bridge:build [id]` | Сверстать узел 1 к 1 в текущем проекте и довести `figma_compare` до нуля отличий |
| `/cappy-bridge:compare <id> <url\|png>` | Сверить узел со страницей или скриншотом |
| `/cappy-bridge:tokens [путь]` | Выгрузить токены в CSS проекта |
| `/cappy-bridge:spec [id]` | Показать, из чего состоит узел |
| `/cappy-bridge:key` | Скопировать ключ моста в буфер обмена — для плагина Figma |

Без id берётся то, что выделено в Figma.

## Без Claude Code

`cappy` — тот же файл, что скачивает плагин; отдельно — со страницы [Releases](https://github.com/timurashurov12/cappy-bridge/releases).

```bash
cappy serve
cappy ping
cappy hello --file "Дизайн-система"
cappy call find '{"scope":"file","types":["PAGE"]}'
cappy tree id:12:34 --depth 3
cappy export id:12:34 out.png --scale 2
cappy checkpoint "перед сборкой"
```

Из любого языка — HTTP API ниже, ключ в заголовке `x-token`.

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

- [Releases](https://github.com/timurashurov12/cappy-bridge/releases) — версии, что в них нового, готовые файлы.
- [Issues](https://github.com/timurashurov12/cappy-bridge/issues) — планы и найденные проблемы.
- [CLAUDE.md](CLAUDE.md) — правила для Claude при работе с этим кодом.

## Товарные знаки

Cappy Bridge — независимый проект. Он не связан с Figma, Inc., Anthropic и другими упомянутыми
компаниями и не одобрен ими. Figma — товарный знак Figma, Inc.; Claude и Claude Code — товарные знаки
Anthropic, PBC. Остальные названия и логотипы продуктов принадлежат их владельцам и упоминаются только
для описания совместимости.

## Лицензия

MIT — см. [LICENSE](LICENSE).
