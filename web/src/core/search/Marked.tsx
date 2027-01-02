import { piecesOf } from "./marks.ts";

/** A text where the words that were typed stand out. */
export const Marked = ({ text, typed }: { text: string; typed: string }) =>
  piecesOf(text, typed).map((piece, index) =>
    piece.marked ? (
      // oxlint-disable-next-line react/no-array-index-key
      <mark key={index}>{piece.text}</mark>
    ) : (
      piece.text
    ),
  );
