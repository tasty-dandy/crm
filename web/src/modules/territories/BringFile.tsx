import { useState } from "react";
import { useNavigate } from "react-router";
import type { Action } from "../../api/types/Action.ts";
import type { ZoneSetAction } from "../../api/types/ZoneSetAction.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { messageOf, textOf } from "../../i18n/messages.ts";
import { ownName } from "../../i18n/names.ts";
import type { Reason } from "../../i18n/words.ts";
import { FilePicker } from "../../ui/FilePicker.tsx";
import { draftPath } from "./address.ts";
import { useKeepZoneFile, useSendContours } from "./queries.ts";

/** As the server. */
const MEGABYTES = 200;

/** Takes a file of contours, then shows what it gives. */
export function BringFile({
  action,
  set,
  primary = false,
}: {
  action: Action<ZoneSetAction>;
  /** The one that gets other zones. */
  set?: string;
  primary?: boolean;
}) {
  const { path } = useTenant();
  const navigate = useNavigate();
  const send = useSendContours();
  const keep = useKeepZoneFile();
  const [refused, setRefused] = useState<string | null>(null);
  const bring = useAction({
    mutationFn: (file: File) => send(action, file, set),
    onSuccess: keep,
    onDone: ({ id }) => void navigate(path(draftPath(id))),
    onError: (error) => setRefused(messageOf(error)),
  });
  return (
    <div className="stack tight">
      <div>
        <FilePicker
          accept=".geojson,.json"
          megabytes={MEGABYTES}
          primary={primary}
          busy={bring.isPending}
          off={action.off && textOf(action.off as Reason)}
          label={ownName(action.names)}
          onPick={(file) => {
            setRefused(null);
            bring.mutate(file);
          }}
          onRefused={setRefused}
        >
          {bring.isPending ? t.territories.zones.reading : ownName(action.names)}
        </FilePicker>
      </div>
      {refused && (
        <p className="banner alert" role="alert">
          {refused}
        </p>
      )}
    </div>
  );
}
