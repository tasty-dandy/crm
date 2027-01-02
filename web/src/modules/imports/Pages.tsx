import { useEffect } from "react";
import { t } from "../../i18n/index.ts";
import { Button } from "../../ui/controls.tsx";
import { PAGE } from "./queries.ts";

/** From one page of the rows of a file to another. */
export function Pages({
  page,
  total,
  onChange,
}: {
  page: number;
  total: number;
  onChange: (page: number) => void;
}) {
  const texts = t.imports;
  const first = page * PAGE;
  // After some were settled, the last page can be empty.
  const beyond = total > 0 && first >= total;
  useEffect(() => {
    if (beyond) onChange(Math.ceil(total / PAGE) - 1);
  });
  if (total <= PAGE) return null;
  return (
    <div className="row">
      <Button idle={page === 0} onClick={() => onChange(page - 1)}>
        {texts.before}
      </Button>
      <span>{texts.shown(first + 1, Math.min(first + PAGE, total), total)}</span>
      <Button idle={first + PAGE >= total} onClick={() => onChange(page + 1)}>
        {texts.after}
      </Button>
    </div>
  );
}
