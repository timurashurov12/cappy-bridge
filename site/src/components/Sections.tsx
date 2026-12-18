import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState, type ReactNode } from "react";
import {
  siAlibabacloud,
  siClaude,
  siCline,
  siCodebuddy,
  siCursor,
  siGithubcopilot,
  siGooglegemini,
  siJetbrains,
  siKimi,
  siOpencode,
  siQwen,
  siTrae,
  siWarp,
  siWindsurf,
  siZedindustries,
  type SimpleIcon,
} from "simple-icons";
import { text } from "../texts";
import { siGithub } from "simple-icons";
import { LanguageSwitch } from "./Hero";
import { CapybaraNote, Icon, Reveal, capybaraUrl, capybaraVariantUrl, isStatic, showExtras } from "./shared";

const repository = "https://github.com/timurashurov12/cappy-bridge";
const sectionPadding = "px-5 py-16 md:px-10 md:py-20 xl:px-24 xl:py-[104px]";

function Kicker({ children, color }: { children: ReactNode; color: string }) {
  return (
    <span className="text-[13px] font-bold leading-[1.21] tracking-[1.5px]" style={{ color }}>
      {children}
    </span>
  );
}

// ── Работает с ───────────────────────────────────────────────

/** Логотип из Simple Icons в фирменном цвете. */
function BrandIcon({ icon }: { icon: SimpleIcon }) {
  return (
    <svg width={18} height={18} viewBox="0 0 24 24" fill={`#${icon.hex}`} aria-hidden="true" className="shrink-0">
      <path d={icon.path} />
    </svg>
  );
}

function AppPill({ name, icon, index }: { name: string; icon: ReactNode; index: number }) {
  return (
    <motion.span
      className="flex items-center gap-2 rounded-full border border-border bg-card px-[18px] py-[10px] text-[16px] font-semibold leading-[1.21] text-ink"
      initial={isStatic ? false : { opacity: 0, y: 12 }}
      whileInView={{ opacity: 1, y: 0 }}
      whileHover={isStatic ? undefined : { y: -3 }}
      viewport={{ once: true }}
      transition={{ delay: Math.min(index, 14) * 0.04 }}
    >
      {icon}
      {name}
    </motion.span>
  );
}

const plug = <Icon name="plug" color="#7D6A55" size={18} />;

/** Подключаются одной командой: `cappy install <app>`. */
const installableApps: [string, ReactNode][] = [
  ["Claude Code", <BrandIcon icon={siClaude} />],
  ["Claude Desktop", <BrandIcon icon={siClaude} />],
  ["Cursor", <BrandIcon icon={siCursor} />],
  ["VS Code", <Icon name="code" color="#2F80D1" size={18} />],
  ["Windsurf", <BrandIcon icon={siWindsurf} />],
  ["Codex CLI", <Icon name="terminal" color="currentColor" size={18} />],
  ["Gemini CLI", <BrandIcon icon={siGooglegemini} />],
];

/** Подключаются вручную: строка `cappy mcp` в их настройках MCP-серверов. */
const manualApps: [string, ReactNode][] = [
  ["GitHub Copilot", <BrandIcon icon={siGithubcopilot} />],
  ["JetBrains", <BrandIcon icon={siJetbrains} />],
  ["Zed", <BrandIcon icon={siZedindustries} />],
  ["Cline", <BrandIcon icon={siCline} />],
  ["Roo Code", plug],
  ["Continue", plug],
  ["Kiro", plug],
  ["Warp", <BrandIcon icon={siWarp} />],
  ["opencode", <BrandIcon icon={siOpencode} />],
  ["Goose", plug],
  ["Trae", <BrandIcon icon={siTrae} />],
  ["Qwen Code", <BrandIcon icon={siQwen} />],
  ["Kimi CLI", <BrandIcon icon={siKimi} />],
  ["CodeBuddy", <BrandIcon icon={siCodebuddy} />],
  ["Tongyi Lingma", <BrandIcon icon={siAlibabacloud} />],
  ["Cherry Studio", plug],
];

