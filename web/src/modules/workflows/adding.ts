/** A record that someone adds to those of a workflow: it is made on its own page, then counts. */
import { useRef, useState } from "react";
import { useSearchParams } from "react-router";
import type { WorkflowRecordInput } from "../../api/types/WorkflowRecordInput.ts";
import { useTenant } from "../../core/tenant.ts";
import { placeOf } from "./address.ts";

/** For the pages that make a record of this type. */
export function useAdding(object: string) {
  const { api, path } = useTenant();
  const place = placeOf(useSearchParams()[0]);
  const made = useRef<{ id: string } | null>(null);
  const [isMade, setMade] = useState(false);
  return {
    /** Where to go back. `null` when nothing asked for this record. */
    back: place && path(place.back),
    /** The record is there, but not in the workflow: trying again only adds it. */
    isMade,
    create: async <Made extends { id: string }>(make: () => Promise<Made>): Promise<Made> => {
      if (!place) return make();
      const record = (made.current as Made | null) ?? (await make());
      made.current = record;
      setMade(true);
      const input: WorkflowRecordInput = { object, id: record.id };
      await api("POST", `/workflows/instances/${place.workflow}/records`, input);
      return record;
    },
  };
}
