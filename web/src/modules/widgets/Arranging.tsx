/** What is done with a widget right where it is seen, on the page of its settings. */
import { createContext, type ReactNode, useContext, useEffect, useRef, useState } from "react";
import { t } from "../../i18n/index.ts";
import { Icon } from "../../ui/Icon.tsx";
import { Menu, type MenuItem } from "../../ui/Menu.tsx";
import { useSorting } from "../../ui/sorting.ts";

/** A place that holds several things, such as the columns of a table. */
export interface Columns {
  /** « Colonnes ». */
  name: string;
  /** Those that are shown, in order. */
  list: { code: string; name: string }[];
  /** All that can be there, shown or not. */
  offered: { code: string; name: string }[];
  most: number;
  onChange: (codes: string[]) => void;
}

export interface Arranging {
  /** As it is typed: in the language that is shown. */
  title: string;
  onRename: (title: string) => void;
  naming: boolean;
  setNaming: (naming: boolean) => void;
  columns: Columns | null;
}

/** `null` everywhere else: a widget is only there to be seen. */
const Context = createContext<Arranging | null>(null);
export const ArrangingProvider = Context.Provider;
export const useArranging = () => useContext(Context);

/** The name of the widget, which a double-click changes. */
export function Title({ children }: { children: string }) {
  const arranging = useArranging();
  const button = useRef<HTMLButtonElement>(null);
  if (!arranging) return <h2>{children}</h2>;
  const { naming, setNaming } = arranging;
  if (naming) {
    return (
      <TitleInput
        arranging={arranging}
        onDone={(byKey) => {
          setNaming(false);
          if (byKey) requestAnimationFrame(() => button.current?.focus({ preventScroll: true }));
        }}
      />
    );
  }
  return (
    <h2>
      <button
        ref={button}
        type="button"
        className="widget-title"
        title={t.arrange.renameHelp}
        onDoubleClick={() => setNaming(true)}
        // With the keyboard, there is no double-click.
        onClick={({ detail }) => detail === 0 && setNaming(true)}
        onKeyDown={({ key }) => key === "F2" && setNaming(true)}
      >
        {children}
      </button>
    </h2>
  );
}

function TitleInput({
  arranging: { title, onRename },
  onDone,
}: {
  arranging: Arranging;
  onDone: (byKey: boolean) => void;
}) {
  const [text, setText] = useState(title);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    input.current!.focus({ preventScroll: true });
    input.current!.select();
  }, []);
  /** Leaving the field after Enter or Escape must not write it again. */
  const over = useRef(false);
  const finish = (kept: boolean, byKey: boolean) => {
    if (over.current) return;
    over.current = true;
    const next = text.trim();
    if (kept && next && next !== title) onRename(next);
    onDone(byKey);
  };
  return (
    <input
      ref={input}
      className="widget-title-input"
      aria-label={t.common.name}
      value={text}
      onChange={({ target }) => setText(target.value)}
      onBlur={({ target }) => {
        // Only another window came in front.
        if (document.activeElement !== target) finish(true, false);
      }}
      onKeyDown={(event) => {
        // Enter may only choose a word, in some languages.
        if (event.nativeEvent.isComposing) return;
        if (event.key === "Enter" || event.key === "Escape") finish(event.key === "Enter", true);
      }}
    />
  );
}

/** « + »: checks what is shown. */
export function ColumnsButton() {
  const columns = useArranging()?.columns;
  const button = useRef<HTMLButtonElement>(null);
  const [place, setPlace] = useState<{ x: number; y: number } | null>(null);
  if (!columns) return null;
  const { name, list, offered, most, onChange } = columns;
  const codes = list.map(({ code }) => code);
  const items = offered.map(({ code, name }): MenuItem => {
    const checked = codes.includes(code);
    return {
      key: code,
      label: name,
      checked,
      // It always shows something, and not more than it can.
      disabled: checked ? codes.length === 1 : codes.length >= most,
      onSelect: () => onChange(checked ? codes.filter((one) => one !== code) : [...codes, code]),
    };
  });
  return (
    <>
      <button
        ref={button}
        type="button"
        className="arrange-tool"
        aria-label={t.arrange.addInformation}
        title={t.arrange.addInformation}
        aria-haspopup="menu"
        aria-expanded={place !== null}
        onClick={({ currentTarget }) => {
          if (place) return setPlace(null);
          const { right, bottom } = currentTarget.getBoundingClientRect();
          setPlace({ x: right, y: bottom + 4 });
        }}
      >
        <Icon name="plus" size={16} />
      </button>
      {place && (
        <Menu
          title={name}
          items={items}
          {...place}
          onClose={() => {
            setPlace(null);
            button.current?.focus({ preventScroll: true });
          }}
        />
      )}
    </>
  );
}

const nothing: Columns["list"] = [];

/** What lets each column be dragged, by its place. */
export function useColumnSorting() {
  const columns = useArranging()?.columns;
  const sorting = useSorting(
    columns?.list ?? nothing,
    (next) => columns?.onChange(next.map(({ code }) => code)),
    "x",
  );
  return (index: number) => (columns ? { ...sorting(index), title: t.arrange.dragHelp } : {});
}

/** What a widget shows is not for now, except what can be arranged. */
export function Still({ children }: { children: ReactNode }) {
  return useArranging() ? (
    <div inert className="widget-still">
      {children}
    </div>
  ) : (
    children
  );
}
