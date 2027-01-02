/** Taking away a module, an object or a table that the tenant made. */
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "react-router";
import type { Action } from "../../../api/types/Action.ts";
import type { ModuleAction } from "../../../api/types/ModuleAction.ts";
import type { ModuleArchive } from "../../../api/types/ModuleArchive.ts";
import type { ModuleRemoval } from "../../../api/types/ModuleRemoval.ts";
import type { SettingChange } from "../../../api/types/SettingChange.ts";
import { useAction } from "../../../api/useAction.ts";
import { lookOf, titleIn } from "../../../core/events.ts";
import { useTellingModules } from "../../../core/module.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { messageOf } from "../../../i18n/messages.ts";
import { ownName } from "../../../i18n/names.ts";
import { enumeration } from "../../../i18n/words.ts";
import { Button, Dialog, ErrorNote, Loading } from "../../../ui/controls.tsx";
import { heldText } from "../held.ts";
import { addressOf } from "./archives.ts";
import { useDeleting } from "./scope.ts";

type Which = Pick<ModuleArchive, "kind" | "module" | "object" | "key">;
type Told = Action<ModuleAction>;

/**
 * A change of what a module has: everything read before may be about it. Goes elsewhere first,
 * what is on the screen may not exist any more.
 */
export function useWholeChange(change: () => Promise<unknown>, onDone: () => void) {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  const refresh = () => queryClient.invalidateQueries({ queryKey: [tenant.id] });
  return useAction({
    mutationFn: change,
    onSuccess: () => {
      onDone();
      void refresh();
    },
    onError: () => void refresh(),
  });
}

interface Props {
  /** As the server tells it. Nothing is asked without it. */
  action: Told | undefined;
  what: Which;
  name: string;
  /** Where to go once it is gone, inside the tenant. */
  to: string;
}

/** Only where it can be done: elsewhere, the grid tells where to. */
export function AskedRemoval(props: Props) {
  const [asked, setAsked] = useDeleting();
  return asked && props.action && <Removal {...props} action={props.action} onClose={() => setAsked(false)} />;
}

/** The same with the button that asks for it. */
export function RemoveButton({ action, ...props }: Props) {
  const [asked, setAsked] = useDeleting();
  if (!action) return null;
  return (
    <>
      <Button danger onClick={() => setAsked(true)}>{ownName(action.names)}</Button>
      {asked && <Removal {...props} action={action} onClose={() => setAsked(false)} />}
    </>
  );
}

function Removal({
  action,
  what,
  name,
  to,
  onClose,
}: Props & { action: Told; onClose: () => void }) {
  const texts = t.removal;
  const { tenant, api, path, perform } = useTenant();
  const navigate = useNavigate();
  const address = addressOf(what);
  // Asked again each time: what goes with it changes with the rest.
  const removal = useQuery({
    queryKey: [tenant.id, "removal", address],
    queryFn: () => api<ModuleRemoval>("GET", `${address}/removal`),
    gcTime: 0,
    retry: false,
  });
  const remove = useWholeChange(
    async () => perform(action, "DELETE", address),
    () => void navigate(path(to), { replace: true }),
  );
  const { data, error } = removal;
  if (error) {
    return (
      <Dialog title={t.guards.kept(name)} onClose={onClose}>
        <div role="alert" className="banner warm">
          <span>{messageOf(error)}</span>
        </div>
        <div className="row">
          <Button onClick={onClose}>{t.common.close}</Button>
        </div>
      </Dialog>
    );
  }
  const archived = data?.archived ?? false;
  return (
    <Dialog
      title={archived ? texts.erasing(name) : t.common.deleting(name)}
      onClose={onClose}
    >
      {!data ? (
        <Loading />
      ) : archived ? (
        <p>{data.held.length > 0 ? texts.erasingHelp(heldText(data.held)) : texts.erasingEmpty}</p>
      ) : (
        <>
          <Going changes={data.changes} />
          <p className="muted">{texts.later}</p>
        </>
      )}
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button danger primary idle={!data} busy={remove.isPending} onClick={() => remove.mutate()}>
          {ownName(action.names)}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}

/** What goes with it, then what is no longer the same elsewhere, each kind on its line. */
function Going({ changes }: { changes: SettingChange[] }) {
  const told = changes.filter(({ title }) => title);
  const [removed, others] = [
    told.filter(({ action }) => action === "removed").slice(1),
    // A field that stays is told with what it is about.
    told.filter(({ action, object }) => action !== "removed" && object !== "schema"),
  ];
  return (
    <>
      <h3>{t.removal.goesWith}</h3>
      {removed.length > 0 ? <Kinds changes={removed} /> : <p>{t.removal.alone}</p>}
      {others.length > 0 && (
        <>
          <h3>{t.removal.changes}</h3>
          <Kinds changes={others} />
        </>
      )}
    </>
  );
}

function Kinds({ changes }: { changes: SettingChange[] }) {
  const modules = useTellingModules(changes);
  const kinds = new Map<string, string[]>();
  for (const { object, names, title } of changes) {
    const kind = ownName(names);
    const name = titleIn(lookOf(object, modules), title!);
    kinds.set(kind, [...(kinds.get(kind) ?? []), name]);
  }
  return (
    <dl className="objects-going">
      {[...kinds].map(([kind, those]) => (
        <div key={kind}>
          <dt>{kind}</dt>
          <dd>{enumeration(those)}</dd>
        </div>
      ))}
    </dl>
  );
}
