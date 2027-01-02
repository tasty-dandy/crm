/** The changes of a record that wait for someone else, under the values that they would replace. */
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { createContext, type ReactNode, useContext, useState } from "react";
import type { ChangeAccepted } from "../../api/types/ChangeAccepted.ts";
import type { ChangeRefused } from "../../api/types/ChangeRefused.ts";
import type { Field } from "../../api/types/Field.ts";
import type { ProposedValue } from "../../api/types/ProposedValue.ts";
import type { ProposedValueToShow } from "../../api/types/ProposedValueToShow.ts";
import type { RecordChanges } from "../../api/types/RecordChanges.ts";
import type { WaitingChange } from "../../api/types/WaitingChange.ts";
import type { WholeValue } from "../../api/types/WholeValue.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import { Button, Dialog, ErrorNote, Labeled } from "../../ui/controls.tsx";
import { list, moment } from "../../ui/format.ts";
import { actorName } from "../records/changes.ts";
import { RecordIn } from "./files/content.ts";
import { FieldText } from "./FieldText.tsx";
import { WithStates } from "./formula/States.tsx";
import { MaskedRow, OnDemand } from "./Masked.tsx";
import { LINKS } from "./queries.ts";
import type { ExtendedSchema } from "./schema.ts";
import "./pending.css";

interface Kind {
  name: string;
  one: string;
}

interface Known {
  /** What tells who saw a value of this record. */
  history: string[];
  changes: RecordChanges;
}

const ChangesIn = createContext<Known | null>(null);

/** What waits for this record and where its results come from, for all that is drawn inside. */
export function WithChanges({
  kind,
  id,
  now = true,
  children,
}: {
  kind: Kind;
  id: string;
  /** Not as it was: nothing waited in the past. */
  now?: boolean;
  children: ReactNode;
}) {
  const { tenant, api } = useTenant();
  const { data } = useQuery({
    // Read again with the record.
    queryKey: [tenant.id, kind.name, id, "changes"],
    queryFn: () =>
      api<RecordChanges>("GET", `/schemas/approvals/records/${encodeURIComponent(kind.one)}/${id}`),
    enabled: now,
  });
  const known = now && data ? { history: [kind.name, id, "history"], changes: data } : null;
  return (
    <RecordIn value={id}>
      <WithStates kind={kind} id={id} now={now}>
        <ChangesIn value={known}>{children}</ChangesIn>
      </WithStates>
    </RecordIn>
  );
}

/**
 * What waits for a field of this row, and which change it is in. `row`: nothing for the record
 * itself, `null` when it is not known.
 */
export function usePendingIn(row: string | null | undefined) {
  const waiting = useContext(ChangesIn)?.changes.waiting ?? [];
  return (field: Field): { change: WaitingChange; value: ProposedValue } | undefined => {
    if (row === null) return undefined;
    const its = waiting.filter((one) => row === undefined || one.row === row);
    for (const change of its) {
      const value = change.values.find((one) => one.field === field.id);
      if (value) return { change, value };
    }
    return undefined;
  };
}

/** The value asked for, and what can be done with it. Nothing if none is. */
export function Pending({ field, schemas }: { field: Field; schemas: ExtendedSchema[] }) {
  const known = useContext(ChangesIn);
  const found = usePendingIn(useContext(MaskedRow))(field);
  if (!known || !found) return null;
  const { change, value } = found;
  const words = t.schemas.approvals;
  const text = <Proposed {...{ change, value, field, schemas }} history={known.history} />;
  return (
    <section className="pending" aria-label={words.waitingFor(named(field.labels))}>
      {change.own ? (
        <p>
          <strong>{words.newValue(named(field.labels))}</strong>
          {t.common.colon}
          {text}
        </p>
      ) : (
        <p>
          <strong>{authorOf(change)}</strong> {words.proposes} {text} · {moment(change.asked_at)}
        </p>
      )}
      {value.value !== null && <p>{words.oldStays}</p>}
      {change.values.length > 1 && <p>{words.together(named(change.labels))}</p>}
      <Who change={change} />
      <Answers change={change} />
    </section>
  );
}

/** Who can accept it. */
function Who({ change }: { change: WaitingChange }) {
  const words = t.schemas.approvals;
  if (change.alone) return <p>{words.alone}</p>;
  // They have the buttons.
  if (change.actions.some(({ key }) => key === "accept_change")) return null;
  const { roles } = change;
  return (
    <p>
      {words.approvedBy}
      {t.common.colon}
      {roles.length === 0 ? words.administrator : <strong>{list(roles)}</strong>}.
      {roles.length > 0 && !change.reachable && ` ${words.nobody}`}
    </p>
  );
}

export const authorOf = ({ actor, actor_name, connection }: WaitingChange) => {
  const name = actorName(actor, actor_name);
  return connection ? t.records.through(name, connection) : name;
};

