import { t } from "../../i18n/index.ts";
import type { Choice, Control } from "../../property-grid/index.ts";
import { Icon } from "../../ui/Icon.tsx";
import { useSorting } from "../../ui/sorting.ts";

/** Several things in a property of a grid, in an order that people choose. */
export function Several<T>({
  control,
  list,
  codeOf,
  nameOf,
  add,
  offered,
  onAdd,
  onChange,
}: {
  control: Control;
  list: T[];
  /** Tells one from the others. */
  codeOf: (one: T) => string;
  nameOf: (one: T) => string;
  /** « Ajouter une information ». */
  add: string;
  /** By code. Those that are there already are left out. */
  offered: Choice[];
  onAdd: (code: string) => void;
  onChange: (list: T[]) => void;
}) {
  const { "aria-labelledby": label, ...tied } = control;
  const codes = list.map(codeOf);
  const sorting = useSorting(list, onChange, "y");
  const left = offered.filter(({ value }) => !codes.includes(value));
  return (
    <div className="arrange-several">
      {list.length > 0 && (
        <ul aria-labelledby={label}>
          {list.map((one, index) => (
            <li key={codeOf(one)} {...sorting(index)} title={t.arrange.dragHelp}>
              <span>{nameOf(one)}</span>
              <Order name={nameOf(one)} {...{ index, list, onChange }} />
            </li>
          ))}
        </ul>
      )}
      {left.length > 0 && (
        <select
          {...tied}
          className="pg-input"
          value=""
          onChange={({ target }) => onAdd(target.value)}
        >
          <option value="">{add}</option>
          {left.map(({ value, label: name }) => (
            <option key={value} value={value}>
              {name}
            </option>
          ))}
        </select>
      )}
    </div>
  );
}

/** Up, down and away, for a line of a list. */
export function Order<T>({
  name,
  index,
  list,
  onChange,
}: {
  name: string;
  index: number;
  list: T[];
  onChange: (list: T[]) => void;
}) {
  const swap = (to: number) => {
    const next = list.toSpliced(index, 1);
    next.splice(to, 0, list[index]!);
    onChange(next);
  };
  const moves = [
    { to: index - 1, label: t.arrange.upThis(name), icon: "arrowUp" },
    { to: index + 1, label: t.arrange.downThis(name), icon: "arrowDown" },
  ] as const;
  return (
    <span className="arrange-order">
      {moves.map(({ to, label, icon }) => (
        <button
          key={icon}
          type="button"
          aria-label={label}
          aria-disabled={to < 0 || to >= list.length || undefined}
          onClick={() => to >= 0 && to < list.length && swap(to)}
        >
          <Icon name={icon} size={16} />
        </button>
      ))}
      <button
        type="button"
        aria-label={t.common.removeThis(name)}
        onClick={() => onChange(list.toSpliced(index, 1))}
      >
        ×
      </button>
    </span>
  );
}
