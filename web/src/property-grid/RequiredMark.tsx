/**
 * A dot beside the name of what must be filled in: bright while nothing is there, pale once it
 * is. For the eyes only: inputs tell it to screen readers by themselves.
 */
export function RequiredMark({ filled, title }: { filled: boolean; title: string }) {
  return (
    <span className={`pg-required${filled ? " pg-filled" : ""}`} title={title} aria-hidden="true" />
  );
}
