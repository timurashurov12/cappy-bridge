/**
 * Тексты сайта на русском и английском.
 * Язык: ?lang=en|ru в адресе, иначе выбор, сохранённый переключателем, иначе язык браузера.
 */
export type Language = "ru" | "en";

const storageKey = "cappy-language";

function detectLanguage(): Language {
  const fromAddress = new URLSearchParams(window.location.search).get("lang");
  if (fromAddress === "ru" || fromAddress === "en") return fromAddress;
  const saved = window.localStorage.getItem(storageKey);
  if (saved === "ru" || saved === "en") return saved;
  return navigator.language.toLowerCase().startsWith("ru") ? "ru" : "en";
}

export const language: Language = detectLanguage();
document.documentElement.lang = language;

export function switchLanguage(next: Language) {
  window.localStorage.setItem(storageKey, next);
  const address = new URL(window.location.href);
  address.searchParams.set("lang", next);
  window.location.assign(address.toString());
}

const russian = {
  title: "Cappy Bridge — агент рисует в Figma и верстает по макету",
  description:
    "Плагин для Claude Code и любых MCP-агентов: рисует экраны в Figma из вашей дизайн-системы, переносит макеты в код и сверяет результат с макетом.",
  navigation: { features: "Возможности", compare: "Сверка", install: "Установка", documentation: "Документация" },
  install: "Установить",
  github: "Смотреть на GitHub",
  documentation: "Документация",
  heroFirst: "Агент рисует в Figma",
  heroSecond: "и верстает по макету",
  heroBody:
    "Cappy Bridge даёт Claude Code и любому MCP-агенту прямой доступ к открытому файлу Figma: собрать экран из вашей дизайн-системы, перенести макет в код и сверить результат с макетом.",
  stats: [
    ["11", "инструментов MCP"],
    ["MIT", "открытый код"],
    ["1 файл", "без зависимостей"],
    ["7", "приложений-агентов"],
  ],
  codeHeading: ["  <h1>Все задачи —", "    в одном месте</h1>"],
  codeButton: "    Начать",
  differences: "Отличий: 1,4%",
  worksWith: "Работает там, где работает ваш агент",
  worksWithManual: "Эти подключаются одной командой cappy install. А ещё — любой MCP-клиент: строка cappy mcp в его настройках",
  directionsKicker: "ДВА НАПРАВЛЕНИЯ",
  directionsTitle: "Один мост — и дизайнер, и верстальщик",
  drawKicker: "В FIGMA",
  drawTitle: "Рисует экраны",
  drawBody: "Собирает экран одним вызовом из ваших компонентов, стилей и переменных — и сразу видит картинку результата.",
  drawCode: ['  component: "Кнопка",', '    Вид: "Основная" }'],
  drawButton: "Основная",
  codeKicker: "В КОД",
  codeTitle: "Верстает из Figma",
  codeBody: "figma_code даёт эталон по правилам: flexbox из auto-layout, токены вместо цифр. Агент переносит его в ваш стек.",
  design: "Макет",
  directionsNote: "Могу и так, и так",
  compareKicker: "СВЕРКА",
  compareTitle: ["Не «на глаз»,", "а со сверкой"],
  compareBody:
    "figma_compare снимает страницу, накладывает на макет и показывает, где они расходятся, — с узлом макета у каждой области. Агент правит конкретное значение и сверяет снова. Сглаживание шрифтов в браузере и Figma всё равно чуть отличается — это видно и честно отмечено.",
  compareBullets: ["Несколько ширин экрана за один вызов", "Все варианты компонента разом", "Область отличия → узел макета → значение"],
  panels: ["МАКЕТ", "РЕЗУЛЬТАТ", "ОТЛИЧИЯ"],
  compareRegion: "Button primary · 1:19 — ширина 96 вместо 90: padding 28 → 25",
  compareNote: "Нашла 6 px — правлю",
  featuresKicker: "ВОЗМОЖНОСТИ",
  featuresTitle: "Всё для работы с макетом",
  features: [
    ["Рисует экраны", "figma_build: дерево в записи как CSS, всё одним атомарным заданием."],
    ["Дизайн-система", "Компоненты, варианты, стили и переменные файла — по именам."],
    ["Эталон кода", "figma_code: HTML и CSS по макету с data-figma-id для сверки."],
    ["Сверка", "Картинка отличий и узел макета у каждого. Ширины и варианты разом."],
    ["Токены в CSS", "Переменные с режимами, текстовые стили и тени — одним файлом."],
    ["Ассеты пачкой", "Все иконки и картинки блока в папку проекта, без повторов."],
    ["Без лимитов", "Plugin API на вашем компьютере, а не облачный Figma MCP."],
    ["Только локально", "Мост на 127.0.0.1 с ключом; сайты в браузере не достучатся."],
  ],
  featuresNote: "Всё это — один файл",
  installKicker: "УСТАНОВКА",
  installTitle: ["Пара минут —", "и агент видит Figma"],
  installBody:
    "В Claude Code — две команды, мост скачается сам. В других приложениях — одна строка: cappy install впишет себя в их настройки. Или просто попросите агента установить по инструкции из README.",
  installNote: "Ставится за пару минут",
  otherTab: "Другие",
  terminal: {
    pluginAndBridge: "# плагин и мост",
    keyToClipboard: "# ключ для плагина Figma — в буфер обмена",
    keyCopied: "✓ Ключ в буфере обмена",
    downloadForCursor: "# скачать мост и подключить к Cursor",
    keyForPlugin: "# ключ для плагина Figma",
    restart: "✓ Перезапустите приложение",
  },
  newsKicker: "ЧТО НОВОГО",
  newsTitle: "Что добавили",
  newsBefore: "Полные описания версий — в ",
  newsLink: "Releases на GitHub",
  releases: [
    {
      version: "1.1",
      items: [
        "figma_code — эталонные HTML и CSS узла: flexbox из auto-layout, токены, data-figma-id",
        "figma_compare разом: несколько ширин, все варианты компонента или свой список случаев",
        "cappy install — подключение к Cursor, VS Code, Windsurf, Claude Desktop, Gemini CLI и Codex",
        "Сборки для Mac, Linux и Windows в Releases",
      ],
    },
    { version: "1.0", items: ["figma_build — экран одним вызовом из компонентов и переменных файла", "Мост на Rust одним файлом"] },
  ],
  finalTitle: "Капибара спокойна — макет и код сверены",
  finalBody: "Бесплатно, открытый код, MIT.",
  mascot: "Капибара Cappy",
  disclaimer: "Независимый проект, не связан с Figma, Inc. и Anthropic",
};

