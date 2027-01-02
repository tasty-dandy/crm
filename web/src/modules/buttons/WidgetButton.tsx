/** A widget that only sends an event from the record that is shown. */
import { useId, useRef, useState } from "react";
import type { WidgetButtonView } from "../../api/types/WidgetButtonView.ts";
import type { WidgetPress } from "../../api/types/WidgetPress.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Button, ErrorNote } from "../../ui/controls.tsx";
import type { Shown } from "../widgets/queries.ts";
import { PressDialog } from "./PressDialog.tsx";
import { usePressWidget } from "./press.ts";
import { newPress } from "./pressId.ts";
import "./buttons.css";

/** How it looks, and why it does nothing for now. */
export function ButtonLook({
  name,
  met = true,
  otherwise = "",
  busy = false,
  onClick,
}: {
  name: string;
  met?: boolean;
  otherwise?: string;
  busy?: boolean;
  onClick?: () => void;
}) {
  const why = useId();
  return (
    <>
      <Button
        primary
        writes
        idle={!met}
        busy={busy}
        aria-describedby={otherwise ? why : undefined}
        onClick={onClick}
      >
        {name}
      </Button>
      {otherwise && (
        <p id={why} className="muted">
          {otherwise}
        </p>
      )}
    </>
  );
}

export function WidgetButton({
  name,
  widget,
  view,
  shown,
}: {
  name: string;
  /** Its key on the screen. */
  widget: string;
  view: WidgetButtonView;
  shown: Shown;
}) {
  const { action, met, otherwise, confirm, question, asks } = view;
  const [asking, setAsking] = useState(false);
  const [done, setDone] = useState(false);
  // The same one until the server says that it is done: whatever is sent twice is done once.
  const id = useRef<string>(null);
  const press = usePressWidget(shown, widget, () => {
    id.current = null;
    setAsking(false);
    setDone(true);
  });
  const go = (values: WidgetPress["values"]) => {
    id.current ??= newPress();
    press.mutate({ action, press: { id: id.current, values } });
  };
  const close = () => {
    setAsking(false);
    press.reset();
  };
  return (
    <div className="widget-button">
      <ButtonLook
        name={name}
        met={met}
        otherwise={otherwise ? named(otherwise) : ""}
        busy={press.isPending}
        onClick={() => {
          setDone(false);
          if (confirm || asks.length > 0) {
            // What failed before says nothing of this time.
            press.reset();
            setAsking(true);
          } else go({});
        }}
      />
      <output className="muted">{done && t.buttons.done}</output>
      {asking ? (
        <PressDialog
          name={name}
          question={confirm ? question : null}
          asks={asks}
          error={press.error}
          busy={press.isPending}
          onGo={go}
          onClose={close}
        />
      ) : (
        <ErrorNote error={press.error} />
      )}
    </div>
  );
}