export function WorksWith() {
  return (
    <section className="relative bg-page" data-figma-id="1:1865">
      <div className="mx-auto flex max-w-[1440px] flex-col items-center gap-[18px] px-5 py-10 md:px-10 xl:px-24">
        <span className="text-[15px] font-semibold leading-[1.21] text-muted">{text.worksWith}</span>
        <div className="flex flex-wrap justify-center gap-3" data-figma-id="1:1867">
          {installableApps.map(([name, icon], index) => (
            <AppPill key={name} name={name} icon={icon} index={index} />
          ))}
        </div>
        {showExtras && (
          <>
            <span className="pt-4 text-center text-[15px] font-semibold leading-[1.21] text-muted">{text.worksWithManual}</span>
            <div className="flex max-w-[1180px] flex-wrap justify-center gap-3">
              {manualApps.map(([name, icon], index) => (
                <AppPill key={name} name={name} icon={icon} index={index} />
              ))}
            </div>
          </>
        )}
      </div>
    </section>
  );
}

// ── Два направления ──────────────────────────────────────────

function DirectionCard({
  kicker,
  color,
  title,
  body,
  visual,
  figmaId,
  delay,
}: {
  kicker: string;
  color: string;
  title: string;
  body: string;
  visual: ReactNode;
  figmaId: string;
  delay: number;
}) {
  return (
    <Reveal
      delay={delay}
      figmaId={figmaId}
      className="flex flex-1 flex-col gap-[18px] rounded-[28px] border border-border bg-card p-6 shadow-[0_12px_32px_#8A5A1C14] transition-shadow hover:shadow-[0_18px_44px_#8A5A1C26] md:p-10"
    >
      <span
        className="self-start rounded-full px-3 py-[6px] text-[13px] font-bold leading-[1.21] tracking-[1px]"
        style={{ color, background: `${color}1F` }}
      >
        {kicker}
      </span>
      <h3 className="m-0 text-[28px] font-extrabold leading-9 tracking-[-0.6px] text-ink md:text-[32px] md:leading-10">{title}</h3>
      <p className="m-0 text-[17px] leading-[27px] text-muted">{body}</p>
      {visual}
    </Reveal>
  );
}

function DrawVisual() {
  const lines: [string, string][] = [
    ["figma_build({", "text-code-tag"],
    ['  gap: "Space::l",', "text-light"],
    [text.drawCode[0], "text-light"],
    ["  variant: {", "text-light"],
    [text.drawCode[1], "text-light"],
    ["})", "text-code-tag"],
  ];
  return (
    <div className="flex flex-col gap-4 sm:flex-row sm:items-center">
      <div className="flex flex-1 flex-col gap-[2px] overflow-hidden rounded-[14px] bg-panel px-5 py-[18px]">
        {lines.map(([line, color]) => (
          <span key={line} className={`whitespace-pre font-mono text-[13px] leading-[22px] ${color}`}>
            {line}
          </span>
        ))}
      </div>
      <div className="flex w-full flex-col gap-3 rounded-[14px] border border-border bg-soft p-5 sm:w-[250px]">
        <span className="h-3 w-[150px] rounded-md bg-ink" />
        <span className="h-2 w-[210px] max-w-full rounded bg-soft-line" />
        <span className="h-2 w-[180px] rounded bg-soft-line" />
        <motion.span
          className="self-start rounded-[9px] bg-accent px-[18px] py-[9px] text-[13px] font-bold leading-[1.21] text-white"
          animate={isStatic ? undefined : { scale: [1, 1.06, 1] }}
          transition={{ duration: 2.4, repeat: Infinity, repeatDelay: 1 }}
        >
          {text.drawButton}
        </motion.span>
      </div>
    </div>
  );
}

