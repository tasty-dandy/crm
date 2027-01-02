import { expect, test } from "vitest";
import { placeOf } from "./Position.tsx";

test("a place has both, or none", () => {
  expect(placeOf({ latitude: "47,2184", longitude: " -1.5536 " })).toEqual({ latitude: 47.2184, longitude: -1.5536 });
  expect(placeOf({ latitude: "", longitude: " " })).toEqual({ latitude: null, longitude: null });
  expect(placeOf({ latitude: "47.2", longitude: "" })).toBeUndefined();
  expect(placeOf({ latitude: "91", longitude: "0" })).toBeUndefined();
  expect(placeOf({ latitude: "ici", longitude: "0" })).toBeUndefined();
});
