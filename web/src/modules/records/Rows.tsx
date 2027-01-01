/** The rows of a table linked to a record, in a section of its page: addresses, lines… */
import { type ReactNode, useState } from "react";
import { useBlockTitle } from "../../core/block.ts";
import { t } from "../../i18n/index.ts";
import { Button, Dialog, ErrorNote, Opener } from "../../ui/controls.tsx";
import { Icon, type IconName } from "../../ui/Icon.tsx";
import { type Color, IconTile } from "../../ui/tiles.tsx";

/** What is shown of a row. `name` opens it. */
export interface RowLook {
  above?: ReactNode;
  name: string;
  below?: ReactNode;
  /** One of its values was withdrawn from its list since. */
  toChange?: boolean;
}

interface Opened<Row> {
  row?: Row;
  removing?: boolean;
}

export function RowsCard<Row extends { id: string }>({
  title,
  rows,
  icon,
  color,
  texts,
  frozen,
  locked,
  look,
  form,
  removal,
}: {
  title: string;
  rows: Row[];
  icon: IconName;
  color: Color;
  texts: {
    /** Nothing can be added without it. */
    add?: string;
    empty: ReactNode;
    /** For those who do not see which row it is about. */
    removeThis: (name: string) => string;
    /** The same, when several sections have the same button. */
    addThere?: string;
  };
  /** Past or archived: nothing can be done. */
  frozen: boolean;
  locked: boolean;
  look: (row: Row) => RowLook;
  /** In a dialog. `row`: none for a new one. */
  form: (row: Row | undefined, close: () => void) => ReactNode;
  removal: (row: Row, close: () => void) => ReactNode;
}) {
  const [open, setOpen] = useState<Opened<Row> | null>(null);
  const close = () => setOpen(null);
  const shown = useBlockTitle(title);
  return (
    <section className="card stack">
      <div className="row apart">
        <h2>{shown}</h2>
        {!frozen && texts.add && (
          <Button writes locked={locked} aria-label={texts.addThere} onClick={() => setOpen({})}>
            {texts.add}
          </Button>
        )}
      </div>
      {rows.length === 0 ? (
        <p className="muted">{texts.empty}</p>
      ) : (
        <ul className="stack tight">
          {rows.map((row) => {
            const { above, name, below, toChange } = look(row);
            return (
              <li key={row.id} className="row apart opens">
                <span className="identity">
                  <IconTile icon={icon} color={color} />
                  <span className="lines">
                    {above && <span className="muted">{above}</span>}
                    <strong>
                      {frozen ? (
                        name
                      ) : (
                        <Opener writes locked={locked} onOpen={() => setOpen({ row })}>
                          {name}
                        </Opener>
                      )}
                    </strong>
                    {below}
                  </span>
                </span>
                {!frozen && (
                  <span className="actions">
                    {toChange && !locked && (
                      <Button
                        writes
                        aria-label={t.records.chooseAnotherFor(name)}
                        onClick={() => setOpen({ row })}
                      >
                        {t.records.chooseAnother}
                      </Button>
                    )}
                    <Button
                      aria-label={texts.removeThis(name)}
                      locked={locked}
                      onClick={() => setOpen({ row, removing: true })}
                    >
                      {t.common.remove}
                    </Button>
                    <Icon name="right" />
                  </span>
                )}
              </li>
            );
          })}
        </ul>
      )}
      {open?.row && open.removing ? removal(open.row, close) : open && form(open.row, close)}
    </section>
  );
}

/** Asks before a row is removed. `children`: which one. */
export function RemoveRow({
  title,
  confirm,
  remove,
  onClose,
  children,
}: {
  title: string;
  confirm: string;
  remove: { mutate: () => void; isPending: boolean; error: unknown };
  onClose: () => void;
  children: ReactNode;
}) {
  return (
    <Dialog title={title} onClose={onClose}>
      <p>
        {children}. {t.records.staysInHistory}
      </p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button primary busy={remove.isPending} onClick={() => remove.mutate()}>
          {confirm}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}
