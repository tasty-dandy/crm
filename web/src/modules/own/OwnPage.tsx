import { useSupplied } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { usePageTitle } from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { colorOf, LetterTile } from "../../ui/tiles.tsx";
import {
  Fact,
  RecordActions,
  RecordNotices,
  RecordPage,
  type RecordProps,
  useRecordState,
} from "../records/RecordPage.tsx";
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

function Page({ kind, record, at, schemas }: RecordProps<OwnDetail> & { kind: OwnKind }) {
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
            <LetterTile name={name} color={colorOf(name)} size="large" />
            <h1>{name}</h1>
          </div>
          <div className="row">
            {at === null && <CustomizeButton screen={kind.name} record={id} />}
            <RecordActions kind={kind} id={id} state={state} />
          </div>
        </div>
        {at === null && <DeliveredBy kind={kind} record={record} />}
        <dl className="facts">
          <Fact icon="plus" color="blue" label={t.own.createdAt} value={moment(record.created_at)} />
          <Fact icon="pen" color="purple" label={t.own.updatedAt} value={moment(record.updated_at)} />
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
