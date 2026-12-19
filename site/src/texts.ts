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
  title: "Cappy Bridge — капибары не спешат, но верстают быстро",
  description:
    "Плагин для Claude Code и любых MCP-агентов: рисует экраны в Figma из вашей дизайн-системы, переносит макеты в код и сверяет результат с макетом.",
  navigation: { features: "Возможности", compare: "Сверка", install: "Установка", documentation: "Документация" },
  install: "Установить",
  github: "Смотреть на GitHub",
  documentation: "Документация",
  heroFirst: "Капибары не спешат.",
  heroSecond: "Но верстают быстро",
  themeDark: "Тёмная тема",
  themeLight: "Светлая тема",
  localNote: "Мост работает только на вашем компьютере (127.0.0.1) — без своих серверов и регистрации",
  heroBody:
    "Cappy Bridge — мост между вашим агентом и Figma. Claude Code или любой MCP-агент собирает экраны из вашей дизайн-системы, переносит макеты в код и сверяет результат — без суеты, как капибара.",
  stats: [
    ["11", "инструментов MCP"],
    ["MIT", "открытый код"],
    ["1 файл", "без зависимостей"],
    ["7", "приложений-агентов"],
  ],
  codeHeading: ["  <h1>Все задачи —", "    в одном месте</h1>"],
  codeButton: "    Начать",
  differences: "Отличий: 1,4%",
  worksWith: "Капибара уживается с любым агентом",
  worksWithManual: "Эти подключаются одной командой cappy install. А ещё — любой MCP-клиент: строка cappy mcp в его настройках",
  directionsKicker: "ДВА НАПРАВЛЕНИЯ",
  directionsTitle: "Одна капибара — и дизайнер, и верстальщик",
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
  compareTitle: ["Капибара не верит", "на глаз"],
  compareBody:
    "figma_compare снимает страницу, накладывает на макет и показывает, где они расходятся, — с узлом макета у каждой области. Агент правит значение и сверяет снова. Разница в сглаживании шрифтов остаётся — и честно видна.",
  compareBullets: ["Несколько ширин экрана за один вызов", "Все варианты компонента разом", "Область отличия → узел макета → значение"],
  panels: ["МАКЕТ", "РЕЗУЛЬТАТ", "ОТЛИЧИЯ"],
  compareRegion: "Button primary · 1:19 — ширина 96 вместо 90: padding 28 → 25",
  compareNote: "Нашла 6 px — правлю",
  featuresKicker: "ВОЗМОЖНОСТИ",
  featuresTitle: "Что умеет капибара",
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
  installTitle: ["Пара минут —", "и капибара в Figma"],
  installBody:
    "Проще всего — попросить своего агента: он сам поставит мост и плагин. Или вручную: в Claude Code — две команды, в других приложениях — одна строка cappy install.",
  installNote: "Ставится за пару минут",
  otherTab: "Другие",
  agentTab: "Через агента",
  agentPrompt: "Установи Cappy Bridge по инструкции из https://github.com/timurashurov12/cappy-bridge#установить-через-агента",
  copy: "Копировать",
  copied: "Скопировано",
  terminal: {
    tellAgent: "# скажите агенту — Claude Code, Cursor, Codex…",
    agentDoes: "# агент поставит мост и скачает плагин Figma,",
    agentAsks: "# от вас — только импортировать плагин в Figma",
    agentCheck: "✓ figma_status: pluginAlive: true",
    pluginAndBridge: "# плагин и мост",
    keyToClipboard: "# ключ для плагина Figma — в буфер обмена",
    keyCopied: "✓ Ключ в буфере обмена",
    downloadForCursor: "# скачать мост и подключить к Cursor",
    keyForPlugin: "# ключ для плагина Figma",
    restart: "✓ Перезапустите приложение",
  },
  releasesLink: "Что нового в 1.1 →",
  finalTitle: "Капибара спокойна — макет и код сверены",
  finalBody: "Бесплатно, открытый код, MIT.",
  mascot: "Капибара Cappy",
  footerTagline: ["Мост между агентом и Figma.", "Собран капибарами."],
  footerProduct: "Продукт",
  footerResources: "Ресурсы",
  footerLinks: { features: "Возможности", compare: "Сверка", install: "Установка", releases: "Что нового", documentation: "Документация", releasesRaw: "Releases", issues: "Issues", license: "Лицензия MIT" },
  disclaimer: "Независимый проект, не связан с Figma, Inc., Anthropic и другими упомянутыми компаниями. Названия и логотипы принадлежат их владельцам",
};

