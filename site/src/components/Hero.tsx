import { AnimatePresence, motion } from "motion/react";
import { siGithub } from "simple-icons";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { Capybara, Icon, capybaraVariantUrl, isStatic } from "./shared";
import { language, switchLanguage, text, type Language } from "../texts";

/** Флаги рисуем сами: эмодзи-флаги Windows не показывает. */
function Flag({ option }: { option: Language }) {
  return option === "ru" ? (
    <svg width="20" height="14" viewBox="0 0 3 2" aria-hidden="true" className="shrink-0 rounded-[2px]">
      <rect width="3" height="2" fill="#fff" />
      <rect y="0.667" width="3" height="0.667" fill="#0039A6" />
      <rect y="1.333" width="3" height="0.667" fill="#D52B1E" />
    </svg>
  ) : (
    <svg width="20" height="14" viewBox="0 0 60 30" aria-hidden="true" className="shrink-0 rounded-[2px]" preserveAspectRatio="none">
      <clipPath id="flag-union">
        <path d="M0,0 v30 h60 v-30 z" />
      </clipPath>
      <g clipPath="url(#flag-union)">
        <path d="M0,0 v30 h60 v-30 z" fill="#012169" />
        <path d="M0,0 L60,30 M60,0 L0,30" stroke="#fff" strokeWidth="6" />
        <path d="M0,0 L60,30 M60,0 L0,30" stroke="#C8102E" strokeWidth="2" />
        <path d="M30,0 v30 M0,15 h60" stroke="#fff" strokeWidth="10" />
        <path d="M30,0 v30 M0,15 h60" stroke="#C8102E" strokeWidth="6" />
      </g>
    </svg>
  );
}

const languageNames: Record<Language, string> = { ru: "Русский", en: "English" };

function initialDark() {
  const saved = localStorage.getItem("theme");
  return saved ? saved === "dark" : window.matchMedia("(prefers-color-scheme: dark)").matches;
}

export function ThemeSwitch() {
  const [dark, setDark] = useState(initialDark);
  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
  }, [dark]);
  const toggle = () => {
    localStorage.setItem("theme", dark ? "light" : "dark");
    setDark(!dark);
  };
  return (
    <button
      type="button"
      onClick={toggle}
      aria-label={dark ? text.themeLight : text.themeDark}
      title={dark ? text.themeLight : text.themeDark}
      className="flex size-[39px] shrink-0 cursor-pointer items-center justify-center rounded-full border border-border bg-card text-ink transition-colors hover:border-muted"
    >
      <svg width={18} height={18} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
        {dark ? (
          <>
            <circle cx="12" cy="12" r="4" />
            <path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" />
          </>
        ) : (
          <path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8Z" />
        )}
      </svg>
    </button>
  );
}

