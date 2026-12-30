import type { WidgetData } from "../../api/types/WidgetData.ts";
import type { WidgetView } from "../../api/types/WidgetView.ts";
import { t } from "../../i18n/index.ts";

/** What a component gets to draw a widget. */
export interface DrawingProps {
  widget: WidgetView;
  data: WidgetData;
  /** Opens a tab of the screen. */
  open: (tab: string) => void;
}

export const Nothing = () => <p className="muted">{t.widgets.nothing}</p>;
