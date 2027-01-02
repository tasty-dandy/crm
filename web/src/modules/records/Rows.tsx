/** The rows of a table linked to a record, in a section of its page: addresses, lines… */
import { type ReactNode, useState } from "react";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import { useBlockTitle } from "../../core/block.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Button, Dialog, ErrorNote, Opener } from "../../ui/controls.tsx";
import { Icon, type IconName } from "../../ui/Icon.tsx";
import { type Color, IconTile } from "../../ui/tiles.tsx";
import type { RowActions } from "./actions.tsx";
import type { useReplacements } from "./OnlyOne.tsx";

/** What is shown of a row. `name` opens it. */
export interface RowLook {
  above?: ReactNode;
  name: string;
  below?: ReactNode;
  /** Before the others, what can be done with it at once. */
  actions?: ReactNode;
  /** One of its values was withdrawn from its list since. */
  toChange?: boolean;
  /** Something of it is to check: the button that opens it for that. `name` says which row. */
  toCheck?: { label: string; name: string } | undefined;
}

interface Opened<Row> {
  row?: Row;
  removing?: boolean;
  checking?: boolean;
}

export function RowsCard<Row extends { id: string }>({
  title,
  rows,
  icon,
  color,
  texts,
  actions: { add, edit, remove },
  frozen,
  look,
  form,
  removal,
}: {
  title: string;
  rows: Row[];
  icon: IconName;
  color: Color;
  texts: {
    /** On the button, when what the action says is too long for it. */
    add?: string;
    empty: ReactNode;
    /** For those who do not see which row it is about. */
    removeThis: (name: string) => string;
  };
  actions: RowActions;
  /** Past or archived: nothing can be done. */
  frozen: boolean;
  look: (row: Row) => RowLook;
  /** In a dialog. `row`: none for a new one. `checking`: see `toCheck`. */
  form: (action: ScreenAction, row: Row | undefined, close: () => void, checking: boolean) => ReactNode;
  removal: (action: ScreenAction, row: Row, close: () => void) => ReactNode;
}) {
  const [open, setOpen] = useState<Opened<Row> | null>(null);
  const close = () => setOpen(null);
  const shown = useBlockTitle(title);
  const saving = open?.row ? edit : add;
  return (
    <section className="card stack">
      <div className="row apart">
        <h2>{shown}</h2>
        {!frozen && add && (
          <Button
            writes
            locked={add.off !== null}
            aria-label={texts.add && named(add.names)}
            onClick={() => setOpen({})}
          >
            {texts.add ?? named(add.names)}
          </Button>
        )}
      </div>
      {rows.length === 0 ? (
        <p className="muted">{texts.empty}</p>
      ) : (
        <ul className="stack tight">
          {rows.map((row) => {
            const { above, name, below, actions, toChange, toCheck } = look(row);
            return (
              <li key={row.id} className="row apart opens">
                <span className="identity">
                  <IconTile icon={icon} color={color} />
                  <span className="lines">
                    {above && <span className="muted">{above}</span>}
                    <strong>
                      {frozen || !edit ? (
                        name
                      ) : (
                        <Opener
                          writes
                          locked={edit.off !== null}
                          onOpen={() => setOpen({ row })}
                        >
                          {name}
                        </Opener>
                      )}
                    </strong>
                    {below}
                  </span>
                </span>
                {!frozen && (
                  <span className="actions">
                    {actions}
                    {toCheck && edit && !edit.off && (
                      <Button
                        writes
                        aria-label={toCheck.name}
                        onClick={() => setOpen({ row, checking: true })}
                      >
                        {toCheck.label}
                      </Button>
                    )}
                    {toChange && edit && !edit.off && (
                      <Button
                        writes
                        aria-label={t.records.chooseAnotherFor(name)}
                        onClick={() => setOpen({ row })}
                      >
                        {t.records.chooseAnother}
                      </Button>
                    )}
                    {remove && (
                      <Button
                        aria-label={texts.removeThis(name)}
                        locked={remove.off !== null}
                        onClick={() => setOpen({ row, removing: true })}
                      >
                        {t.common.remove}
                      </Button>
                    )}
                    <Icon name="right" />
                  </span>
                )}
              </li>
            );
          })}
        </ul>
      )}
      {open?.row && open.removing
        ? remove && removal(remove, open.row, close)
        : open && saving && form(saving, open.row, close, open.checking ?? false)}
    </section>
  );
}

/** Asks before a row is removed. `children`: which one. */
export function RemoveRow({
  title,
  confirm,
  remove,
  warning,
  replacements,
  onClose,
  children,
}: {
  title: string;
  confirm: string;
  remove: { mutate: () => void; isPending: boolean; error: unknown };
  /** What else goes with it. */
  warning?: string;
  /** What takes over what it has. */
  replacements?: ReturnType<typeof useReplacements>;
  onClose: () => void;
  children: ReactNode;
}) {
  return (
    <Dialog title={title} onClose={onClose}>
      <p>
        {children}. {t.records.staysInHistory}
      </p>
      {warning && <p className="banner warm">{warning}</p>}
      {replacements?.inputs(remove.error)}
      {!replacements?.tells(remove.error) && <ErrorNote error={remove.error} />}
      <div className="row">
        <Button primary busy={remove.isPending} onClick={() => remove.mutate()}>
          {confirm}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}