const english: typeof russian = {
  title: "Cappy Bridge — the agent designs in Figma and builds from the mockup",
  description:
    "A plugin for Claude Code and any MCP agent: it draws screens in Figma from your design system, turns mockups into code and checks the result against the mockup.",
  navigation: { features: "Features", compare: "Compare", install: "Install", documentation: "Docs" },
  install: "Install",
  github: "View on GitHub",
  documentation: "Documentation",
  heroFirst: "Capybaras never rush.",
  heroSecond: "But they build fast",
  themeDark: "Dark theme",
  themeLight: "Light theme",
  localNote: "The bridge runs only on your computer (127.0.0.1) — no servers of its own, no sign-up",
  heroBody:
    "Cappy Bridge connects your agent to Figma. Claude Code or any MCP agent builds screens from your design system, turns mockups into code and checks the result — no fuss, like a capybara.",
  stats: [
    ["11", "MCP tools"],
    ["MIT", "open source"],
    ["1 file", "no dependencies"],
    ["7", "agent apps"],
  ],
  codeHeading: ["  <h1>All your tasks", "    in one place</h1>"],
  codeButton: "    Get started",
  differences: "Difference: 1.4%",
  worksWith: "The capybara gets along with any agent",
  worksWithManual: "These connect with one cappy install command. Plus any MCP client: a cappy mcp line in its settings",
  directionsKicker: "TWO DIRECTIONS",
  directionsTitle: "One capybara — designer and front-end dev",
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
  compareTitle: ["The capybara doesn't", "trust its eyes"],
  compareBody:
    "figma_compare captures the page, overlays it on the mockup and shows where they differ — with the mockup node for each region. The agent fixes the value and checks again. Font smoothing differences remain — and are honestly shown.",
  compareBullets: ["Several screen widths in one call", "All component variants at once", "Difference region → mockup node → value"],
  panels: ["MOCKUP", "RESULT", "DIFFERENCE"],
  compareRegion: "Button primary · 1:19 — width 96 instead of 90: padding 28 → 25",
  compareNote: "Found 6 px — fixing",
  featuresKicker: "FEATURES",
  featuresTitle: "What the capybara can do",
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
  installTitle: ["A couple of minutes —", "and the capybara is in Figma"],
  installBody:
    "The easiest way is to ask your agent: it installs the bridge and the plugin itself. Or by hand: two commands in Claude Code, one cappy install line in other apps.",
  installNote: "Installs in a couple of minutes",
  otherTab: "Others",
  agentTab: "Via agent",
  agentPrompt: "Install Cappy Bridge following https://github.com/timurashurov12/cappy-bridge#установить-через-агента",
  copy: "Copy",
  copied: "Copied",
  terminal: {
    tellAgent: "# tell your agent — Claude Code, Cursor, Codex…",
    agentDoes: "# the agent installs the bridge and downloads the Figma plugin,",
    agentAsks: "# you only import the plugin into Figma",
    agentCheck: "✓ figma_status: pluginAlive: true",
    pluginAndBridge: "# plugin and bridge",
    keyToClipboard: "# key for the Figma plugin — to the clipboard",
    keyCopied: "✓ Key copied to the clipboard",
    downloadForCursor: "# download the bridge and connect it to Cursor",
    keyForPlugin: "# key for the Figma plugin",
    restart: "✓ Restart the app",
  },
  releasesLink: "What's new in 1.1 →",
  finalTitle: "The capybara is calm — mockup and code are checked",
  finalBody: "Free, open source, MIT.",
  mascot: "Cappy the capybara",
  footerTagline: ["The bridge between your agent and Figma.", "Built by capybaras."],
  footerProduct: "Product",
  footerResources: "Resources",
  footerLinks: { features: "Features", compare: "Compare", install: "Install", releases: "What's new", documentation: "Docs", releasesRaw: "Releases", issues: "Issues", license: "MIT license" },
  disclaimer: "An independent project, not affiliated with Figma, Inc., Anthropic or other companies mentioned. Names and logos belong to their owners",
};

export const text = language === "en" ? english : russian;
document.title = text.title;
