import { t } from "../../i18n/index.ts";
import { Button } from "../../ui/controls.tsx";

/** Of records shown at once, where they are few. */
export const PAGE = 50;

export function Pages({
  total,
  page,
  onPage,
}: {
  total: number;
  page: number;
  onPage: (page: number) => void;
}) {
  const pages = Math.ceil(total / PAGE);
  if (pages <= 1) return null;
  return (
    <div className="row">
      <Button idle={page === 0} onClick={() => onPage(page - 1)}>
        {t.records.previous}
      </Button>
      <span className="muted">{t.records.page(page + 1, pages)}</span>
      <Button idle={page + 1 >= pages} onClick={() => onPage(page + 1)}>
        {t.records.next}
      </Button>
    </div>
  );
}
