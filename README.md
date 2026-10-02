# Figma Bridge

Универсальный мост между агентом и открытым файлом Figma. Не знает про проекты:
любой файл, любая задача. Проектные вещи (генераторы, наборы токенов) живут у
проекта и компилируются в операции моста.

```
агент ── POST /call ──▶ server/server.ts ◀── долгий опрос ── plugin (в Figma)
```

Плагин не принимает входящих соединений, поэтому сам приходит за заданиями; снаружи
это скрыто синхронным `POST /call`.

## Запуск
1. `node server/server.ts` (порт 8788, токен создаётся в `.bridge-token`)
2. Figma → Plugins → Development → Import plugin from manifest… → `plugin/manifest.json`
3. Запустить плагин, вставить токен, «Подключить»
4. `node client/fb.ts hello`

## Операции
`hello` `get` `set` `call` `create` `find` `tree` `export` `checkpoint` `select` `batch` —
описание в шапке `plugin/code.js`.