function StackVisual() {
  const stacks: [string, string][] = [
    ["React", "#2D8BB8"],
    ["Vue", "#2F9D6E"],
    ["Svelte", "#E0582E"],
    ["HTML + CSS", "#8A5A1C"],
  ];
  const [active, setActive] = useState(0);
  useEffect(() => {
    if (isStatic) return;
    const timer = window.setInterval(() => setActive((index) => (index + 1) % stacks.length), 1600);
    return () => window.clearInterval(timer);
  }, [stacks.length]);
  return (
    <div className="flex flex-col gap-4 sm:flex-row sm:items-center">
      <div className="flex w-full flex-col gap-3 rounded-[14px] border border-border bg-soft p-5 sm:w-[220px]">
        <span className="text-[12px] font-bold leading-[1.21] tracking-[1px] text-muted">{text.design}</span>
        <span className="h-[10px] w-[120px] rounded-[5px] bg-ink" />
        <span className="h-[7px] w-[160px] rounded bg-soft-line" />
        <span className="h-[22px] w-[70px] rounded-[7px] bg-accent" />
      </div>
      <span className="self-center rotate-90 sm:rotate-0">
        <Icon name="arrow" color="#7D6A55" size={26} />
      </span>
      <div className="flex flex-1 flex-col gap-2">
        {stacks.map(([name, color], index) => (
          <span
            key={name}
            className="rounded-[10px] px-4 py-[11px] text-[15px] font-bold leading-[1.21] transition-all duration-300"
            style={{
              color,
              background: `${color}17`,
              boxShadow: !isStatic && index === active ? `inset 0 0 0 2px ${color}` : "none",
            }}
          >
            {name}
          </span>
        ))}
      </div>
    </div>
  );
}

export function Directions() {
  return (
    <section className="bg-page" data-figma-id="1:1882">
      <div className={`relative mx-auto flex max-w-[1440px] flex-col items-center gap-12 ${sectionPadding}`}>
        <Reveal className="flex flex-col items-center gap-[14px] text-center" figmaId="1:1883">
          <Kicker color="#E8804A">{text.directionsKicker}</Kicker>
          <h2 className="m-0 text-[32px] font-extrabold leading-10 tracking-[-1.2px] text-ink md:text-[48px] md:leading-[56px]">
            {text.directionsTitle}
          </h2>
        </Reveal>
        <div className="flex w-full flex-col gap-6 lg:flex-row" data-figma-id="1:1886">
          <DirectionCard
            figmaId="1:1887"
            delay={0}
            kicker={text.drawKicker}
            color="#E8804A"
            title={text.drawTitle}
            body={text.drawBody}
            visual={<DrawVisual />}
          />
          <DirectionCard
            figmaId="1:1906"
            delay={0.12}
            kicker={text.codeKicker}
            color="#5B9BF0"
            title={text.codeTitle}
            body={text.codeBody}
            visual={<StackVisual />}
          />
        </div>
      </div>
    </section>
  );
}

// ── Сверка ───────────────────────────────────────────────────

/** Цвета макета → переменные темы, чтобы полоски не пропадали в тёмной теме. */
const themeColor: Record<string, string> = {
  "#1E160F": "var(--color-ink)",
  "#D9C9B1": "var(--color-soft-line)",
  "#E9DFD0": "var(--color-border)",
  "#EFE6D8": "var(--color-border)",
};

function ComparePanel({ label, lines, highlight }: { label: string; lines: [number, number, string][]; highlight?: boolean }) {
  return (
    <div className="flex h-[240px] min-w-0 flex-1 flex-col gap-3 overflow-hidden rounded-2xl border border-border bg-card p-[22px]">
      <span className="text-[12px] font-bold leading-[1.21] tracking-[1px] text-muted">{label}</span>
      {lines.map(([width, height, color], index) => {
        const isDifference = highlight && color === "#EF5B4F";
        const style = { width, height, borderRadius: height / 2, background: themeColor[color] ?? color, maxWidth: "100%" };
        return isDifference && !isStatic ? (
          <motion.span
            key={index}
            style={style}
            animate={{ opacity: [1, 0.35, 1] }}
            transition={{ duration: 1.4, repeat: Infinity }}
          />
        ) : (
          <span key={index} style={style} />
        );
      })}
    </div>
  );
}

