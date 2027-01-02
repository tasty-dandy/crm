import { useSupplied } from "../../core/module.ts";
import { named } from "../../i18n/names.ts";
import { usePageTitle } from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { colorOf, LetterTile } from "../../ui/tiles.tsx";
import { propertiesOf } from "../records/kind.ts";
import { MergedChip } from "../records/merging/Merged.tsx";
import {
  Fact,
  RecordActions,
  RecordMenu,
  RecordNotices,
  RecordPage,
  type PageProps,
  useRecordState,
} from "../records/RecordPage.tsx";
import { RecordImage } from "../schemas/files/Files.tsx";
import { CustomizeButton } from "../widgets/CustomizeButton.tsx";
import { Screen } from "../widgets/Screen.tsx";
import { Changed, DeliveredBy, useTakingBack } from "./Delivered.tsx";
import type { OwnDetail, OwnKind } from "./kind.ts";
import { ownWidgets } from "./supplied.tsx";

export function OwnPage({ kind }: { kind: OwnKind }) {
  return (
    <RecordPage<OwnDetail> kind={kind}>
      {(props) => <Page key={props.record.id} kind={kind} {...props} />}
    </RecordPage>
  );
}

const LOOKS = {
  created_at: { icon: "plus", color: "blue" },
  updated_at: { icon: "pen", color: "purple" },
} as const;

function Page({ kind, record, at, schemas, head }: PageProps<OwnDetail> & { kind: OwnKind }) {
  const { id, name } = record;
  usePageTitle(name);
  const state = useRecordState(kind, record, at);
  const taking = useTakingBack(kind, record);
  const supplied = useSupplied({ object: kind.name, id, name, frozen: state.frozen, at });
  return (
    <>
      <RecordNotices
        kind={kind}
        record={record}
        at={at}
        schemas={schemas}
        state={state}
        error={taking.error}
      />
      <section className="card stack">
        <div className="row apart">
          <div className="page-title">
            <RecordImage fields={propertiesOf(kind, schemas)} values={record.extended} schemas={schemas} size="large">
              <LetterTile name={name} color={colorOf(name)} size="large" />
            </RecordImage>
            <h1>{name}</h1>
            <MergedChip merged={state.merged} />
          </div>
          <div className="row">
            {at === null && <CustomizeButton screen={kind.name} record={id} />}
            <RecordActions kind={kind} id={id} state={state} />
            {at === null && <RecordMenu {...{ kind, id, name, state }} />}
          </div>
        </div>
        {at === null && <DeliveredBy kind={kind} record={record} />}
        <dl className="facts">
          {head.map(({ key, labels }) => {
            const name = key as keyof typeof LOOKS;
            return (
              <Fact key={key} {...LOOKS[name]} label={named(labels)} value={moment(record[name])} />
            );
          })}
        </dl>
        {at === null && <Changed {...{ kind, record, schemas, state, taking }} />}
      </section>
      <Screen
        screen={kind.name}
        record={id}
        past={at !== null}
        supplied={{ ...supplied, ...ownWidgets({ kind, record, at, schemas, frozen: state.frozen }) }}
      />
    </>
  );
}
