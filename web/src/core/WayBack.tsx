import { useQuery } from "@tanstack/react-query";
import type { LostTrial } from "../api/types/LostTrial.ts";
import type { SettingChange } from "../api/types/SettingChange.ts";
import type { SettingsWayBack } from "../api/types/SettingsWayBack.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { textOf } from "../i18n/messages.ts";
import { ownName } from "../i18n/names.ts";
import type { Reason } from "../i18n/words.ts";
import { heldText } from "../modules/schemas/held.ts";
import { Button, Dialog, ErrorNote, LoadFailure, Loading } from "../ui/controls.tsx";
import { lookOf, titleIn } from "./events.ts";
import { useTellingModules } from "./module.ts";
import { useRefreshAccess } from "./queries.ts";
import { useTenant } from "./tenant.ts";

const BATCH = "/environments/batch";

/**
 * Gives up all that changed in the settings of this copy since its version, `number`. What
 * people typed to try it goes away too: it is told before anyone does it.
 */
export function WayBack({
  number,
  onBack,
  onClose,
}: {
  number: number;
  onBack: () => void;
  onClose: () => void;
}) {
  const texts = t.environments;
  const { tenant, api, perform } = useTenant();
  const refresh = useRefreshAccess();
  // Someone may be typing in the records right now.
  const { data, error, isFetching, refetch } = useQuery({
    queryKey: [tenant.id, "settings-back"],
    queryFn: () => api<SettingsWayBack>("GET", `${BATCH}/back`),
    gcTime: 0,
  });
  const back = useAction({
    mutationFn: async () => {
      if (data) await perform(data.action, "DELETE", BATCH);
    },
    onSuccess: onBack,
    onSettled: refresh,
  });
  const lost = data?.lost ?? [];
  const again = data?.back ?? [];
  const nameOf = useSettingNames([...lost, ...again]);
  const off = data?.action.off as Reason | null | undefined;
  return (
    <Dialog title={texts.backToTitle(number)} onClose={onClose}>
      {!data ? (
        error && !isFetching ? (
          <LoadFailure error={error} retry={() => void refetch()} />
        ) : (
          <Loading />
        )
      ) : (
        <>
          <p>{texts.changesLost(data.changes)}</p>
          {lost.length > 0 && (
            <div className="banner warm">
              <div>
                <p>{texts.trialsLost}</p>
                <ul>
                  {lost.map((one, index) => (
                    // Two of them can look the same.
                    // oxlint-disable-next-line react/no-array-index-key
                    <li key={index}>{lostText(one, nameOf(one))}</li>
                  ))}
                </ul>
                {lost.some(({ loss }) => loss !== "records" && loss !== "profile") && (
                  <p>{texts.trialsStay}</p>
                )}
              </div>
            </div>
          )}
          {again.length > 0 && (
            <ul>
              {again.map((one, index) => (
                // oxlint-disable-next-line react/no-array-index-key
                <li key={index}>
                  {one.count === null
                    ? texts.comesBackEmpty(nameOf(one))
                    : texts.comesBackWith(nameOf(one), one.count)}
                </li>
              ))}
            </ul>
          )}
          {off && (
            <p role="alert" className="banner alert">
              {textOf(off) ?? t.failures.invalid}
            </p>
          )}
        </>
      )}
      {!off && <ErrorNote error={back.error} />}
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button
          primary
          idle={!data || Boolean(off)}
          busy={back.isPending}
          onClick={() => back.mutate()}
        >
          {texts.backTo(number)}
        </Button>
      </div>
    </Dialog>
  );
}

/** What each setting is called in a sentence. */
function useSettingNames(changes: SettingChange[]) {
  const modules = useTellingModules(changes);
  return ({ object, names, title }: SettingChange) =>
    title ? titleIn(lookOf(object, modules), title) : ownName(names);
}

function lostText({ loss, count, tables }: LostTrial, name: string): string {
  const texts = t.environments.trials;
  if (loss !== "records") return texts[loss](name, count);
  return texts.records(
    name,
    tables.length > 0 ? heldText(tables) : t.environments.otherRecords(count),
  );
}
