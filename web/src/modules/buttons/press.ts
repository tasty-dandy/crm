import { useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import type { WidgetPress } from "../../api/types/WidgetPress.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { WIDGETS } from "../records/queries.ts";
import type { Shown } from "../widgets/queries.ts";

/** Presses the button of a widget, then reads again what may follow. */
export function usePressWidget({ screen, record }: Shown, widget: string, onDone: () => void) {
  const { tenant, perform } = useTenant();
  const queryClient = useQueryClient();
  const refresh = () =>
    queryClient.invalidateQueries({
      // The widgets, and all that is about the record: its history, its workflows.
      predicate: ({ queryKey: [of, name, id] }) =>
        of === tenant.id && (name === WIDGETS || (record !== null && id === record)),
    });
  const press = useAction({
    mutationFn: ({ action, press }: { action: ScreenAction; press: WidgetPress }) => {
      const query = record === null ? "" : `?${new URLSearchParams({ record })}`;
      return perform<void>(action, "POST", `/widgets/screens/${screen}/press/${widget}${query}`, press);
    },
    onSuccess: refresh,
    onDone,
  });
  const { error } = press;
  useEffect(() => {
    // The record may have changed meanwhile: shows how the button is now.
    if (error) void refresh();
    // oxlint-disable-next-line react/exhaustive-deps -- once for each refusal
  }, [error]);
  return press;
}