export function LanguageSwitch({ upward = false }: { upward?: boolean }) {
  const [open, setOpen] = useState(false);
  const container = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (event: MouseEvent | KeyboardEvent) => {
      if (event instanceof KeyboardEvent ? event.key === "Escape" : !container.current?.contains(event.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", close);
    document.addEventListener("keydown", close);
    return () => {
      document.removeEventListener("mousedown", close);
      document.removeEventListener("keydown", close);
    };
  }, [open]);
  return (
    <div ref={container} className="relative">
      <button
        type="button"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-label={languageNames[language]}
        onClick={() => setOpen((value) => !value)}
        className="flex h-full cursor-pointer items-center gap-2 rounded-full border border-border bg-card px-3 py-[10px] font-sans text-[14px] font-semibold uppercase leading-[1.21] text-ink transition-colors hover:border-muted"
      >
        <Flag option={language} />
        {language}
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" aria-hidden="true" className={`transition-transform ${open ? "rotate-180" : ""}`}>
          <path d="m6 9 6 6 6-6" />
        </svg>
      </button>
      <AnimatePresence>
        {open && (
          <motion.ul
            role="listbox"
            initial={{ opacity: 0, y: -6 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -6 }}
            transition={{ duration: 0.15 }}
            className={`absolute right-0 ${upward ? "bottom-[calc(100%+8px)]" : "top-[calc(100%+8px)]"} z-30 m-0 flex min-w-[160px] list-none flex-col gap-1 rounded-xl border border-border bg-card p-1 shadow-[0_16px_40px_#5A341833]`}
          >
            {(["ru", "en"] as const).map((option) => (
              <li key={option} role="option" aria-selected={option === language}>
                <button
                  type="button"
                  onClick={() => (option === language ? setOpen(false) : switchLanguage(option))}
                  className={`flex w-full cursor-pointer items-center gap-3 rounded-lg border-0 px-3 py-[9px] text-left font-sans text-[14px] font-medium leading-[1.21] transition-colors ${
                    option === language ? "bg-banner text-ink" : "bg-transparent text-muted hover:bg-page hover:text-ink"
                  }`}
                >
                  <Flag option={option} />
                  {languageNames[option]}
                </button>
              </li>
            ))}
          </motion.ul>
        )}
      </AnimatePresence>
    </div>
  );
}

const repository = "https://github.com/timurashurov12/cappy-bridge";

export function Nav() {
  return (
    <nav
      className="mx-auto flex max-w-[1440px] items-center justify-between px-5 py-[22px] md:px-10 xl:px-24"
      data-figma-id="1:1750"
    >
      <a href="#top" className="flex items-center gap-3" data-figma-id="1:1751">
        <Capybara size={40} radius={0} />
        <span className="whitespace-nowrap text-[19px] font-bold leading-[1.21] text-ink">Cappy Bridge</span>
      </a>
      <div className="hidden items-center gap-9 xl:flex" data-figma-id="1:1754">
        {[
          [text.navigation.features, "#features"],
          [text.navigation.compare, "#compare"],
          [text.navigation.install, "#install"],
          [text.navigation.documentation, `${repository}#readme`],
        ].map(([label, link]) => (
          <a key={label} href={link} className="text-[15px] font-medium leading-[1.21] text-muted transition-colors hover:text-ink">
            {label}
          </a>
        ))}
      </div>
      <div className="flex gap-3" data-figma-id="1:1759">
        <a
          href={repository}
          className="hidden whitespace-nowrap rounded-full border border-border bg-card px-[18px] py-[10px] text-[15px] font-semibold leading-[1.21] text-ink transition-colors hover:border-muted sm:block"
        >
          ★ GitHub
        </a>
        <ThemeSwitch />
        <LanguageSwitch />
        <a
          href="#install"
          className="hidden whitespace-nowrap rounded-full bg-cta px-[18px] sm:block py-[10px] text-[15px] font-semibold leading-[1.21] text-white transition-transform hover:-translate-y-0.5"
        >
          {text.install}
        </a>
      </div>
    </nav>
  );
}

function Dots() {
  return (
    <div className="flex gap-[7px]">
      {["#FF5F57", "#FEBC2E", "#28C840"].map((color) => (
        <span key={color} className="size-[10px] rounded-full" style={{ background: color }} />
      ))}
    </div>
  );
}

/** Тёмная тема: вместо светлой картинки — стикер капибары с тёплым свечением. */
function NightCapybara({ className }: { className: string }) {
  return (
    <div className={`absolute hidden aspect-[0.95] dark:block ${className}`}>
      <span className="absolute inset-[-25%] rounded-full bg-[radial-gradient(circle,#E8804A40,transparent_70%)]" />
      <img src={capybaraVariantUrl("laptop")} alt="" className="relative h-full w-full" />
    </div>
  );
}

function Window({ title, light, children, figmaId, className = "flex h-[300px] w-full max-w-[380px] lg:w-[380px] lg:shrink-0" }: { title: string; light?: boolean; children: ReactNode; figmaId?: string; className?: string }) {
  return (
    <div
      data-figma-id={figmaId}
      className={`${className} flex-col overflow-hidden rounded-[14px] border shadow-[0_24px_48px_#5A341826] ${
        light ? "stay-light border-border bg-card" : "border-line bg-panel"
      }`}
    >
      <div className={`flex items-center gap-[14px] px-4 py-3 ${light ? "bg-[#F4EBDD]" : "bg-panel-2"}`}>
        <Dots />
        <span className={`text-[13px] font-medium leading-[1.21] ${light ? "text-muted" : "text-muted-light"}`}>{title}</span>
      </div>
      <div className="flex flex-1 flex-col gap-[10px] p-[18px]">{children}</div>
    </div>
  );
}

/** Маленький экран: одинаковый в Figma и в браузере. `appear` — блоки появляются по очереди. */
function MiniPage({ appear }: { appear?: boolean }) {
  const block = (className: string, index: number) =>
    appear && !isStatic ? (
      <motion.span
        className={className}
        initial={{ opacity: 0, scaleX: 0.3 }}
        whileInView={{ opacity: 1, scaleX: 1 }}
        viewport={{ once: true }}
        style={{ originX: 0 }}
        transition={{ delay: 2.2 + index * 0.12, duration: 0.35 }}
      />
    ) : (
      <span className={className} />
    );
  return (
    <>
      <div className="flex items-center justify-between">
        {block("block h-2 w-[46px] rounded bg-[#D8C7AE]", 0)}
        {block("block h-[10px] w-[30px] rounded-[5px] bg-accent", 1)}
      </div>
      <div className="flex flex-col gap-2 py-[14px]">
        {block("block h-3 w-[170px] rounded-md bg-ink", 2)}
        {block("block h-3 w-[120px] rounded-md bg-ink", 3)}
        {block("block h-[6px] w-[150px] rounded-[3px] bg-[#CDBCA4]", 4)}
        {block("block h-[18px] w-16 rounded-md bg-accent", 5)}
      </div>
      <div className="flex gap-2">
        {[6, 7, 8].map((index) => (
          <div key={index} className="flex-1">
            {block("block h-[58px] w-full rounded-lg bg-[#F6EEE2]", index)}
          </div>
        ))}
      </div>
    </>
  );
}

const codeLines: [string, string][] = [
  ['<section className="hero">', "text-code-tag"],
  [text.codeHeading[0], "text-light"],
  [text.codeHeading[1], "text-light"],
  ['  <Button variant="primary">', "text-code-attr"],
  [text.codeButton, "text-light"],
  ["  </Button>", "text-code-attr"],
  ["</section>", "text-code-tag"],
];

function CodeWindow({ className }: { className?: string }) {
  return (
    <Window title="Hero.tsx" className={className}>
      {codeLines.map(([line, color], index) =>
        isStatic ? (
          <span key={index} className={`whitespace-pre font-mono text-[13px] leading-[22px] ${color}`}>
            {line}
          </span>
        ) : (
          <motion.span
            key={index}
            className={`whitespace-pre font-mono text-[13px] leading-[22px] ${color}`}
            initial={{ opacity: 0, x: -8 }}
            whileInView={{ opacity: 1, x: 0 }}
            viewport={{ once: true }}
            transition={{ delay: 0.9 + index * 0.16, duration: 0.3 }}
          >
            {line}
          </motion.span>
        ),
      )}
    </Window>
  );
}

function DiffBadge({ position = "left-[206px] top-[250px]" }: { position?: string }) {
  const badge = (
    <span className="flex items-center gap-2 rounded-full bg-green px-[14px] py-[9px] shadow-[0_8px_20px_#4CC38A55]">
      <Icon name="check" color="#0F2A1C" size={16} />
      <span className="whitespace-nowrap text-[14px] font-bold leading-[1.21] text-[#0F2A1C]">{text.differences}</span>
    </span>
  );
  if (isStatic) {
    return (
      <div className={`absolute ${position}`} data-figma-id="1:1861">
        {badge}
      </div>
    );
  }
  return (
    <motion.div
      className={`absolute ${position}`}
      data-figma-id="1:1861"
      initial={{ opacity: 0, scale: 0.5, y: 10 }}
      whileInView={{ opacity: 1, scale: 1, y: 0 }}
      viewport={{ once: true }}
      transition={{ delay: 3.4, type: "spring", stiffness: 260, damping: 15 }}
    >
      {badge}
    </motion.div>
  );
}

export default function Hero() {
  return (
    <header id="top" className="bg-page" data-figma-id="1:1749">
      <div className="mx-auto max-w-[1440px]">
        <div
          className="relative flex flex-col items-center gap-6 px-5 pb-6 pt-14 text-center md:px-10 xl:px-40"
          data-figma-id="1:1764"
        >
          <h1 className="m-0 text-[40px] font-extrabold leading-[46px] tracking-[-1px] sm:text-[56px] sm:leading-[62px] lg:text-[76px] lg:leading-[84px] lg:tracking-[-2px]">
            <motion.span
              className="block text-ink"
              initial={isStatic ? false : { opacity: 0, y: 24 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.6, delay: 0.1 }}
            >
              {text.heroFirst}
            </motion.span>
            <motion.span
              className="mt-2 block bg-gradient-to-r from-accent to-violet bg-clip-text pb-2 text-transparent lg:mt-6"
              initial={isStatic ? false : { opacity: 0, y: 24 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.6, delay: 0.25 }}
            >
              {text.heroSecond}
            </motion.span>
          </h1>
          <motion.p
            className="m-0 max-w-[880px] text-balance text-[17px] leading-[28px] text-muted lg:text-[19px] lg:leading-[31px]"
            initial={isStatic ? false : { opacity: 0 }}
            animate={{ opacity: 1 }}
            transition={{ duration: 0.6, delay: 0.45 }}
          >
            {text.heroBody}
          </motion.p>
          <div className="flex flex-col gap-[14px] sm:flex-row" data-figma-id="1:1771">
            <a
              href="#install"
              data-figma-id="1:1772"
              className="group flex items-center justify-center gap-[10px] rounded-full bg-accent px-[30px] py-[17px] shadow-[0_12px_32px_#E8804A55] transition-transform hover:-translate-y-0.5"
            >
              <span className="text-[17px] font-bold leading-[1.21] text-white">{text.install}</span>
              <span className="transition-transform group-hover:translate-x-1">
                <Icon name="arrow" color="#FFFFFF" size={18} />
              </span>
            </a>
            <a
              href={repository}
              data-figma-id="1:1777"
              className="flex items-center justify-center gap-[10px] rounded-full border border-border bg-card px-[30px] py-[17px] text-[17px] font-semibold leading-[1.21] text-ink transition-colors hover:border-muted"
            >
              <svg width={20} height={20} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true" className="shrink-0">
                <path d={siGithub.path} />
              </svg>
              {text.github}
            </a>
          </div>
          <p className="relative z-10 m-0 flex items-center gap-2 rounded-full border border-border bg-card/70 px-4 py-2 text-[14px] font-medium leading-5 text-muted">
            <Icon name="shield" color="#5F9B7E" size={16} />
            {text.localNote}
          </p>
        </div>
        <div className="px-5 pb-16 md:px-10 lg:px-12" data-figma-id="1:1792">
          {/* Сцена: картинка с капибарой на мостике, поверх — настоящие окна кода и макета. */}
          <div
            className="relative mx-auto hidden aspect-[1344/756] w-full max-w-[1344px] lg:-mt-12 lg:block"
          >
            <div
              className="absolute inset-0 bg-contain bg-center bg-no-repeat dark:hidden"
              style={{ backgroundImage: `url(${import.meta.env.BASE_URL}scene.jpg)` }}
            />
            <NightCapybara className="left-1/2 top-[22%] h-[58%] -translate-x-1/2" />
            <div className="absolute left-[3.65%] top-[18.9%] h-[52.9%] w-[31.4%]">
              <CodeWindow className="flex h-full w-full" />
            </div>
            <div className="absolute left-[64.96%] top-[18.9%] h-[52.9%] w-[31.4%]">
              <Window title="Figma — Landing" light className="flex h-full w-full">
                <MiniPage appear />
              </Window>
              <DiffBadge position="bottom-4 right-4" />
            </div>
          </div>
          {/* Телефон: капибара на мостике, окна кода и макета веером поверх низа картинки. */}
          <div className="relative mx-auto h-[500px] w-full max-w-[340px] overflow-x-clip lg:hidden">
            <NightCapybara className="left-1/2 top-5 h-[300px] -translate-x-1/2" />
            <div
              className="h-[400px] w-full bg-no-repeat dark:invisible"
              style={{ backgroundImage: `url(${import.meta.env.BASE_URL}scene.jpg)`, backgroundSize: "auto 600px", backgroundPosition: "50% 45%", maskImage: "radial-gradient(ellipse 50% 50% at 50% 50%, #000 72%, transparent 100%)", WebkitMaskImage: "radial-gradient(ellipse 50% 50% at 50% 50%, #000 72%, transparent 100%)" }}
            />
            <div className="absolute left-0 top-[290px] w-[340px] origin-top-left -rotate-3 scale-[0.62]">
              <CodeWindow className="flex h-[300px] w-full" />
            </div>
            <div className="absolute right-0 top-[320px] w-[340px] origin-top-right rotate-2 scale-[0.62]">
              <Window title="Figma — Landing" light className="flex h-[280px] w-full">
                <MiniPage appear />
              </Window>
              <DiffBadge position="bottom-4 right-4" />
            </div>
          </div>
        </div>
      </div>
    </header>
  );
}
