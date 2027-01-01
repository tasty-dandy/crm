import { expect, test } from "vitest";
import { drawingOf, NotDrawn } from "./draw.ts";

test("a diagram is an image of its own size", () => {
  const svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="-50 -10 450.2 258"><text>é</text></svg>';
  const { address, width, height } = drawingOf({ svg });
  expect([width, height]).toEqual([451, 258]);
  expect(decodeURIComponent(address)).toBe(`data:image/svg+xml;charset=utf-8,${svg}`);
});

test("one that is not understood says where to look", () => {
  const lineOf = (refusal: string) => {
    try {
      drawingOf({ refusal });
    } catch (error) {
      return (error as NotDrawn).line;
    }
    return undefined;
  };
  expect(lineOf("Error at line 2, column 3: Unclosed edge label")).toBe(2);
  expect(lineOf("")).toBe(null);
  expect(() => drawingOf({ svg: "<svg></svg>" })).toThrow(NotDrawn);
});
