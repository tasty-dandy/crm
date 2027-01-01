import type { ImportRunDetail } from "../../api/types/ImportRunDetail.ts";
import type { ImportRunPage } from "../../api/types/ImportRunPage.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { ownName } from "../../i18n/names.ts";
import { Button, Dialog, ErrorNote, LoadFailure, Loading } from "../../ui/controls.tsx";
import { IMPORTS, useRefreshImports, useUndoing } from "./queries.ts";

/** Says what undoing a run would do, before it is done. */
export function Undo({ run, onClose }: { run: ImportRunDetail; onClose: () => void }) {
  const texts = t.imports.undoing;
  const { perform } = useTenant();
  const refresh = useRefreshImports();
  const told = useUndoing(run.id);
  const action = run.actions.find(({ key }) => key === "undo")!;
  const undo = useAction({
    mutationFn: () => perform<ImportRunPage>(action, "POST", `${IMPORTS}/runs/${run.id}/undo`),
    onSuccess: refresh,
    onDone: onClose,
  });
  return (
    <Dialog title={texts.title} onClose={onClose}>
      {told.data ? (
        <>
          <ul className="import-undoing">
            <li>{texts.archived(told.data.archived)}</li>
            <li>{texts.restored(told.data.restored)}</li>
            <li>{texts.kept(told.data.kept)}</li>
          </ul>
          {told.data.names.length > 0 && (
            <div>
              <p>{texts.left}</p>
              <ul className="import-names">
                {told.data.names.map(({ id, name }) => (
                  <li key={id}>{name}</li>
                ))}
              </ul>
            </div>
          )}
          {told.data.kept > told.data.names.length && (
            <p className="muted">{texts.others(told.data.kept - told.data.names.length)}</p>
          )}
        </>
      ) : told.error ? (
        <LoadFailure error={told.error} retry={() => void told.refetch()} />
      ) : (
        <Loading />
      )}
      <ErrorNote error={undo.error} />
      <div className="row end">
        <Button onClick={onClose}>{t.common.close}</Button>
        <Button
          danger
          primary
          busy={undo.isPending}
          idle={!told.data}
          onClick={() => undo.mutate()}
        >
          {ownName(action.names)}
        </Button>
      </div>
    </Dialog>
  );
}
