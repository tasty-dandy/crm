import { useEffect } from "react";
import { t } from "../i18n/index.ts";
import { Button } from "./controls.tsx";

/** From one page of a long table to another. */
export function Pages({
  page,
  size,
  total,
  onChange,
}: {
  page: number;
  /** Lines of each page. */
  size: number;
  total: number;
  onChange: (page: number) => void;
}) {
  const texts = t.imports;
  const first = page * size;
  // After some were settled, the last page can be empty.
  const beyond = total > 0 && first >= total;
  useEffect(() => {
    if (beyond) onChange(Math.ceil(total / size) - 1);
  });
  if (total <= size) return null;
  return (
    <div className="row">
      <Button idle={page === 0} onClick={() => onChange(page - 1)}>
        {texts.before}
      </Button>
      <span>{texts.shown(first + 1, Math.min(first + size, total), total)}</span>
      <Button idle={first + size >= total} onClick={() => onChange(page + 1)}>
        {texts.after}
      </Button>
    </div>
  );
}
