import { keepPreviousData, useQuery, useQueryClient } from "@tanstack/react-query";
import type { MergeAsked } from "../../../api/types/MergeAsked.ts";
import type { MergeDone } from "../../../api/types/MergeDone.ts";
import type { MergedInto } from "../../../api/types/MergedInto.ts";
import type { MergePreview } from "../../../api/types/MergePreview.ts";
import { useTenant } from "../../../core/tenant.ts";
import { useRecordChange } from "../queries.ts";
import type { RecordKind } from "../kind.ts";
import { type Choices, given } from "./given.ts";

type Kind = Pick<RecordKind<string>, "name" | "one">;

const addressOf = ({ one }: Kind, id: string) =>
  `/views/${encodeURIComponent(one)}/records/${id}`;

/** What would happen with what is chosen so far. Nothing is done. */
export function usePreview(kind: Kind, choices: Choices) {
  const { tenant, api } = useTenant();
  const asked = JSON.stringify(given(choices));
  return useQuery({
    queryKey: [tenant.id, kind.name, choices.one, "merge", asked],
    queryFn: () =>
      api<MergePreview>(
        "GET",
        `${addressOf(kind, choices.one)}/merge?${new URLSearchParams({ given: asked })}`,
      ),
    placeholderData: keepPreviousData,
    // Others change them at any moment.
    staleTime: 0,
    gcTime: 0,
  });
}

/** `onSaved`: before anything is read again, as the record of the page may be the archived one. */
export function useMerge(kind: Kind, onSaved: (kept: string) => void) {
  const { tenant, perform } = useTenant();
  const queryClient = useQueryClient();
  return useRecordChange(kind, async ({ choices, preview }: { choices: Choices; preview: MergePreview }) => {
    const body: MergeAsked = { given: given(choices), version: preview.version };
    const path = `${addressOf(kind, choices.one)}/merge`;
    const { id } = await perform<MergeDone>(preview.merge, "POST", path, body);
    onSaved(id);
    // Any other record may have led to the one that is gone.
    void queryClient.invalidateQueries({ queryKey: [tenant.id] });
  });
}

/** What became of a record that is archived: nothing unless it was merged. */
export function useMerged(kind: Kind, id: string, archived: boolean) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, kind.name, id, "merged"],
    queryFn: () => api<MergedInto | null>("GET", `${addressOf(kind, id)}/merged`),
    enabled: archived,
  });
}
