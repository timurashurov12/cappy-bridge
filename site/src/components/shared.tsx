import { motion } from "motion/react";
import type { ReactNode } from "react";

/**
 * Статичный режим: ?static в адресе или «уменьшить движение» в системе.
 * Анимации выключены, страница сразу в итоговом виде, без украшений, которых нет в макете, —
 * так её снимает figma_compare для сверки с макетом.
 */
const parameters = new URLSearchParams(window.location.search);
export const isStatic =
  parameters.has("static") || window.matchMedia("(prefers-reduced-motion: reduce)").matches;
/** Капибары и второй ряд приложений теперь есть в макете — показываем всегда. */
export const showExtras = true;

export const capybaraVariantUrl = (variant: string) => `${import.meta.env.BASE_URL}stickers/capybara-${variant}.webp`;
export const capybaraUrl = `${import.meta.env.BASE_URL}logo.png`;
/** Капибара без моста и фона — для украшений по блокам. */
export const capybaraCutUrl = `${import.meta.env.BASE_URL}capybara-cut.svg`;

/** Появление при прокрутке. */
export function Reveal({
  children,
  className,
  delay = 0,
  from = 24,
  figmaId,
}: {
  children: ReactNode;
  className?: string;
  delay?: number;
  from?: number;
  figmaId?: string;
}) {
  if (isStatic) {
    return (
      <div className={className} data-figma-id={figmaId}>
        {children}
      </div>
    );
  }
  return (
    <motion.div
      className={className}
      data-figma-id={figmaId}
      initial={{ opacity: 0, y: from }}
      whileInView={{ opacity: 1, y: 0 }}
      viewport={{ once: true, margin: "-80px" }}
      transition={{ duration: 0.6, delay, ease: [0.2, 0.7, 0.2, 1] }}
    >
      {children}
    </motion.div>
  );
}

const iconPaths: Record<string, ReactNode> = {
  pen: (
    <>
      <path d="M12 20h9" />
      <path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z" />
    </>
  ),
  layers: (
    <>
      <path d="m12 2 10 5-10 5L2 7Z" />
      <path d="m2 17 10 5 10-5" />
      <path d="m2 12 10 5 10-5" />
    </>
  ),
  code: (
    <>
      <path d="m16 18 6-6-6-6" />
      <path d="m8 6-6 6 6 6" />
    </>
  ),
  eye: (
    <>
      <path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12Z" />
      <circle cx="12" cy="12" r="3" />
    </>
  ),
  palette: (
    <>
      <circle cx="13.5" cy="6.5" r="1.5" />
      <circle cx="17.5" cy="10.5" r="1.5" />
      <circle cx="8.5" cy="7.5" r="1.5" />
      <circle cx="6.5" cy="12.5" r="1.5" />
      <path d="M12 2a10 10 0 0 0 0 20c1.1 0 2-.9 2-2 0-.5-.2-1-.5-1.3-.3-.4-.5-.8-.5-1.3 0-1.1.9-2 2-2h2.4A5.6 5.6 0 0 0 22 9.8C22 5.5 17.5 2 12 2Z" />
    </>
  ),
  folder: (
    <path d="M4 20h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.7-.9l-.8-1.2A2 2 0 0 0 7.9 3H4a2 2 0 0 0-2 2v13c0 1.1.9 2 2 2Z" />
  ),
  zap: <path d="M13 2 3 14h9l-1 8 10-12h-9Z" />,
  shield: <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10Z" />,
  arrow: (
    <>
      <path d="M5 12h14" />
      <path d="m13 6 6 6-6 6" />
    </>
  ),
  check: <path d="M20 6 9 17l-5-5" />,
  plug: (
    <>
      <path d="M12 22v-5" />
      <path d="M9 8V2" />
      <path d="M15 8V2" />
      <path d="M18 8v5a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V8Z" />
    </>
  ),
  terminal: (
    <>
      <path d="m4 17 6-6-6-6" />
      <path d="M12 19h8" />
    </>
  ),
};

export function Icon({ name, color, size = 22 }: { name: keyof typeof iconPaths; color: string; size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke={color}
      strokeWidth={2}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      className="shrink-0"
    >
      {iconPaths[name]}
    </svg>
  );
}

/** Капибара в плашке со скруглением, как логотип в макете. */
export function Capybara({ size, radius, className = "" }: { size: number; radius: number; className?: string }) {
  return (
    <img
      src={capybaraUrl}
      alt=""
      width={size}
      height={size}
      className={`shrink-0 ${className}`}
      style={{ width: size, height: size, borderRadius: radius }}
    />
  );
}

/**
 * Капибара-помощник: выглядывает из угла блока и что-то говорит.
 * Украшение сверх макета — в ?static не показывается.
 */
export function CapybaraNote({
  text,
  className = "",
  side = "left",
  size = 72,
  tilt = -8,
  mirror = false,
  variant,
}: {
  variant?: string;
  text: string;
  className?: string;
  side?: "left" | "right";
  size?: number;
  tilt?: number;
  mirror?: boolean;
}) {
  if (!showExtras) return null;
  const bubble = (
    <span className="rounded-2xl rounded-bl-sm border border-border bg-white px-3 py-2 text-[13px] font-semibold leading-tight text-ink shadow-[0_8px_24px_rgba(138,90,28,0.16)]">
      {text}
    </span>
  );
  return (
    <motion.div
      aria-hidden="true"
      className={`pointer-events-none absolute z-10 hidden items-end gap-2 md:flex ${className}`}
      initial={isStatic ? false : { opacity: 0, scale: 0.6, rotate: tilt * 2 }}
      whileInView={{ opacity: 1, scale: 1, rotate: isStatic ? 0 : tilt }}
      viewport={{ once: true, margin: "-60px" }}
      transition={{ type: "spring", stiffness: 220, damping: 14, delay: 0.3 }}
    >
      {side === "right" && bubble}
      <motion.img
        src={variant ? capybaraVariantUrl(variant) : capybaraCutUrl}
        alt=""
        style={{ width: variant ? "auto" : size * 0.72, height: size, transform: mirror ? "scaleX(-1)" : undefined }}
        className="drop-shadow-[0_10px_14px_rgba(0,0,0,0.22)]"
        animate={isStatic ? undefined : { y: [0, -6, 0] }}
        transition={{ duration: 3.2, repeat: Infinity, ease: "easeInOut" }}
      />
      {side === "left" && bubble}
    </motion.div>
  );
}

/** Капибара выглядывает из-за края блока: снизу вверх при прокрутке. */
export function PeekingCapybara({ className = "", size = 180, mirror = false, variant, reveal = 0.62 }: { className?: string; size?: number; mirror?: boolean; variant?: string; reveal?: number }) {
  if (!showExtras) return null;
  return (
    <motion.div
      aria-hidden="true"
      className={`pointer-events-none absolute hidden overflow-hidden lg:block ${className}`}
      style={{ width: size * (variant ? 0.95 : 0.72), height: size * reveal }}
      initial={isStatic ? false : "hidden"}
      whileInView="shown"
      viewport={{ once: true }}
    >
      <motion.img
        src={variant ? capybaraVariantUrl(variant) : capybaraCutUrl}
        alt=""
        style={{ width: variant ? "auto" : size * 0.72, height: size, scaleX: mirror ? -1 : 1 }}
        variants={{ hidden: { y: size * reveal }, shown: { y: 0 } }}
        transition={{ type: "spring", stiffness: 120, damping: 14, delay: 0.6 }}
      />
    </motion.div>
  );
}