export function Compare() {
  const bullets = text.compareBullets;
  return (
    <section id="compare" className="bg-page" data-figma-id="1:1929">
      <div className={`relative mx-auto flex max-w-[1440px] flex-col gap-12 lg:flex-row lg:items-center lg:gap-16 ${sectionPadding}`}>
        <Reveal className="flex flex-col gap-5 lg:w-[460px] lg:shrink-0" figmaId="1:1930">
          <Kicker color="#4CC38A">{text.compareKicker}</Kicker>
          <h2 className="m-0 text-[34px] font-extrabold leading-[42px] tracking-[-1px] text-ink md:text-[44px] md:leading-[52px]">
            {text.compareTitle[0]}
            <br />
            {text.compareTitle[1]}
          </h2>
          <p className="m-0 text-[18px] leading-[29px] text-muted">
            {text.compareBody}
          </p>
          <div className="flex flex-col gap-3" data-figma-id="1:1934">
            {bullets.map((bullet) => (
              <div key={bullet} className="flex items-center gap-3">
                <Icon name="check" color="#4CC38A" size={20} />
                <span className="text-[16px] font-medium leading-6 text-ink">{bullet}</span>
              </div>
            ))}
          </div>
        </Reveal>
        <Reveal delay={0.15} className="flex min-w-0 flex-1 flex-col gap-[14px] rounded-3xl bg-soft p-4 md:p-5" figmaId="1:1947">
          <div className="flex flex-col gap-[14px] sm:flex-row" data-figma-id="1:1948">
            <ComparePanel label={text.panels[0]} lines={[[170, 14, "#1E160F"], [130, 14, "#1E160F"], [190, 8, "#D9C9B1"], [90, 26, "#E8804A"]]} />
            <ComparePanel label={text.panels[1]} lines={[[170, 14, "#1E160F"], [130, 14, "#1E160F"], [190, 8, "#D9C9B1"], [96, 26, "#E8804A"]]} />
            <ComparePanel label={text.panels[2]} highlight lines={[[170, 14, "#E9DFD0"], [130, 14, "#E9DFD0"], [190, 8, "#EFE6D8"], [96, 26, "#EF5B4F"]]} />
          </div>
          <div className="flex items-center gap-3 rounded-xl bg-error-soft px-[18px] py-[14px]" data-figma-id="1:1967">
            <span className="size-[10px] shrink-0 rounded-full bg-red" />
            <span className="font-mono text-[13px] leading-5 text-ink">{text.compareRegion}</span>
          </div>
        </Reveal>
        <CapybaraNote text={text.compareNote} className="top-[50px] right-10 xl:right-24" side="right" size={110} tilt={-6} variant="travel" />
      </div>
    </section>
  );
}

// ── Возможности ──────────────────────────────────────────────

const features: { icon: "pen" | "layers" | "code" | "eye" | "palette" | "folder" | "zap" | "shield"; color: string; title: string; body: string; id: string; wide?: string; half?: boolean }[] = [
  { icon: "pen", color: "#E8804A", title: text.features[0][0], body: text.features[0][1], id: "1:1975", wide: "designer" },
  { icon: "layers", color: "#F2B544", title: text.features[1][0], body: text.features[1][1], id: "1:1982" },
  { icon: "code", color: "#5B9BF0", title: text.features[2][0], body: text.features[2][1], id: "1:1990" },
  { icon: "eye", color: "#4CC38A", title: text.features[3][0], body: text.features[3][1], id: "1:1997" },
  { icon: "palette", color: "#B07BE8", title: text.features[4][0], body: text.features[4][1], id: "1:2005" },
  { icon: "zap", color: "#E8804A", title: text.features[6][0], body: text.features[6][1], id: "1:2021", wide: "coffee" },
  { icon: "folder", color: "#D9A35B", title: text.features[5][0], body: text.features[5][1], id: "1:2015", half: true },
  { icon: "shield", color: "#5F9B7E", title: text.features[7][0], body: text.features[7][1], id: "1:2027", half: true },
];