/** A value that is asked for, masked as the others are. */
export function Proposed({
  change,
  value,
  field,
  schemas,
  history,
}: {
  change: WaitingChange;
  value: ProposedValue;
  field: Field;
  schemas: ExtendedSchema[];
  history: string[];
}) {
  const { perform } = useTenant();
  if (value.value === null) return <em>{t.schemas.approvals.emptied}</em>;
  if (!field.masked) return <FieldText field={field} value={value.value} schemas={schemas} />;
  const { reveal } = value;
  const text = String(value.value);
  if (!reveal) return text;
  const show = () => {
    const asked: ProposedValueToShow = { field: field.id };
    return perform<WholeValue>(reveal, "POST", `/schemas/approvals/${change.id}/reveal`, asked);
  };
  return <OnDemand key={text} {...{ text, reveal, show }} name={named(field.labels)} told={history} />;
}

/** The buttons of a change, as the server gives them. */
export function Answers({ change }: { change: WaitingChange }) {
  const { tenant, perform } = useTenant();
  const queryClient = useQueryClient();
  const [asking, setAsking] = useState<"accept" | "refuse" | null>(null);
  const [reason, setReason] = useState("");
  const words = t.schemas.approvals;
  const url = `/schemas/approvals/${change.id}`;
  const actionOf = (key: string) => change.actions.find((one) => one.key === key);
  const [accept, refuse, withdraw] = ["accept_change", "refuse_change", "withdraw_change"].map(actionOf);
  const answer = useAction({
    mutationFn: async (what: "accept" | "refuse" | "withdraw") => {
      if (what === "accept") {
        const body: ChangeAccepted = { alone: change.alone };
        await perform(accept!, "POST", `${url}/accept`, body);
      } else if (what === "refuse") {
        const body: ChangeRefused = { reason };
        await perform(refuse!, "POST", `${url}/refuse`, body);
      } else {
        await perform(withdraw!, "POST", `${url}/withdraw`);
      }
    },
    // Lists, widgets and links may show what changed.
    onSuccess: () =>
      queryClient.invalidateQueries({
        predicate: ({ queryKey: [of, what] }) => of === tenant.id && what !== LINKS,
      }),
    onDone: () => setAsking(null),
  });
  const close = () => {
    setAsking(null);
    setReason("");
    answer.reset();
  };
  const about = named(change.labels);
  const button = (action: typeof accept, primary: boolean, onClick: () => void) =>
    action && (
      <Button
        writes
        primary={primary}
        locked={action.off !== null}
        busy={answer.isPending}
        aria-label={`${named(action.names)} · ${about}`}
        onClick={onClick}
      >
        {named(action.names)}
      </Button>
    );
  return (
    <>
      <div className="row tight">
        {button(accept, true, () => (change.alone ? setAsking("accept") : answer.mutate("accept")))}
        {button(refuse, false, () => setAsking("refuse"))}
        {button(withdraw, false, () => answer.mutate("withdraw"))}
      </div>
      {asking === null && <ErrorNote error={answer.error} />}
      {asking === "accept" && (
        <Dialog title={words.aloneTitle} onClose={close}>
          <p>{words.aloneHelp}</p>
          <ErrorNote error={answer.error} />
          <div className="row">
            <Button primary busy={answer.isPending} onClick={() => answer.mutate("accept")}>
              {named(accept!.names)}
            </Button>
            <Button onClick={close}>{t.common.cancel}</Button>
          </div>
        </Dialog>
      )}
      {asking === "refuse" && (
        <Dialog title={words.refuseTitle} onClose={close}>
          <form
            className="stack tight"
            noValidate
            onSubmit={(event) => {
              event.preventDefault();
              answer.mutate("refuse");
            }}
          >
            <Labeled
              label={words.reason}
              help={words.refuseHelp(authorOf(change))}
              error={problemOf(answer.error, "reason")}
            >
              {(attributes) => (
                <textarea
                  {...attributes}
                  rows={3}
                  required
                  value={reason}
                  onChange={({ target }) => setReason(target.value)}
                />
              )}
            </Labeled>
            {!problemOf(answer.error, "reason") && <ErrorNote error={answer.error} />}
            <div className="row">
              <Button type="submit" primary busy={answer.isPending}>
                {named(refuse!.names)}
              </Button>
              <Button onClick={close}>{t.common.cancel}</Button>
            </div>
          </form>
        </Dialog>
      )}
    </>
  );
}

/** Why what the person asked for was refused, until they ask again. */
export function RefusedChanges() {
  const refused = useContext(ChangesIn)?.changes.refused ?? [];
  return refused.map(({ id, labels, by, at, reason }) => (
    <output key={id} className="banner warm">
      <span>
        <strong>{t.schemas.approvals.refused(named(labels), by, at && moment(at))}</strong> {reason}
      </span>
    </output>
  ));
}
