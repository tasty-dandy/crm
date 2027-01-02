/** Relates the record on the screen to another one, with what is in the middle. */
import { useState } from "react";
import type { AvailablePreset } from "../../api/types/AvailablePreset.ts";
import type { OfferedRelation } from "../../api/types/OfferedRelation.ts";
import type { RecordRelation } from "../../api/types/RecordRelation.ts";
import type { RelationInput } from "../../api/types/RelationInput.ts";
import type { RelationMiddle } from "../../api/types/RelationMiddle.ts";
import type { RelationUpdate } from "../../api/types/RelationUpdate.ts";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import { ApiError } from "../../api/error.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { named, ownName } from "../../i18n/names.ts";
import { Button, Dialog, ErrorNote, LoadFailure, Loading, Select } from "../../ui/controls.tsx";
import { useStart, WithPresets } from "../presets/useStart.tsx";
import { type Choice, Chooser } from "../records/Picker.tsx";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { type Values, valuesOf } from "../schemas/values.ts";
import {
  addressOf,
  type Here,
  useCandidates,
  useObjects,
  useOffered,
  useRelationChange,
} from "./queries.ts";
import { NewType } from "./TypeDialog.tsx";

/** At most what the server sends. */
const SHOWN = 10;

/** In the list of the types: makes another one. */
const NEW = "new";

/** Where what is typed for the record in the middle is, in the words of the server. */
const MIDDLE = "middle.extended";

export function Relate({
  here,
  add,
  makeType,
  schemas,
  onClose,
}: {
  here: Here;
  /** None as long as there is no type for these records. */
  add: ScreenAction | undefined;
  /** Whether this person sets the types. */
  makeType: boolean;
  schemas: ExtendedSchema[];
  onClose: () => void;
}) {
  const offered = useOffered(here);
  const [chosen, setChosen] = useState("");
  /** Once related, it may not be offered any more: it stays until this closes. */
  const [last, setLast] = useState<OfferedRelation>();
  const [making, setMaking] = useState(false);
  const texts = t.relations;
  // The only one there is needs no choice.
  const only = offered.data?.length === 1 && !makeType ? offered.data[0] : undefined;
  const found = offered.data?.find(({ key }) => key === chosen) ?? only;
  if (found && found !== last) setLast(found);
  const one = found ?? last;
  const choose = (key: string) => {
    setLast(undefined);
    setChosen(key);
  };
  return (
    <>
      <Dialog title={add ? named(add.names) : texts.relate} onClose={onClose}>
        {!offered.data ? (
          offered.error ? (
            <LoadFailure error={offered.error} retry={() => void offered.refetch()} />
          ) : (
            <Loading />
          )
        ) : (
          <div className="stack tight">
            {offered.data.length === 0 && <p className="muted">{texts.noneOffered}</p>}
            <Select
              label={texts.which}
              value={one?.key ?? ""}
              onChange={(key) => (key === NEW ? setMaking(true) : choose(key))}
              options={[
                { value: "", label: t.objects.choose },
                ...offered.data.map(({ key, labels }) => ({ value: key, label: named(labels) })),
                ...(makeType ? [{ value: NEW, label: `${texts.newType}…` }] : []),
              ]}
            />
            {one && add ? (
              <WithPresets key={one.key} target={one.middle ?? ""}>
                {(presets) => (
                  <Form
                    here={here}
                    action={add}
                    offered={one}
                    presets={presets}
                    schemas={schemas}
                    onClose={onClose}
                  />
                )}
              </WithPresets>
            ) : (
              <div className="row">
                <Button onClick={onClose}>{t.common.cancel}</Button>
              </div>
            )}
          </div>
        )}
      </Dialog>
      {making && (
        <NewType
          from={{ source: here.kind.one }}
          onClose={() => setMaking(false)}
          onDone={({ module, key }) => {
            // Its name is there as soon as it can be used for this record.
            choose(`${module}.${key}`);
            setMaking(false);
          }}
        />
      )}
    </>
  );
}