export function Features() {
  return (
    <section id="features" className="bg-page" data-figma-id="1:1970">
      <div className={`relative mx-auto flex max-w-[1440px] flex-col items-center gap-5 ${sectionPadding}`}>
        <Reveal className="flex flex-col items-center gap-[14px] text-center" figmaId="1:1971">
          <Kicker color="#E8804A">{text.featuresKicker}</Kicker>
          <h2 className="m-0 text-[32px] font-extrabold leading-10 tracking-[-1.2px] text-ink md:text-[48px] md:leading-[56px]">
            {text.featuresTitle}
          </h2>
        </Reveal>
        <div className="grid w-full grid-cols-1 gap-5 pt-7 sm:grid-cols-2 lg:grid-cols-4">
          {features.map((feature, index) => (
            <Reveal key={feature.id} delay={(index % 4) * 0.08} figmaId={feature.id} className={`h-full ${feature.wide || feature.half ? "sm:col-span-2" : ""}`}>
              <div className="group flex h-full items-end gap-5 rounded-[22px] border border-border bg-card p-7 shadow-[0_10px_28px_#8A5A1C12] transition-colors hover:border-hover-line">
               <div className="flex flex-1 flex-col gap-[14px]">
                <span
                  className="flex size-[46px] items-center justify-center rounded-xl transition-transform group-hover:-rotate-6 group-hover:scale-110"
                  style={{ background: `${feature.color}1F` }}
                >
                  <Icon name={feature.icon} color={feature.color} />
                </span>
                <h3 className="m-0 text-[18px] font-bold leading-6 text-ink">{feature.title}</h3>
                <p className="m-0 text-[15px] leading-[23px] text-muted">{feature.body}</p>
               </div>
               {feature.wide && <img src={capybaraVariantUrl(feature.wide)} alt="" className="hidden h-[150px] w-auto shrink-0 sm:block" />}
              </div>
            </Reveal>
          ))}
        </div>
        <CapybaraNote text={text.featuresNote} className="top-10 right-10 xl:right-24" side="right" size={110} tilt={8} variant="thinking" />
      </div>
    </section>
  );
}

// ── Установка ────────────────────────────────────────────────

type TerminalLine = { text: string; kind: "comment" | "command" | "ok" | "gap" | "prompt" };
const terminals: Record<string, TerminalLine[]> = {
  [text.agentTab]: [
    { text: text.terminal.tellAgent, kind: "comment" },
    { text: "> " + text.agentPrompt.replace(" https://", "\nhttps://"), kind: "prompt" },
    { text: "", kind: "gap" },
    { text: text.terminal.agentDoes, kind: "comment" },
    { text: text.terminal.agentAsks, kind: "comment" },
    { text: text.terminal.agentCheck, kind: "ok" },
  ],
  "Claude Code": [
    { text: text.terminal.pluginAndBridge, kind: "comment" },
    { text: "/plugin marketplace add timurashurov12/cappy-bridge", kind: "command" },
    { text: "/plugin install cappy-bridge@cappy-bridge", kind: "command" },
    { text: "", kind: "gap" },
    { text: text.terminal.keyToClipboard, kind: "comment" },
    { text: "/cappy-bridge:key", kind: "command" },
    { text: text.terminal.keyCopied, kind: "ok" },
  ],
  Cursor: [
    { text: text.terminal.downloadForCursor, kind: "comment" },
    { text: "curl -fsSL https://raw.githubusercontent.com/timurashurov12/cappy-bridge/main/install.sh | sh -s -- cursor", kind: "command" },
    { text: "", kind: "gap" },
    { text: text.terminal.keyForPlugin, kind: "comment" },
    { text: "~/.cappy-bridge/bin/cappy key --copy", kind: "command" },
    { text: text.terminal.keyCopied, kind: "ok" },
  ],
  [text.otherTab]: [
    { text: "# claude-desktop, windsurf, vscode, gemini, codex", kind: "comment" },
    { text: "cappy install claude-desktop", kind: "command" },
    { text: "", kind: "gap" },
    { text: "# Windows, PowerShell", kind: "comment" },
    { text: "irm …/install.ps1 | iex", kind: "command" },
    { text: text.terminal.restart, kind: "ok" },
  ],
};
const lineColor = { comment: "text-code-comment", command: "text-gold", ok: "text-green", gap: "", prompt: "text-light" };

