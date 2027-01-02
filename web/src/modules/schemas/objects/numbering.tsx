/** A field that the CRM fills in with a number: its counter, and what its rule gives. */
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useNavigate } from "react-router";
import type { Action } from "../../../api/types/Action.ts";
import type { Counter } from "../../../api/types/Counter.ts";
import type { FieldType } from "../../../api/types/FieldType.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { ModuleAction } from "../../../api/types/ModuleAction.ts";
import type { NumberingInput } from "../../../api/types/NumberingInput.ts";
import type { NumberTrial } from "../../../api/types/NumberTrial.ts";
import type { NumberTried } from "../../../api/types/NumberTried.ts";
import { ApiError } from "../../../api/error.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { messageOf } from "../../../i18n/messages.ts";
import { named } from "../../../i18n/names.ts";
import type { Group, Property, Value } from "../../../property-grid/index.ts";
import { Button, Dialog, ErrorNote, TextInput } from "../../../ui/controls.tsx";
import { number } from "../../../i18n/words.ts";
import { useSettled } from "../../../ui/useSettled.ts";
import { type Filling, isNumbered, type NumberingDraft } from "../formula/pieces.ts";
import { NO_MASK } from "./mask.ts";
import { pathTo } from "./place.ts";
import { useSchemaChange } from "../queries.ts";
import { useObject } from "./scope.ts";

const GROUP = "counter";

interface Draft extends Filling {
  type: FieldType;
  labels: Labels;
}

/** As the server reads it. What is not a whole number is refused there, and told there. */
function toSend({ counter, digits, start, rule }: NumberingDraft): NumberingInput {
  const text = (value: Value) => (value === null || value === "" ? null : String(value));
  const whole = (value: Value) => (value === null || value === "" ? null : Number(value));
  const from = whole(start);
  return {
    counter: text(counter),
    digits: whole(digits),
    ...(from !== null && { start: from }),
    rule: text(rule),
  };
}

/** What to send of it. A number is neither of several lines, nor masked. */
export const numberingToSend = (draft: Draft) =>
  isNumbered(draft)
    ? {
        numbered: true,
        numbering: toSend(draft.numbering),
        format: "single_line" as const,
        ...NO_MASK,
      }
    : { numbered: false };

/** The counters there are, each with the field that it numbers. */
function useCounters(enabled: boolean) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "counters"],
    queryFn: () => api<Counter[]>("GET", "/schemas/counters"),
    // They go on with each record.
    staleTime: 0,
    enabled,
  });
}

/** What the rule gives for a real record, once the typing pauses. No number is taken. */
function useNumberTrial(target: string, asked: NumberTrial, enabled: boolean) {
  const { tenant, api } = useTenant();
  const settled = useSettled(JSON.stringify(asked));
  return useQuery({
    queryKey: [tenant.id, "schemas", "numbers", target, settled],
    queryFn: () =>
      api<NumberTried>("POST", `/schemas/numbers/${target}/try`, JSON.parse(settled) as NumberTrial),
    enabled,
    placeholderData: keepPreviousData,
    retry: false,
    gcTime: 0,
  });
}

