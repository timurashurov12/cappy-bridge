---
name: cappy-bridge
description: "Работа с открытым файлом Figma через мост Cappy Bridge (инструменты figma_status, figma_components, figma_build, figma_call, figma_batch, figma_export). Использовать, когда нужно нарисовать экран, прочитать, создать или изменить что-то в Figma: узлы, тексты, переменные, стили, страницы, экспорт картинок."
---

# Cappy Bridge

Мост выполняет операции Plugin API в файле, открытом в Figma Desktop. Код не пересылается —
только операции с JSON-аргументами.

## Перед работой

1. `figma_status`. Если `pluginAlive: false` — попросите пользователя открыть нужный файл в Figma
   и запустить плагин **Cappy Bridge** (Plugins → Development). Ключ плагин помнит сам; если просит — `/cappy-bridge:key` кладёт его в буфер обмена.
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
- **find** `{scope?: "page"|"file"|адрес, types?, name? (regex), where?, fields?, limit?, pages?}`.
  Список страниц файла — только с `pages: true` (или возьмите его из `hello`).
- **tree** `{target?, depth? (2), fields?, limit?, noText?}` — дерево узла.
- **spec** `{target, depth? (20), limit? (800), hidden?}` — всё для вёрстки узла 1 к 1, деревом:
  `layout` (`dir`, `gap`, `padding` [t,r,b,l], `justify`, `align`, `wrap`; нет `gap` — 0, нет `justify`/`align` — MIN), `w`/`h`, `sizeH`/`sizeV`
  (FIXED / HUG / FILL), `x`/`y` (только вне авто-лейаута или при `absolute`), `fills`, `strokes`,
  `radius`, `effects`, `opacity`, `clip`, `text` (`chars`, `font`, `weight`, `size`, `lineHeight`,
  `letterSpacing`, `color`, `align`; разные стили в одном тексте — `runs`), у экземпляров — `component` и `props`.
  `vars` и `var` — имена переменных, `style` / `textStyle` — имена стилей: в коде использовать их как токены.
  `asset: "svg"` — иконка, внутрь не раскрывается: выгрузить `figma_export` с `format: "SVG"`;
  `asset: "image"` — картинка в заливке. Значения по умолчанию опущены.
- **export** — используйте `figma_export`: PNG/JPG приходит картинкой прямо в ответе. `path` — ещё и сохранить
  в файл (так же SVG и PDF, например иконки). Без `scale` длинная сторона — до 1600 px.
- **checkpoint** `{title, description?}` — версия в истории файла.
- **select** `{targets, show?}` — выделить и показать узлы.
- **batch** — через `figma_batch`: `steps` = `[{"do":"create", ..., "as":"card"}, {"do":"set","target":"$card","props":{...}}]`.
  `atomic: true` удаляет созданное при ошибке; правки существующих узлов не откатываются.

## Рисовать экраны — figma_build

Экран или блок — одним вызовом, деревом в короткой записи, похожей на CSS. Всё создаётся одним
заданием (при ошибке ничего не остаётся), новый экран встаёт справа от остальных, в ответе —
картинка и карта узлов с id (по ним потом правят через `set`).

```json
{"tree": {"name": "Вход", "width": 390, "height": 844, "layout": "column", "padding": [64, 24], "gap": 24,
  "fill": "#F6F4EF", "children": [
    {"text": "С возвращением", "size": 28, "weight": 700, "color": "#1C1B19"},
    {"layout": "row", "width": "fill", "height": 52, "align": "center", "crossAlign": "center",
     "fill": "Brand::brand/gold", "radius": "Radius::radius/md",
     "children": [{"text": "Войти", "size": 16, "weight": 600, "color": "#FFFFFF"}]}]}}
```

- `type`: frame | text | rect | ellipse | line | svg | instance. По умолчанию — text, если есть `text`, иначе frame.
- Размер: `width`/`height` — число, `"fill"` (растянуть в родителе с layout) или `"hug"`. Рамка с
  layout без размера — по содержимому; текст без ширины растёт сам, с шириной — переносится.
- Раскладка: `layout` row|column, `gap` (число или `"auto"` — раздвинуть), `padding` n | [в, г] | [в, п, н, л],
  `align` start|center|end|between, `crossAlign` start|center|end|baseline, `wrap`.