function Terminal() {
  const [tab, setTab] = useState(text.agentTab);
  const [copied, setCopied] = useState(false);
  const copyPrompt = () => {
    navigator.clipboard.writeText(text.agentPrompt).then(() => {
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1600);
    });
  };
  return (
    <div
      className="flex w-full min-w-0 flex-1 flex-col overflow-hidden rounded-[18px] bg-panel shadow-[0_24px_56px_#2B1D1040]"
      data-figma-id="1:2038"
    >
      <div className="flex flex-wrap items-center gap-x-[18px] gap-y-2 bg-panel-2 px-4 py-3">
        <div className="hidden gap-[7px] sm:flex">
          {["#FF5F57", "#FEBC2E", "#28C840"].map((color) => (
            <span key={color} className="size-[10px] rounded-full" style={{ background: color }} />
          ))}
        </div>
        <div className="flex flex-wrap gap-[6px]">
          {Object.keys(terminals).map((name) => (
            <button
              key={name}
              type="button"
              onClick={() => setTab(name)}
              className={`cursor-pointer whitespace-nowrap rounded-lg border-0 px-[12px] py-[7px] font-sans sm:px-[14px] text-[13px] font-semibold leading-[1.21] transition-colors ${
                tab === name ? "bg-[#3A2D20] text-light" : "bg-transparent text-muted-light hover:text-light"
              }`}
            >
              {name}
            </button>
          ))}
        </div>
        {tab === text.agentTab && (
          <button
            type="button"
            onClick={copyPrompt}
            className="ml-auto cursor-pointer rounded-lg border border-line bg-transparent px-3 py-[6px] font-sans text-[13px] font-semibold leading-[1.21] text-light transition-colors hover:border-muted"
          >
            {copied ? "✓ " + text.copied : text.copy}
          </button>
        )}
      </div>
      <div className="min-h-[220px] overflow-x-auto px-5 pb-7 pt-[22px] sm:px-[26px]">
        <AnimatePresence mode="wait">
          <motion.div
            key={tab}
            className="flex flex-col"
            initial={isStatic ? false : { opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.15 }}
          >
            {terminals[tab].map((line, index) =>
              line.kind === "gap" ? (
                <span key={index} className="h-[14px]" />
              ) : (
                <motion.span
                  key={index}
                  className={`${line.kind === "prompt" ? "whitespace-pre-wrap [overflow-wrap:anywhere]" : "whitespace-pre-wrap sm:whitespace-pre"} font-mono text-[13px] sm:text-[15px] leading-[26px] ${lineColor[line.kind]}`}
                  initial={isStatic ? false : { opacity: 0, x: -6 }}
                  whileInView={{ opacity: 1, x: 0 }}
                  viewport={{ once: true }}
                  transition={{ delay: index * 0.22, duration: 0.25 }}
                >
                  {line.text}
                </motion.span>
              ),
            )}
          </motion.div>
        </AnimatePresence>
      </div>
    </div>
  );
}

export function Install() {
  return (
    <section id="install" className="bg-page" data-figma-id="1:2033">
      <div className={`relative mx-auto flex max-w-[1440px] flex-col gap-12 lg:flex-row lg:items-center lg:gap-16 ${sectionPadding}`}>
        <Reveal className="flex flex-col gap-5 lg:w-[480px] lg:shrink-0" figmaId="1:2034">
          <Kicker color="#E8804A">{text.installKicker}</Kicker>
          <h2 className="m-0 text-[34px] font-extrabold leading-[42px] tracking-[-1.2px] text-ink md:text-[48px] md:leading-[56px]">
            {text.installTitle[0]}
            <br />
            {text.installTitle[1]}
          </h2>
          <p className="m-0 text-[18px] leading-[29px] text-muted">
            {text.installBody}
          </p>
        </Reveal>
        <Reveal delay={0.15} className="flex min-w-0 flex-1">
          <Terminal />
        </Reveal>
        <CapybaraNote text={text.installNote} className="bottom-0 right-10 xl:right-24" side="right" size={120} tilt={-8} variant="laptop" />
      </div>
    </section>
  );
}

// ── Финал и подвал ───────────────────────────────────────────