const english: typeof russian = {
  title: "Cappy Bridge — the agent designs in Figma and builds from the mockup",
  description:
    "A plugin for Claude Code and any MCP agent: it draws screens in Figma from your design system, turns mockups into code and checks the result against the mockup.",
  navigation: { features: "Features", compare: "Compare", install: "Install", documentation: "Docs" },
  install: "Install",
  github: "View on GitHub",
  documentation: "Documentation",
  heroFirst: "The agent designs in Figma",
  heroSecond: "and builds from the mockup",
  heroBody:
    "Cappy Bridge gives Claude Code and any MCP agent direct access to the file open in Figma: build a screen from your design system, turn a mockup into code and check the result against the mockup.",
  stats: [
    ["11", "MCP tools"],
    ["MIT", "open source"],
    ["1 file", "no dependencies"],
    ["7", "agent apps"],
  ],
  codeHeading: ["  <h1>All your tasks", "    in one place</h1>"],
  codeButton: "    Get started",
  differences: "Difference: 1.4%",
  worksWith: "Works wherever your agent works",
  worksWithManual: "These connect with one cappy install command. Plus any MCP client: a cappy mcp line in its settings",
  directionsKicker: "TWO DIRECTIONS",
  directionsTitle: "One bridge — designer and front-end dev",
  drawKicker: "TO FIGMA",
  drawTitle: "Draws screens",
  drawBody: "Builds a screen in one call from your components, styles and variables — and sees a picture of the result right away.",
  drawCode: ['  component: "Button",', '    Type: "Primary" }'],
  drawButton: "Primary",
  codeKicker: "TO CODE",
  codeTitle: "Builds from Figma",
  codeBody: "figma_code gives a rule-based reference: flexbox from auto-layout, tokens instead of numbers. The agent ports it to your stack.",
  design: "Mockup",
  directionsNote: "I can do both",
  compareKicker: "COMPARE",
  compareTitle: ["Not by eye,", "but checked"],
  compareBody:
    "figma_compare captures the page, overlays it on the mockup and shows where they differ — with the mockup node for each region. The agent fixes the exact value and checks again. Font smoothing in the browser and in Figma still differs a little — that is visible and honestly marked.",
  compareBullets: ["Several screen widths in one call", "All component variants at once", "Difference region → mockup node → value"],
  panels: ["MOCKUP", "RESULT", "DIFFERENCE"],
  compareRegion: "Button primary · 1:19 — width 96 instead of 90: padding 28 → 25",
  compareNote: "Found 6 px — fixing",
  featuresKicker: "FEATURES",
  featuresTitle: "Everything for working with a mockup",
  features: [
    ["Draws screens", "figma_build: a CSS-like tree, all in one atomic job."],
    ["Design system", "The file's components, variants, styles and variables — by name."],
    ["Code reference", "figma_code: HTML and CSS from the mockup with data-figma-id for comparison."],
    ["Compare", "A difference image with the mockup node for each region. Widths and variants at once."],
    ["Tokens to CSS", "Variables with modes, text styles and shadows — in one file."],
    ["Assets in bulk", "All icons and images of a block into your project folder, no duplicates."],
    ["No limits", "The Plugin API on your computer, not the cloud Figma MCP."],
    ["Local only", "The bridge on 127.0.0.1 with a key; websites in the browser can't reach it."],
  ],
  featuresNote: "All of this is one file",
  installKicker: "INSTALL",
  installTitle: ["A couple of minutes —", "and the agent sees Figma"],
  installBody:
    "In Claude Code it's two commands, the bridge downloads itself. In other apps it's one line: cappy install adds itself to their settings. Or just ask the agent to install it following the README.",
  installNote: "Installs in a couple of minutes",
  otherTab: "Others",
  terminal: {
    pluginAndBridge: "# plugin and bridge",
    keyToClipboard: "# key for the Figma plugin — to the clipboard",
    keyCopied: "✓ Key copied to the clipboard",
    downloadForCursor: "# download the bridge and connect it to Cursor",
    keyForPlugin: "# key for the Figma plugin",
    restart: "✓ Restart the app",
  },
  newsKicker: "WHAT'S NEW",
  newsTitle: "What we added",
  newsBefore: "Full release notes are in ",
  newsLink: "Releases on GitHub",
  releases: [
    {
      version: "1.1",
      items: [
        "figma_code — reference HTML and CSS of a node: flexbox from auto-layout, tokens, data-figma-id",
        "figma_compare in one go: several widths, all component variants or your own list of cases",
        "cappy install — connects to Cursor, VS Code, Windsurf, Claude Desktop, Gemini CLI and Codex",
        "Builds for Mac, Linux and Windows in Releases",
      ],
    },
    { version: "1.0", items: ["figma_build — a screen in one call from the file's components and variables", "The bridge in Rust as a single file"] },
  ],
  finalTitle: "The capybara is calm — mockup and code are checked",
  finalBody: "Free, open source, MIT.",
  mascot: "Cappy the capybara",
  disclaimer: "An independent project, not affiliated with Figma, Inc. or Anthropic",
};

export const text = language === "en" ? english : russian;
document.title = text.title;
