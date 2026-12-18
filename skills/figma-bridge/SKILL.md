---
name: figma-bridge
description: Работа с открытым файлом Figma через мост Figma Bridge (инструменты figma_status, figma_call, figma_batch, figma_export). Использовать, когда нужно прочитать, создать или изменить что-то в Figma: узлы, тексты, переменные, стили, страницы, экспорт картинок.
---

# Figma Bridge

Мост выполняет операции Plugin API в файле, открытом в Figma Desktop. Код не пересылается —
только операции с JSON-аргументами.

## Перед работой

1. `figma_status`. Если `pluginAlive: false` — попросите пользователя открыть нужный файл в Figma
   и запустить плагин **Figma Bridge** (Plugins → Development). Токен плагин помнит сам.
2. Если открыто несколько файлов, передавайте `session` — часть названия файла.
3. Перед крупной правкой — `checkpoint` с понятным названием: это точка отката в истории версий.

## Адреса (`target`, `parent`, `scope`)

`id:12:34` · `id:12:34.children` · `page` (текущая) · `page:Имя` · `root` · `figma.variables` ·
`$имя` (ссылка из прошлого шага batch).

## $-обёртки в значениях

| Обёртка | Что даёт |
|---|---|
| `{"$rgb":"#D4AF37"}`, `{"$rgba":"#D4AF3780"}` | цвет |
| `{"$paint":{"color":"#FFF","var":"app/bg"}}` | заливка; с `var` — связана с переменной |
| `{"$paint":{"gradient":{"angle":90,"stops":[{"pos":0,"color":"#000"}]}}}` | градиент |
| `{"$node":"12:34"}`, `{"$page":"Имя"}` | узел, страница |
| `{"$var":"Набор::имя"}`, `{"$collection":"имя"}` | переменная, набор переменных |
| `{"$mode":{"collection":"App","mode":"Dark"}}` | id режима |
| `{"$font":["Inter","Regular"]}` | шрифт, загружается сам |
| `{"$ref":"имя"}` | результат шага `as: "имя"` |
| `{"$bytes":"base64"}` | Uint8Array |

## Операции

- **hello** — файл, страницы, список операций.
- **get** `{target, props?, depth?}` — свойства узла или объекта `figma.*`.
- **set** `{target, props}` — записать свойства. `fontName` и `characters` ставятся первыми, шрифты грузятся сами.
- **call** `{target, method, args?, as?, keep?, quiet?}` — любой метод: `{"target":"figma","method":"createFrame"}`,
  `{"target":"figma.variables","method":"getLocalVariableCollectionsAsync"}`.
- **create** `{type, name?, resize?:[w,h], props?, parent?, after?, children?, as?}` — узел или целое дерево.
  Типы: FRAME, TEXT, RECTANGLE, ELLIPSE, LINE, POLYGON, STAR, VECTOR, COMPONENT, SECTION, PAGE, SVG (`svg`),
  INSTANCE (`component`). `after` — свойства, которым нужен родитель (например `layoutSizingHorizontal`).
- **find** `{scope?: "page"|"file"|адрес, types?, name? (regex), where?, fields?, limit?}`.
- **tree** `{target?, depth? (2), fields?, limit?, noText?}` — дерево узла.
- **export** — используйте `figma_export`: PNG/JPG приходит картинкой прямо в ответе. `path` — ещё и сохранить
  в файл (так же SVG и PDF, например иконки). Без `scale` длинная сторона — до 1600 px.
- **checkpoint** `{title, description?}` — версия в истории файла.
- **select** `{targets, show?}` — выделить и показать узлы.
- **batch** — через `figma_batch`: `steps` = `[{"do":"create", ..., "as":"card"}, {"do":"set","target":"$card","props":{...}}]`.
  `atomic: true` удаляет созданное при ошибке; правки существующих узлов не откатываются.

## Приёмы

- Начинайте с `tree` или `find` с `fields` и небольшим `depth` — ответы большие.
- Много правок — одним `figma_batch`, а не десятком `figma_call`.
- После сборки экрана — `figma_export` и посмотреть на результат.
- Вёрстка по макету: `figma_export` макета перед работой и после — сверять глазами с тем, что
  получилось в коде, а не угадывать.
- Ошибка приходит текстом с номером шага (`шаг 3 (set): …`) — исправьте шаг и повторите.