export function Final() {
  return (
    <section className="relative bg-page" data-figma-id="1:2059">
      <div className="mx-auto max-w-[1440px] px-5 pb-16 pt-10 md:px-10 xl:px-24 xl:pb-[104px]">
        <Reveal className="flex flex-col items-center gap-8 rounded-[32px] border border-banner-line bg-banner px-8 py-8 text-center md:flex-row md:px-12 md:text-left">
          <motion.img
            src={capybaraVariantUrl("relax")}
            alt={text.mascot}
            className="h-[180px] w-auto shrink-0 md:h-[200px]"
            whileHover={isStatic ? undefined : { rotate: [0, -6, 6, -3, 0], transition: { duration: 0.6 } }}
          />
          <div className="flex flex-1 flex-col gap-3">
            <h2 className="m-0 text-[28px] font-extrabold leading-9 tracking-[-0.8px] text-ink md:text-[36px] md:leading-[44px]">{text.finalTitle}</h2>
            <p className="m-0 text-[18px] leading-7 text-muted">{text.finalBody}</p>
          </div>
          <div className="flex shrink-0 flex-col gap-3">
            <a
              href="#install"
              data-figma-id="1:2064"
              className="group flex items-center justify-center gap-[10px] rounded-full bg-cta px-[30px] py-[17px] transition-transform hover:-translate-y-0.5"
            >
              <span className="text-[17px] font-bold leading-[1.21] text-white">{text.install}</span>
              <span className="transition-transform group-hover:translate-x-1">
                <Icon name="arrow" color="#FFFFFF" size={18} />
              </span>
            </a>
            <a
              href={`${repository}#readme`}
              data-figma-id="1:2069"
              className="rounded-full border border-border bg-card px-[30px] py-[17px] text-center text-[17px] font-semibold leading-[1.21] text-ink transition-colors hover:border-muted"
            >
              {text.documentation}
            </a>
          </div>
        </Reveal>
      </div>
    </section>
  );
}

function FooterColumn({ title, links }: { title: string; links: [string, string][] }) {
  return (
    <div className="flex w-[200px] flex-col gap-[14px]">
      <span className="text-[14px] font-bold leading-[1.21] text-ink">{title}</span>
      {links.map(([label, href]) => (
        <a key={label} href={href} className="text-[15px] leading-[1.21] text-muted transition-colors hover:text-ink">
          {label}
        </a>
      ))}
    </div>
  );
}

export function Footer() {
  const links = text.footerLinks;
  return (
    <footer className="border-t border-border bg-page">
      <div className="mx-auto flex max-w-[1440px] flex-col gap-10 px-5 pb-10 pt-16 md:px-10 xl:px-24">
        <div className="flex flex-col gap-10 md:flex-row">
          <div className="flex flex-1 flex-col items-start gap-[18px]">
            <a href="#" className="flex items-center gap-3">
              <img src={capybaraUrl} alt="" className="size-10" />
              <span className="text-[19px] font-bold leading-[1.21] text-ink">Cappy Bridge</span>
            </a>
            <p className="m-0 text-[15px] leading-6 text-muted">
              {text.footerTagline[0]}
              <br />
              {text.footerTagline[1]}
            </p>
            <a
              href={repository}
              className="flex items-center gap-[10px] rounded-full border border-border bg-card px-[18px] py-[10px] text-[15px] font-semibold leading-[1.21] text-ink transition-colors hover:border-muted"
            >
              <svg viewBox="0 0 24 24" className="size-[18px]" fill="currentColor" aria-hidden="true">
                <path d={siGithub.path} />
              </svg>
              {text.github}
            </a>
          </div>
          <div className="flex gap-10">
            <FooterColumn title={text.footerProduct} links={[[links.features, "#features"], [links.compare, "#compare"], [links.install, "#install"], [links.releases, `${repository}/releases`]]} />
            <FooterColumn title={text.footerResources} links={[[links.documentation, `${repository}#readme`], [links.releasesRaw, `${repository}/releases`], [links.issues, `${repository}/issues`], [links.license, `${repository}/blob/main/LICENSE`]]} />
          </div>
        </div>
        <div className="h-px w-full bg-border" />
        <div className="flex flex-col items-start gap-4 text-[14px] leading-[1.21] text-muted md:flex-row md:items-center md:gap-6">
          <span>© 2026 Cappy Bridge</span>
          <span className="flex-1 md:text-center">{text.disclaimer}</span>
          <LanguageSwitch upward />
        </div>
      </div>
    </footer>
  );
}
