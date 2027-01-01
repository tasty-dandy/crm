import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { t } from "../../../i18n/index.ts";
import { useSettled } from "../../../ui/useSettled.ts";
import { draw, NotDrawn } from "./draw.ts";
import "./diagram.css";

const useDrawing = (text: string) =>
  useQuery({
    queryKey: ["diagram", text],
    queryFn: () => draw(text),
    enabled: text !== "",
    // The same text always gives the same image.
    staleTime: Infinity,
    retry: false,
    networkMode: "always",
    placeholderData: keepPreviousData,
  });

const refusalOf = (error: unknown) =>
  t.schemas.notDrawn(error instanceof NotDrawn ? error.line : null);

/** The diagram of a record. Its text, if it cannot be drawn. */
export function Diagram({ text, name }: { text: string; name: string }) {
  const { data, error } = useDrawing(text);
  if (error) {
    return (
      <span className="diagram-text">
        <code>{text}</code>
        <span className="muted">{refusalOf(error)}</span>
      </span>
    );
  }
  return data ? <Image {...data} name={name} /> : <span className="muted">{t.common.loading}</span>;
}

/** Under the text, while it is typed. */
export function DiagramPreview({ text, name }: { text: string; name: string }) {
  const { data, error } = useDrawing(useSettled(text.trim()));
  if (text.trim() === "") return null;
  return (
    <output className="diagram-preview">
      {error ? (
        <span className="muted">{`${refusalOf(error)} ${t.schemas.keptAnyway}`}</span>
      ) : (
        data && <Image {...data} name={name} />
      )}
    </output>
  );
}

function Image({ address, width, height, name }: Awaited<ReturnType<typeof draw>> & { name: string }) {
  return (
    <img className="diagram" src={address} width={width} height={height} alt={t.schemas.diagramOf(name)} />
  );
}
