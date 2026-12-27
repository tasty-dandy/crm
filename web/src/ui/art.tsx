/** The small town of the sign-in pages and of the empty list. */
export function Skyline({ onBlue }: { onBlue?: boolean }) {
  const windows = (points: [number, number][], width: number, height: number) =>
    points.map(([x, y]) => (
      <rect key={`${x}-${y}`} x={x} y={y} width={width} height={height} rx="3" />
    ));
  return (
    <svg aria-hidden="true" className="skyline" width="300" height="180" viewBox="0 0 300 180">
      <rect y="150" width="300" height="8" rx="4" fill={onBlue ? "#16358A" : "#C9D6F5"} />
      <circle cx="246" cy="38" r="20" fill="#F5A524" />
      <rect x="40" y="70" width="62" height="80" rx="8" fill={onBlue ? "#A97BE6" : "#7A3FC4"} />
      <rect x="112" y="34" width="76" height="116" rx="8" fill={onBlue ? "#6E97F5" : "#2350C9"} />
      <rect x="198" y="90" width="66" height="60" rx="8" fill="#E0559A" />
      <g fill="#FFFFFF">
        {windows([[54, 86], [76, 86], [54, 110], [76, 110]], 12, 14)}
        {windows([[128, 52], [158, 52], [128, 80], [158, 80]], 14, 16)}
        <rect x="141" y="118" width="18" height="32" rx="4" />
        <rect x="212" y="106" width="38" height="14" rx="3" />
        <rect x="223" y="128" width="16" height="22" rx="3" />
      </g>
    </svg>
  );
}

const PAPERS = ["#2350C9", "#F5A524", "#2FAE66", "#E0559A", "#8C55DB"];

// Spread by multiples of a fixed step: looks random, always the same.
const PIECES = Array.from({ length: 46 }, (_, i) => {
  const at = (step: number) => ((i * step) % 97) / 97;
  return {
    left: `${1 + at(61) * 97}%`,
    width: 8 + (i % 3) * 2,
    height: 6 + (i % 4) * 4,
    borderRadius: [0, 2, 12][i % 3],
    background: PAPERS[i % PAPERS.length],
    animationDuration: `${1.6 + at(37) * 1.4}s`,
    animationDelay: `${at(23) * 0.7}s`,
  };
});

/** Hidden for people who asked their system for less motion. */
export function Confetti() {
  return (
    <div className="confetti" aria-hidden="true">
      {PIECES.map((style) => (
        <i key={style.left + style.animationDelay} style={style} />
      ))}
    </div>
  );
}
