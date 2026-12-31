/** Where someone is, and where « Annuler » leads back to. */
import { useLocation, useSearchParams } from "react-router";
import { isInside } from "../modules/guards/roundTrip.ts";
import { hereIn, ORIGIN } from "./addresses.ts";
import { useTenant } from "./tenant.ts";

export function useHere(): string | null {
  const { path } = useTenant();
  const { pathname, search } = useLocation();
  return hereIn(path(""), pathname, search);
}

/** The page that led here, if it said so. */
export function useOrigin(): string | null {
  const [params] = useSearchParams();
  const from = params.get(ORIGIN);
  return from !== null && isInside(from) ? from : null;
}
