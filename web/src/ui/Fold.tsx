import { useState } from "react";
import { Icon } from "./Icon.tsx";

/** Whether a part of the screen is hidden. This browser remembers it. */
export function useFold(key: string) {
  const [folded, setFolded] = useState(() => localStorage.getItem(key) === "folded");
  const toggle = () => {
    if (folded) localStorage.removeItem(key);
    else localStorage.setItem(key, "folded");
    setFolded(!folded);
  };
  return { folded, toggle };
}

interface Props extends ReturnType<typeof useFold> {
  /** Id of what it hides. */
  controls: string;
  hide: string;
  show: string;
}

/** The chevron on the right edge of a column, that hides it and shows it again. */
export function FoldButton({ folded, toggle, controls, hide, show }: Props) {
  const label = folded ? show : hide;
  return (
    <button
      type="button"
      className="fold"
      aria-expanded={!folded}
      aria-controls={controls}
      aria-label={label}
      title={label}
      onClick={toggle}
    >
      <Icon name={folded ? "right" : "left"} size={16} />
    </button>
  );
}