- Вид: `fill`, `stroke` (+`strokeWidth`), `radius` (n | [лв, пв, пн, лн]), `opacity`, `clip`,
  `shadow` {x, y, blur, spread, color, inset}, `absolute` + `x`/`y`.
- Текст: `text`, `font` (Inter), `weight` (700 или "Bold"), `size`, `lineHeight` (n | "150%" | "auto"),
  `letterSpacing` (n | "2%"), `color`, `textAlign`.
- Токены: цвет — `"Набор::имя"` вместо `#hex`; `gap`, `padding`, `radius`, `size`, `opacity` тоже
  принимают `"Набор::имя"`. Имена — из `figma_tokens` (format json). Если в файле есть токены — рисуйте на них.
- Компоненты файла: `{"component": "Club/Кнопка", "variant": {"Вид": "Основная"}, "text": "Войти", "width": "fill"}`.
  `variant` — значения вариантов (недостающие — по умолчанию), `properties` — свойства компонента
  (текст, да/нет), `text` — заменить первый текст внутри, `texts` {"Имя слоя": "…"} — тексты по слоям.
- Стили файла: у текста `"style": "Text/H1"` вместо font/size/weight; у рамки `fillStyle`, `effectStyle`.
- Всё прочее — `props` с любыми свойствами Plugin API как есть ($-обёртки работают).
- `parent: "id:12:34"` — вставить внутрь существующего узла.

Порядок: `figma_components` (что уже есть: компоненты, варианты, стили) и `figma_tokens` (json) →
`figma_build` из готовых компонентов, стилей и переменных → посмотреть картинку → поправить через
`set` по id из карты или пересобрать. Рисовать с нуля — только то, чего в файле нет.

## Инструменты сверх операций

- **figma_selection** — что выделено в Figma. «Сверстай вот это» → id отсюда, без поиска по имени.
- **figma_tokens** `{format?: "css"|"json", path?}` — все переменные (по наборам и режимам), текстовые
  стили, тени, стили заливок. CSS: переменная «Набор::имя» → `--набор-имя` (латиница/кириллица в
  нижнем регистре, остальное — дефисы), текстовый стиль → класс `.text-<имя>`, тень → `--shadow-<имя>`.
  Набор с несколькими режимами: первый — `:root`, остальные — `[data-<набор>="<режим>"]`.
  Делается один раз на проект; дальше `vars` из `spec` переводятся в эти переменные.
- **figma_assets** `{target, dir, format?, scale?}` — все ассеты узла в папку: `asset: svg` → SVG,
  `image` → PNG. Одинаковые — одним файлом, имена латиницей по компоненту. Ответ: какой узел в каком файле.
- **figma_compare** `{target, image? | url?, width?, height?, scale?, threshold?, background?}` —
  картинка «макет | результат | отличия» и список областей с отличиями, у каждой — узел макета.
  `url` — страница, где свёрстан только этот блок; снимок делает Chrome без окна, окно по размеру узла.

## Вёрстка по макету 1 к 1

0. Один раз на проект: `figma_tokens` в CSS-файл проекта.
1. `figma_export` блока — посмотреть, что верстаем. `figma_assets` блока — все иконки и картинки в папку ассетов.
2. `spec` блока — точные значения. Не угадывать отступы, размеры и цвета по картинке.
3. Переменные (`vars`, `var`) и стили (`style`, `textStyle`) → токены проекта; голые числа —
   только где привязки нет.
4. `asset: "svg"` → выгрузить иконки в SVG в проект.
5. Сверстать и прогнать `figma_compare`. Каждая область с отличием названа узлом макета —
   снять `spec` этого узла и исправить конкретное значение, а не переделывать вслепую.
   Повторять, пока отличий не останется (сглаживание шрифтов даёт мелкий шум — это нормально).

## Приёмы

- Начинайте с `tree` или `find` с `fields` и небольшим `depth` — ответы большие.
- Много правок — одним `figma_batch`, а не десятком `figma_call`.
- Новый экран или блок — `figma_build`, а не `figma_batch` по шагам.
- Вёрстка по макету: `figma_export` макета перед работой и после — сверять глазами с тем, что
  получилось в коде, а не угадывать.
- Ошибка приходит текстом с номером шага (`шаг 3 (set): …`) — исправьте шаг и повторите.