function Form({
  here,
  action,
  offered,
  presets,
  schemas,
  onClose,
}: {
  here: Here;
  action: ScreenAction;
  offered: OfferedRelation;
  presets: AvailablePreset[];
  schemas: ExtendedSchema[];
  onClose: () => void;
}) {
  const { perform } = useTenant();
  const objects = useObjects();
  const [record, setRecord] = useState<Choice | null>(null);
  const [search, setSearch] = useState("");
  const found = useCandidates(here, offered, search, record === null);
  const { type, side, middle, guard } = offered;
  const its = middle ? objects(middle) : undefined;
  const start = useStart({ target: its?.target ?? "", schemas, presets, usual: {} });
  const relate = useRelationChange(
    here,
    (record: string) => {
      const extended = valuesOf(start.properties, start.extended, schemas);
      const input: RelationInput = { type, side, record, middle: middle ? { extended } : null };
      return perform(action, "POST", addressOf(here), input);
    },
    onClose,
  );
  const texts = t.relations;
  return (
    <form
      noValidate
      className="stack tight"
      onSubmit={(event) => {
        event.preventDefault();
        if (record && !relate.isPending) relate.mutate(record.id);
      }}
    >
      <Chooser
        label={texts.whichRecord}
        value={record}
        search={search}
        onSearch={setSearch}
        searchLabel={texts.search}
        noMatch={texts.noMatch}
        found={found}
        choices={found.data?.map(({ id, name }) => ({ id, name }))}
        more={found.data?.length === SHOWN}
        onChange={setRecord}
        error={problemOf(relate.error, "record")}
      />
      {guard && <p className="muted">{texts.onlyThose(named(guard))}</p>}
      {its && (
        <>
          <h3>{ownName(its.names)}</h3>
          {start.choice}
          <ExtendedInput
            fields={start.properties}
            drafts={start.extended}
            onChange={start.setExtended}
            schemas={schemas}
            error={relate.error}
            path={MIDDLE}
          />
        </>
      )}
      {!isTold(relate.error, "record") && <ErrorNote error={relate.error} />}
      <div className="row">
        <Button type="submit" primary idle={record === null} busy={relate.isPending}>
          {texts.submit}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </form>
  );
}

/** Whether it is told beside what it is about. */
const isTold = (error: unknown, ...fields: string[]) =>
  error instanceof ApiError &&
  error.field !== null &&
  (fields.includes(error.field) || error.field.startsWith(`${MIDDLE}.`));

/** Changes what is in the middle: the two records stay related. */
export function EditMiddle({
  here,
  action,
  relation,
  middle,
  schemas,
  onClose,
}: {
  here: Here;
  action: ScreenAction;
  relation: RecordRelation;
  middle: RelationMiddle;
  schemas: ExtendedSchema[];
  onClose: () => void;
}) {
  const { perform } = useTenant();
  const objects = useObjects();
  const start = useStart({
    target: objects(middle.object)?.target ?? "",
    schemas,
    presets: [],
    usual: {},
    saved: middle.extended as Values,
  });
  const save = useRelationChange<void, unknown>(
    here,
    () => {
      const extended = valuesOf(start.properties, start.extended, schemas);
      const input: RelationUpdate = { middle: { extended } };
      return perform(action, "PUT", `${addressOf(here)}/${relation.id}`, input);
    },
    onClose,
  );
  return (
    <Dialog title={`${named(relation.labels)}${t.common.colon}${relation.record.name}`} onClose={onClose}>
      <form
        noValidate
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (!save.isPending) save.mutate();
        }}
      >
        <ExtendedInput
          fields={start.properties}
          drafts={start.extended}
          onChange={start.setExtended}
          schemas={schemas}
          error={save.error}
          path={MIDDLE}
        />
        {!isTold(save.error) && <ErrorNote error={save.error} />}
        <div className="row">
          <Button type="submit" primary busy={save.isPending}>
            {t.common.save}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </form>
    </Dialog>
  );
}
