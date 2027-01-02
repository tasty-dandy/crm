/** Where the words that someone typed are in a text. */
import { plain } from "../../ui/matching.ts";

export interface Piece {
  text: string;
  marked: boolean;
}

/** What is only digits is found whatever is between them: « 0612 » in « 06 12 34 ». */
const isNumber = (word: string) => /^[+\d][\d.]{2,}$/.test(word);
const BETWEEN = /[\s.()/-]/;

/** The text cut around each word, whatever the accents and the case. */
export function piecesOf(text: string, typed: string): Piece[] {
  const letters = [...text];
  const marked = letters.map(() => false);
  for (const word of plain(typed).split(/\s+/).filter(Boolean)) {
    const loose = isNumber(word);
    const wanted = loose ? word.replaceAll(".", "") : word;
    // Each plain letter, with the place of the one that it comes from.
    const places: number[] = [];
    let all = "";
    letters.forEach((letter, at) => {
      if (loose && BETWEEN.test(letter)) return;
      const folded = plain(letter) || letter;
      all += folded;
      for (let index = 0; index < folded.length; index++) places.push(at);
    });
    for (let at = all.indexOf(wanted); at >= 0; at = all.indexOf(wanted, at + wanted.length)) {
      marked.fill(true, places[at], places[at + wanted.length - 1]! + 1);
    }
  }
  const pieces: Piece[] = [];
  letters.forEach((letter, at) => {
    const last = pieces.at(-1);
    if (last && last.marked === marked[at]) last.text += letter;
    else pieces.push({ text: letter, marked: marked[at]! });
  });
  return pieces;
}
