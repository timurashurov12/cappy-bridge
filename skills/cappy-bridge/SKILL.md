---
name: cappy-bridge
description: "Work with the file open in Figma through the Cappy Bridge (tools figma_status, figma_components, figma_build, figma_call, figma_batch, figma_export). Use it to draw screens in Figma, to build a layout 1:1 into code, and to read, create or change anything in Figma — nodes, text, variables, styles, pages, image export."
---

# Cappy Bridge

The bridge runs Plugin API operations in the file open in Figma Desktop. No code is sent —
only operations with JSON arguments.

## Before you start

1. `figma_status`. If `pluginAlive: false`, ask the user to open the file in Figma and run the
   **Cappy Bridge** plugin (Plugins → Development). The plugin remembers its key; if it asks for one,
   `/cappy-bridge:key` puts it on the clipboard.
2. If several files are open, pass `session` — part of the file name.
3. Before a large change — `checkpoint` with a clear title: a restore point in the version history.

## Addresses (`target`, `parent`, `scope`)

`id:12:34` · `id:12:34.children` · `page` (current) · `page:Name` · `root` · `figma.variables` ·
`$name` (a reference from an earlier batch step).

## $-wrappers in values

| Wrapper | Gives |
|---|---|
| `{"$rgb":"#D4AF37"}`, `{"$rgba":"#D4AF3780"}` | color |
| `{"$paint":{"color":"#FFF","var":"app/bg"}}` | fill; with `var` — bound to a variable |
| `{"$paint":{"gradient":{"angle":90,"stops":[{"pos":0,"color":"#000"}]}}}` | gradient |
| `{"$node":"12:34"}`, `{"$page":"Name"}` | node, page |
| `{"$var":"Collection::name"}`, `{"$collection":"name"}` | variable, variable collection |
| `{"$mode":{"collection":"App","mode":"Dark"}}` | mode id |
| `{"$font":["Inter","Regular"]}` | font, loaded automatically |
| `{"$ref":"name"}` | result of the step with `as: "name"` |
| `{"$bytes":"base64"}` | Uint8Array |

## Operations

- **hello** — file, pages, list of operations.
- **get** `{target, props?, depth?}` — properties of a node or a `figma.*` object.
- **set** `{target, props}` — write properties. `fontName` and `characters` go first; fonts load automatically.
- **call** `{target, method, args?, as?, keep?, quiet?}` — any method: `{"target":"figma","method":"createFrame"}`,
  `{"target":"figma.variables","method":"getLocalVariableCollectionsAsync"}`.
- **create** `{type, name?, resize?:[w,h], props?, parent?, after?, children?, as?}` — a node or a whole tree.
  Types: FRAME, TEXT, RECTANGLE, ELLIPSE, LINE, POLYGON, STAR, VECTOR, COMPONENT, SECTION, PAGE, SVG (`svg`),
  INSTANCE (`component`). `after` — properties that need a parent (e.g. `layoutSizingHorizontal`).
- **find** `{scope?: "page"|"file"|address, types?, name? (regex), where?, fields?, limit?, pages?}`.
  The file's page list only with `pages: true` (or take it from `hello`).
- **tree** `{target?, depth? (2), fields?, limit?, noText?}` — node tree.
- **spec** `{target, depth? (20), limit? (800), hidden?}` — everything needed to build a node 1:1, as a tree:
  `layout` (`dir`, `gap`, `padding` [t,r,b,l], `justify`, `align`, `wrap`; no `gap` — 0, no `justify`/`align` — MIN),
  `w`/`h`, `sizeH`/`sizeV` (FIXED / HUG / FILL), `x`/`y` (only outside auto layout or with `absolute`), `fills`,
  `strokes`, `radius`, `effects`, `opacity`, `clip`, `text` (`chars`, `font`, `weight`, `size`, `lineHeight`,
  `letterSpacing`, `color`, `align`; mixed styles in one text — `runs`), instances have `component` and `props`.
  `vars` and `var` are variable names, `style` / `textStyle` are style names: use them as tokens in code.
  `asset: "svg"` — an icon, not expanded: export it with `figma_export` and `format: "SVG"`;
  `asset: "image"` — an image fill. Default values are omitted.
- **export** — use `figma_export`: PNG/JPG comes back as an image in the response. `path` also saves it to a file
  (SVG and PDF too, e.g. icons). Without `scale` the long side is up to 1600 px.
- **checkpoint** `{title, description?}` — a version in the file history.
- **select** `{targets, show?}` — select and show nodes.
- **batch** — via `figma_batch`: `steps` = `[{"do":"create", ..., "as":"card"}, {"do":"set","target":"$card","props":{...}}]`.
  `atomic: true` removes what was created on error; edits to existing nodes are not rolled back.

## Drawing screens — figma_build

A screen or block in one call, as a tree in a short CSS-like notation. Everything is created in one
job (nothing is left behind on error), a new screen is placed to the right of the others, and the
response has a picture and a map of nodes with ids (use them to edit later with `set`).

