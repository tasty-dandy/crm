/** On the page of a record: what it is related with, whichever object that is. */
import { useState } from "react";
import type { RecordRelation } from "../../api/types/RecordRelation.ts";
import type { RelationMiddle } from "../../api/types/RelationMiddle.ts";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import { useBlockTitle } from "../../core/block.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import { Button, LoadFailure, Loading, Opener } from "../../ui/controls.tsx";
import { useRowActions } from "../records/actions.tsx";
import { rowText } from "../records/changes.ts";
import { fieldsOf, type RecordKind } from "../records/kind.ts";
import { RemoveRow } from "../records/Rows.tsx";
import { ToRecord } from "../schemas/FieldText.tsx";
import { useOwnModules } from "../schemas/queries.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import {
  addressOf,
  type Here,
  useObjects,
  useRelationChange,
  useRelations,
  useRelationTypes,
} from "./queries.ts";
import { EditMiddle, Relate } from "./Relate.tsx";

interface Props {
  kind: RecordKind<string>;
  record: { id: string };
  /** Time at which the record is shown, unless it is now. */
  at: string | null;
  schemas: ExtendedSchema[];
  /** Past or archived: nothing can be changed. */
  frozen: boolean;
}

type Opened =
  | { what: "add" }
  | { what: "edit"; relation: RecordRelation; middle: RelationMiddle }
  | { what: "remove"; relation: RecordRelation };

export function RecordRelations({ kind, record, at, schemas, frozen }: Props) {
  const here: Here = { kind, id: record.id };
  const relations = useRelations(here, at);
  const types = useRelationTypes();
  const modules = useOwnModules();
  const { add, edit, remove } = useRowActions(kind, record.id, "relation");
  const objects = useObjects();
  const title = useBlockTitle(t.relations.title);
  const [open, setOpen] = useState<Opened | null>(null);
  const close = () => setOpen(null);
  const texts = t.relations;
  if (!relations.data || !types.data || !modules.data) {
    const error = relations.error ?? types.error ?? modules.error;
    const retry = () =>
      void Promise.all([relations.refetch(), types.refetch(), modules.refetch()]);
    return (
      <section className="card stack">
        <h2>{title}</h2>
        {error ? <LoadFailure error={error} retry={retry} /> : <Loading />}
      </section>
    );
  }
  const all = relations.data;
  /** Whoever sets the types makes the first one from here, if a module can keep it. */
  const makes = types.data.add.off === null && modules.data.length > 0;
  // Most companies relate nothing this way.
  if (all.length === 0 && !add && !makes) return null;
  const locked = add ? add.off !== null : false;
  const middleText = ({ object, extended, name }: RelationMiddle) => {
    const its = objects(object);
    const fields = its ? fieldsOf(its.target, schemas) : [];
    const filled = fields.some(({ key }) => (extended[key] ?? null) !== null);
    const text = filled ? rowText(fields, extended as never, schemas) : name;
    return its ? `${ownName(its.names)}${t.common.colon}${text}` : text;
  };
  const withMiddle = all.some(({ middle }) => middle);
  const canChange = !frozen && remove !== undefined;
  return (
    <section className="card stack">
      <div className="row apart">
        <h2>{title}</h2>
        {!frozen && (add || makes) && (
          <Button writes locked={locked} onClick={() => setOpen({ what: "add" })}>
            {add ? named(add.names) : texts.relate}
          </Button>
        )}
      </div>
      {all.length === 0 ? (
        <p className="muted">{texts.empty}</p>
      ) : (
        <div className="table-card">
          <table>
            <thead>
              <tr>
                <th scope="col">{texts.relation}</th>
                <th scope="col">{texts.record}</th>
                {withMiddle && <th scope="col">{texts.middle}</th>}
                {canChange && (
                  <th scope="col">
                    <span className="visually-hidden">{t.common.actions}</span>
                  </th>
                )}
              </tr>
            </thead>
            <tbody>
              {all.map((relation) => {
                const { id, labels, object, record: other, middle, off_guard, off } = relation;
                const target = objects(object)?.target;
                const opens =
                  !frozen && edit?.off === null && middle !== null && !middle.archived && !off;
                return (
                  <tr key={id} className={opens ? "opens" : undefined}>
                    <td data-label={texts.relation}>{named(labels)}</td>
                    <th scope="row">
                      {target ? (
                        <ToRecord target={target} id={other.id}>
                          {other.name}
                        </ToRecord>
                      ) : (
                        other.name
                      )}{" "}
                      {other.archived && <span className="chip inactive">{texts.archived}</span>}{" "}
                      {off_guard && <span className="chip to-change">{texts.offGuard}</span>}
                    </th>
                    {withMiddle && (
                      <td data-label={texts.middle}>
                        {!middle ? (
                          "–"
                        ) : opens ? (
                          <Opener onOpen={() => setOpen({ what: "edit", relation, middle })}>
                            {middleText(middle)}
                          </Opener>
                        ) : (
                          middleText(middle)
                        )}
                      </td>
                    )}
                    {canChange && (
                      <td className="actions">
                        {remove && !off && (
                          <Button
                            locked={remove.off !== null}
                            aria-label={t.common.removeThis(other.name)}
                            onClick={() => setOpen({ what: "remove", relation })}
                          >
                            {t.common.remove}
                          </Button>
                        )}
                      </td>
                    )}
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
      {all.some(({ off_guard }) => off_guard) && <p className="muted">{texts.offGuardHelp}</p>}
      {open?.what === "add" && (
        <Relate here={here} add={add} makeType={makes} schemas={schemas} onClose={close} />
      )}
      {open?.what === "edit" && edit && (
        <EditMiddle
          here={here}
          action={edit}
          relation={open.relation}
          middle={open.middle}
          schemas={schemas}
          onClose={close}
        />
      )}
      {open?.what === "remove" && remove && (
        <Remove here={here} action={remove} relation={open.relation} onClose={close} />
      )}
    </section>
  );
}

function Remove({
  here,
  action,
  relation: { id, labels, record, middle },
  onClose,
}: {
  here: Here;
  action: ScreenAction;
  relation: RecordRelation;
  onClose: () => void;
}) {
  const { perform } = useTenant();
  const objects = useObjects();
  const remove = useRelationChange<void, unknown>(
    here,
    () => perform(action, "DELETE", `${addressOf(here)}/${id}`),
    onClose,
  );
  const names = middle && !middle.archived ? objects(middle.object)?.names : undefined;
  return (
    <RemoveRow
      title={t.relations.removing}
      confirm={t.common.remove}
      remove={{ ...remove, mutate: () => remove.mutate() }}
      onClose={onClose}
      {...(names && { warning: t.relations.middleArchived(ownName(names)) })}
    >
      {t.relations.noLonger(named(labels), record.name)}
    </RemoveRow>
  );
}
