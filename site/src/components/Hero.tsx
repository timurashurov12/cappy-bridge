import { motion } from "motion/react";
import type { ReactNode } from "react";
import { Capybara, Icon, PeekingCapybara, isStatic } from "./shared";
import { language, switchLanguage, text } from "../texts";

function LanguageSwitch() {
  return (
    <div className="flex overflow-hidden rounded-[10px] border border-line">
      {(["ru", "en"] as const).map((option) => (
        <button
          key={option}
          type="button"
          onClick={() => option !== language && switchLanguage(option)}
          className={`cursor-pointer border-0 px-3 py-[10px] font-sans text-[14px] font-semibold uppercase leading-[1.21] transition-colors ${
            option === language ? "bg-[#3A2D20] text-light" : "bg-transparent text-muted-light hover:text-light"
          }`}
        >
          {option}
        </button>
      ))}
    </div>
  );
}

const repository = "https://github.com/timurashurov12/cappy-bridge";

function Nav() {
  return (
    <nav
      className="flex items-center justify-between px-5 py-[22px] md:px-10 xl:px-24"
      data-figma-id="1:1750"
    >
      <a href="#top" className="flex items-center gap-3" data-figma-id="1:1751">
        <Capybara size={36} radius={9} />
        <span className="text-[19px] font-bold leading-[1.21] text-light">Cappy Bridge</span>
      </a>
      <div className="hidden items-center gap-9 lg:flex" data-figma-id="1:1754">
        {[
          [text.navigation.features, "#features"],
          [text.navigation.compare, "#compare"],
          [text.navigation.install, "#install"],
          [text.navigation.documentation, `${repository}#readme`],
        ].map(([label, link]) => (
          <a key={label} href={link} className="text-[15px] font-medium leading-[1.21] text-muted-light transition-colors hover:text-light">
            {label}
          </a>
        ))}
      </div>
      <div className="flex gap-3" data-figma-id="1:1759">
        <a
          href={repository}
          className="hidden rounded-[10px] border border-line px-[18px] py-[10px] text-[15px] font-semibold leading-[1.21] text-light transition-colors hover:border-muted sm:block"
        >
          ★ GitHub
        </a>
        <LanguageSwitch />
        <a
          href="#install"
          className="rounded-[10px] bg-accent px-[18px] py-[10px] text-[15px] font-semibold leading-[1.21] text-dark transition-transform hover:-translate-y-0.5"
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

function Window({ title, light, children, figmaId }: { title: string; light?: boolean; children: ReactNode; figmaId?: string }) {
  return (
    <div
      data-figma-id={figmaId}
      className={`flex h-[300px] w-full max-w-[380px] flex-col overflow-hidden rounded-[14px] border shadow-[0_24px_48px_#00000059] ${
        light ? "border-border bg-white" : "border-line bg-panel"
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

function CodeWindow() {
  return (
    <Window title="Hero.tsx">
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

function Connector({ label, delay }: { label: string; delay: number }) {
  return (
    <div className="flex shrink-0 flex-col items-center gap-[10px]">
      <motion.span
        className="flex size-10 rotate-90 items-center justify-center rounded-full bg-gold lg:rotate-0"
        animate={isStatic ? undefined : { scale: [1, 1.12, 1] }}
        transition={{ duration: 1.6, repeat: Infinity, delay, repeatDelay: 1.2 }}
      >
        <Icon name="arrow" color="#15110D" size={20} />
      </motion.span>
      <span className="font-mono text-[12px] leading-4 text-gold">{label}</span>
    </div>
  );
}

function DiffBadge() {
  const badge = (
    <span className="flex items-center gap-2 rounded-full bg-green px-[14px] py-[9px] shadow-[0_8px_20px_#4CC38A55]">
      <Icon name="check" color="#0F2A1C" size={16} />
      <span className="whitespace-nowrap text-[14px] font-bold leading-[1.21] text-[#0F2A1C]">{text.differences}</span>
    </span>
  );
  if (isStatic) {
    return (
      <div className="absolute left-[206px] top-[250px]" data-figma-id="1:1861">
        {badge}
      </div>
    );
  }
  return (
    <motion.div
      className="absolute left-[206px] top-[250px]"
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
  const stats = text.stats;
  return (
    <header id="top" className="bg-dark" data-figma-id="1:1749">
      <div className="mx-auto max-w-[1440px]">
        <Nav />
        <div
          className="relative flex flex-col items-center gap-6 px-5 pb-16 pt-14 text-center md:px-10 xl:px-40"
          data-figma-id="1:1764"
        >
          <h1 className="m-0 text-[40px] font-extrabold leading-[46px] tracking-[-1px] sm:text-[56px] sm:leading-[62px] lg:text-[76px] lg:leading-[84px] lg:tracking-[-2px]">
            <motion.span
              className="block text-light"
              initial={isStatic ? false : { opacity: 0, y: 24 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.6, delay: 0.1 }}
            >
              {text.heroFirst}
            </motion.span>
            <motion.span
              className="block text-accent"
              initial={isStatic ? false : { opacity: 0, y: 24 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.6, delay: 0.25 }}
            >
              {text.heroSecond}
            </motion.span>
          </h1>
          <motion.p
            className="m-0 max-w-[880px] text-balance text-[17px] leading-[28px] text-muted-light lg:text-[19px] lg:leading-[31px]"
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
              className="group flex items-center justify-center gap-[10px] rounded-xl bg-accent px-7 py-[17px] shadow-[0_12px_32px_#E8804A55] transition-transform hover:-translate-y-0.5"
            >
              <span className="text-[17px] font-bold leading-[1.21] text-dark">{text.install}</span>
              <span className="transition-transform group-hover:translate-x-1">
                <Icon name="arrow" color="#15110D" size={18} />
              </span>
            </a>
            <a
              href={repository}
              data-figma-id="1:1777"
              className="rounded-xl border border-line bg-[#1D1711] px-7 py-[17px] text-[17px] font-semibold leading-[1.21] text-light transition-colors hover:border-muted"
            >
              {text.github}
            </a>
          </div>
          <PeekingCapybara className="bottom-0 right-[7%]" size={260} mirror />
          <div className="grid grid-cols-2 gap-x-14 gap-y-6 pt-3 sm:flex" data-figma-id="1:1779">
            {stats.map(([value, label]) => (
              <div key={label} className="flex flex-col items-center gap-1">
                <span className="text-[26px] font-extrabold leading-8 text-light">{value}</span>
                <span className="text-[13px] font-medium leading-[18px] text-muted-light">{label}</span>
              </div>
            ))}
          </div>
        </div>
        <div
          className="relative flex flex-col items-center justify-center gap-5 px-5 pb-[104px] md:px-10 lg:flex-row lg:px-16"
          data-figma-id="1:1792"
        >
          <Window title="Figma — Landing" light>
            <MiniPage />
          </Window>
          <Connector label="figma_code" delay={0} />
          <CodeWindow />
          <Connector label="figma_compare" delay={0.8} />
          <div className="relative h-[300px] w-full max-w-[380px]" data-figma-id="1:1840">
            <Window title="localhost:3000" light>
              <MiniPage appear />
            </Window>
            <DiffBadge />
          </div>
        </div>
      </div>
    </header>
  );
}
