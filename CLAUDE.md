# CLAUDE.md — Cappy Bridge

Универсальный мост к открытому файлу Figma и плагин Claude Code поверх него. Обзор — в README.md.

## Ведение документов

- Что сделано — в описании релиза на GitHub. Релиз: поднять версию в `.claude-plugin/plugin.json`
  и `Cargo.toml`, затем аннотированный тег, его текст — описание релиза (что нового, как проверено):
  `git tag -a v1.1.0 -m "…" && git push origin v1.1.0`. Сборка под все системы — `.github/workflows/release.yml`.
- Планы и найденные проблемы — в GitHub Issues.
- README.md обновлять, когда меняются установка, инструменты или API.

## Устройство

Мост — один исполняемый файл `cappy` на Rust (`src/`), плагин Figma — JavaScript (`plugin/`).

- `src/server.rs` — сервер на `127.0.0.1:8788`. Ничего не знает про Figma: передаёт JSON между
  агентом и плагином.
- `src/mcp.rs` — MCP-сервер (`cappy mcp`); `src/tools.rs` — export, tokens, assets, compare.
- `src/client.rs` — HTTP-клиент; `src/token.rs` — ключ; `src/main.rs` — команды консоли.
- `bin/launch.sh` — запуск из плагина Claude Code: находит или собирает `cappy`.
- `plugin/code.js` — операции (`OPS`) и $-обёртки. Список операций и форматов — в шапке файла.
- `skills/cappy-bridge/SKILL.md` — как Claude пользуется мостом.

## Правила

- Rust: небольшие проверенные библиотеки можно (список в `Cargo.toml`); новые — только по делу.
- Имена переменных полные, без сокращений; короткое `e` — только у ошибок.
- Мост универсальный: никакой проектной логики (конкретных файлов, дизайн-систем, проектов) в `src/` и `plugin/`.
  Проектные вещи живут у проекта и вызывают операции моста.
- Новая операция плагина = правка `OPS` в `plugin/code.js` + шапка файла + SKILL.md +
  при необходимости `enum` в `src/mcp.rs`.
- В `cappy mcp` stdout занят протоколом MCP: логи только в stderr.
- Ключ моста — `~/.cappy-bridge/token` (`src/token.rs`). Секрет: не печатать в ответах.
- Мост запускает MCP-сервер (`cappy mcp`) внутри своего процесса. После правки `src/` —
  `cargo build --release`, `cp target/release/cappy bin/` и перезапуск сессии Claude Code.

## Проверка

```bash
curl -s 127.0.0.1:8788/ping            # мост и подключённые файлы
cargo build --release                  # сборка
target/release/cappy hello             # операция в открытом файле
claude plugin validate .               # манифест плагина
```

MCP-сервер проверяется прогоном JSON-RPC через stdin:
`initialize` → `tools/list` → `tools/call figma_status`.