```json
{"tree": {"name": "Sign in", "width": 390, "height": 844, "layout": "column", "padding": [64, 24], "gap": 24,
  "fill": "#F6F4EF", "children": [
    {"text": "Welcome back", "size": 28, "weight": 700, "color": "#1C1B19"},
    {"layout": "row", "width": "fill", "height": 52, "align": "center", "crossAlign": "center",
     "fill": "Brand::brand/gold", "radius": "Radius::radius/md",
     "children": [{"text": "Sign in", "size": 16, "weight": 600, "color": "#FFFFFF"}]}]}}
```

- `type`: frame | text | rect | ellipse | line | svg | instance. Default: instance if there is `component`,
  text if there is `text`, otherwise frame.
- Size: `width`/`height` — a number, `"fill"` (stretch inside a parent with layout) or `"hug"`. A frame with
  layout and no size hugs its content; text without a width grows, with a width it wraps.
- Layout: `layout` row|column, `gap` (number or `"auto"` — space between), `padding` n | [v, h] | [t, r, b, l],
  `align` start|center|end|between, `crossAlign` start|center|end|baseline, `wrap`.
- Look: `fill`, `stroke` (+`strokeWidth`), `radius` (n | [tl, tr, br, bl]), `opacity`, `clip`,
  `shadow` {x, y, blur, spread, color, inset}, `absolute` + `x`/`y`.
- Text: `text`, `font` (Inter), `weight` (700 or "Bold"), `size`, `lineHeight` (n | "150%" | "auto"),
  `letterSpacing` (n | "2%"), `color`, `textAlign`.
- Tokens: a color can be `"Collection::name"` instead of `#hex`; `gap`, `padding`, `radius`, `size`, `opacity`
  also accept `"Collection::name"`. Names come from `figma_tokens` (format json). If the file has tokens, draw with them.
- File components: `{"component": "Button", "variant": {"Kind": "Primary"}, "text": "Sign in", "width": "fill"}`.
  `variant` — variant values (missing ones use the default), `properties` — component properties
  (text, boolean), `text` — replace the first text inside, `texts` {"Layer name": "…"} — texts by layer.
- File styles: text gets `"style": "Text/H1"` instead of font/size/weight; frames get `fillStyle`, `effectStyle`.
- Anything else — `props` with any Plugin API properties as is ($-wrappers work).
- `parent: "id:12:34"` — insert into an existing node.

Order: `figma_components` (what already exists: components, variants, styles) and `figma_tokens` (json) →
`figma_build` from existing components, styles and variables → look at the picture → fix with `set`
by id from the map, or rebuild. Draw from scratch only what the file does not have.

## Tools beyond operations

- **figma_selection** — what is selected in Figma. "Build this one" → take the id from here, don't search by name.
- **figma_tokens** `{format?: "css"|"json", path?}` — all variables (by collection and mode), text styles,
  shadows, paint styles. CSS: variable "Collection::name" → `--collection-name` (Latin/Cyrillic lowercased,
  everything else → hyphens), text style → class `.text-<name>`, shadow → `--shadow-<name>`.
  A collection with several modes: the first is `:root`, the others `[data-<collection>="<mode>"]`.
  Done once per project; after that, `vars` from `spec` map to these variables.
- **figma_assets** `{target, dir, format?, scale?}` — all assets of a node into a folder: `asset: svg` → SVG,
  `image` → PNG. Identical ones become one file, names in Latin after the component. The response says which
  node went to which file.
- **figma_compare** `{target, image? | url?, width?, height?, scale?, threshold?, background?}` —
  a "design | result | differences" picture and a list of differing regions, each with its design node.
  `url` — a page with only this block on it; Chrome takes a headless screenshot at the node's size.
  Several at once, one call, a summary per case and one stacked picture:
  `widths: [390, 768, {width: 1440, target: "id:5:6"}]` — responsive: the page at each width against the design
  of that width; `variants: true` with `target` a COMPONENT_SET and a template in `url`/`image`
  (`{Kind}` = that variant's value, `{variant}` = all values hyphenated) — every variant;
  `cases: [{target, url|image, width?, label?}]` — anything else (light/dark, states). Fields missing in a case come from the top level.

## Building a layout 1:1

0. Once per project: `figma_tokens` into the project's CSS file.
1. `figma_export` the block to see what you are building. `figma_assets` the block — all icons and images into the assets folder.
2. `spec` the block — exact values. Do not guess spacing, sizes or colors from the picture.
3. Variables (`vars`, `var`) and styles (`style`, `textStyle`) → project tokens; raw numbers only where
   nothing is bound.
4. `asset: "svg"` → export icons as SVG into the project.
5. Build it and run `figma_compare`. Every differing region is named after a design node — take the `spec`
   of that node and fix the specific value instead of redoing things blindly.
   Repeat until no differences remain (font antialiasing gives small noise — that's fine).

## Tips

- Start with `tree` or `find` with `fields` and a small `depth` — responses are large.
- Many edits — one `figma_batch`, not a dozen `figma_call`.
- A new screen or block — `figma_build`, not `figma_batch` step by step.
- Building a layout: `figma_export` the design before and after — compare by eye with what the code
  produced instead of guessing.
- Errors come back as text with the step number (`шаг 3 (set): …`) — fix that step and retry.
