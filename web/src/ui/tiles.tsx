import { Icon, type IconName } from "./Icon.tsx";

const COLORS = ["blue", "purple", "green", "orange", "pink", "teal"] as const;
export type Color = (typeof COLORS)[number] | "ink";

/** Always the same colour for the same sector, person or company. */
export function colorOf(text: string): Color {
  let hash = 0;
  for (const char of text.toLowerCase()) hash = (hash * 31 + char.codePointAt(0)!) >>> 0;
  return COLORS[hash % COLORS.length]!;
}

export function initials(name: string): string {
  const words = name.trim().split(/\s+/);
  const letters = words.length > 1 ? [words[0]!, words.at(-1)!] : [words[0]!];
  return letters.map((word) => [...word][0] ?? "").join("").toUpperCase();
}

type Size = "small" | "medium" | "large";

export function IconTile({ icon, color, size = "small" }: { icon: IconName; color: Color; size?: Size }) {
  return (
    <span className={`tile ${color} ${size}`}>
      <Icon name={icon} size={{ small: 19, medium: 22, large: 30 }[size]} />
    </span>
  );
}

export function LetterTile({ name, color, size = "medium" }: { name: string; color: Color; size?: Size }) {
  return (
    <span aria-hidden="true" className={`tile letter ${color} ${size}`}>
      {([...name.trim()][0] ?? "?").toUpperCase()}
    </span>
  );
}

export function Avatar({ name, size = "small" }: { name: string; size?: Size }) {
  return (
    <span aria-hidden="true" className={`tile round ${colorOf(name)} ${size}`}>
      {initials(name)}
    </span>
  );
}
