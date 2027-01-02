/**
 * Someone arranging a page builds its widgets in « Modules », which then leads back to the page.
 * Where to go is in the address, so that it outlives a reload.
 */
import { isInside } from "../guards/roundTrip.ts";

export interface WidgetTrip {
  /** Key of the screen that is being arranged. */
  screen: string;
  /** Where it was asked for, inside the tenant. */
  back: string;
  /** Name of this screen. */
  from: string;
  /** Name of the section that gets a new widget. */
  into?: string | undefined;
}

/** What the page finds in the state of its address. */
export interface Made {
  /** Key of the widget to place. */
  widget?: string;
}

export const WIDGETS_PATH = "objets/widgets";
/** In the address of the page that makes a widget: key of the block whose objects it can show. */
export const MODULE = "module";

/** Address of the page that makes a widget, then leads back. */
export const newWidgetPath = (trip: WidgetTrip) => `${WIDGETS_PATH}/nouveau?${queryOf(trip)}`;

/** Address of the settings of a widget. */
export const widgetPath = (id: string, trip?: WidgetTrip) =>
  `${WIDGETS_PATH}/${id}${trip ? `?${queryOf(trip)}` : ""}`;

const queryOf = ({ screen, back, from, into }: WidgetTrip) =>
  new URLSearchParams({ ecran: screen, retour: back, depuis: from, ...(into && { dans: into }) });

/** `null` for someone who comes from « Modules ». */
export function widgetTripOf(params: URLSearchParams): WidgetTrip | null {
  const [screen, back, from] = ["ecran", "retour", "depuis"].map((name) => params.get(name));
  const into = params.get("dans") ?? undefined;
  return screen && back && from && isInside(back) ? { screen, back, from, into } : null;
}