/** What the grid shows of the number of a field. */
export function useNumbering({
  target,
  field,
  draft,
  locked,
  advance,
}: {
  /** The table, in the schemas. */
  target: string;
  /** The field, if it is there already. */
  field: string | null;
  draft: Draft;
  locked: boolean;
  /** Has its counter go further, as the server tells it. */
  advance?: Action<ModuleAction> | undefined;
}) {
  const { scope } = useObject();
  const navigate = useNavigate();
  const [advancing, setAdvancing] = useState(false);
  const numbered = isNumbered(draft);
  const { data: counters } = useCounters(numbered);
  const counter = counters?.find((one) => one.field === field);
  const name = draft.labels.en ?? named(draft.labels);
  const asked = { field, name, numbering: toSend(draft.numbering), record: null };
  // Who cannot change the settings cannot try any either.
  const trial = useNumberTrial(target, asked, numbered && !locked);
  const tried = trial.data;
  const usual = tried?.numbering;
  const typed = draft.numbering;
  const example = (): string => {
    if (trial.error) return messageOf(trial.error);
    if (!tried) return t.common.loading;
    return tried.number ?? tried.detail ?? t.numbers.nothing;
  };
  const shown: Property[] = [
    ...(counter
      ? [
          {
            key: "numbering.next",
            label: t.numbers.next,
            group: GROUP,
            type: "custom",
            render: ({ id }) => (
              <div id={id} className="row">
                <span>{number(counter.next)}</span>
                {advance && !advance.off && (
                  <Button onClick={() => setAdvancing(true)}>{t.numbers.advance}</Button>
                )}
              </div>
            ),
          } satisfies Property,
        ]
      : []),
    ...(locked
      ? []
      : [
          {
            key: "numbering.example",
            label: tried?.record ? t.numbers.example(tried.record.name) : t.numbers.exampleAlone,
            group: GROUP,
            type: "custom",
            help: t.numbers.free,
            render: ({ id, ...control }) => (
              <output id={id} className="stack tight" aria-describedby={control["aria-describedby"]}>
                <span className={tried?.number && !trial.error ? "number-example" : "error"}>
                  {example()}
                </span>
                {tried?.no_counter && <span className="error">{t.numbers.same}</span>}
              </output>
            ),
          } satisfies Property,
        ]),
  ];
  const groups: Group[] = [
    {
      key: "counters",
      label: t.numbers.all,
      rows: {
        items: (counters ?? []).map((one) => ({
          key: one.field,
          label: one.key,
          detail: `${named(one.one)} · ${named(one.labels)}, ${t.numbers.detail(number(one.next))}`,
          highlighted: one.field === field,
        })),
        empty: t.numbers.none,
        onOpen: (id) => {
          const one = counters?.find((one) => one.field === id);
          const { tables } = scope.structure;
          const table = tables.find((table) => table.target === one?.target);
          if (!table) return;
          const place = { kind: "field", table: table.key, field: id } as const;
          void navigate(path(pathTo(table.object, place)));
        },
      },
    },
  ];
  const { path } = useTenant();
  return {
    asked: {
      // What goes after them in the same group.
      "numbering.rule": (rule: Property): Property[] => [
        { ...rule, ...(rule.type === "text" && { code: true }) },
        ...shown,
      ],
      // Asked when it is saved, with how many there are.
      "numbering.known": (): Property[] => [],
    },
    groups: numbered ? groups : [],
    values: {
      "numbering.counter": typed.counter ?? usual?.counter ?? null,
      "numbering.digits": typed.digits ?? usual?.digits ?? null,
      "numbering.start": typed.start ?? usual?.start ?? null,
      "numbering.rule": typed.rule || usual?.rule || null,
    } satisfies Record<string, Value>,
    dialog: advancing && counter && advance && (
      <Advancing counter={counter} action={advance} onClose={() => setAdvancing(false)} />
    ),
  };
}

function Advancing({
  counter,
  action,
  onClose,
}: {
  counter: Counter;
  action: Action<ModuleAction>;
  onClose: () => void;
}) {
  const { perform } = useTenant();
  const [next, setNext] = useState(String(counter.next));
  const save = useSchemaChange(
    () => perform(action, "POST", `/schemas/counters/${counter.field}/next`, { next: Number(next) }),
    onClose,
  );
  return (
    <Dialog title={t.numbers.advanceTitle} onClose={onClose}>
      <form
        className="stack"
        onSubmit={(event) => {
          event.preventDefault();
          if (!save.isPending) save.mutate(undefined);
        }}
      >
        <TextInput
          label={t.numbers.next}
          type="number"
          min={counter.next}
          step={1}
          required
          value={next}
          onChange={setNext}
        />
        <ErrorNote error={save.error} />
        <div className="row">
          <Button type="submit" primary busy={save.isPending}>
            {t.numbers.advance}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </form>
    </Dialog>
  );
}

/** How many records a field would number. `null`: nothing to confirm. */
export function numberedBy(error: unknown): number | null {
  const reason = error instanceof ApiError ? error.reason : null;
  return reason?.reason === "records_numbered" ? reason.count : null;
}

export const Marking = ({
  name,
  count,
  busy,
  onConfirm,
  onClose,
}: {
  name: string;
  count: number;
  busy: boolean;
  onConfirm: () => void;
  onClose: () => void;
}) => (
  <Dialog title={t.numbers.mark(name)} onClose={onClose}>
    <p>{t.numbers.marked(count)}</p>
    <div className="row">
      <Button primary busy={busy} onClick={onConfirm}>
        {t.numbers.go}
      </Button>
      <Button onClick={onClose}>{t.common.cancel}</Button>
    </div>
  </Dialog>
);
