import { describe, expect, test } from "vitest";
import { changedPeople, NO_PEOPLE, peopleToSend, peopleValues } from "./people.ts";

describe("the people that a field can name", () => {
  const sales = { among_team: "sales", opens_record: true, tells_history: true };

  test("only make sense where people are", () => {
    expect(peopleToSend("user", sales)).toEqual({ ...sales, tells_history: false });
    expect(peopleToSend("team", sales)).toEqual({ among_team: null, opens_record: true, tells_history: false });
    expect(peopleToSend("accounts", sales)).toEqual({ among_team: null, opens_record: false, tells_history: true });
  });

  test("whoever opens the records says again that they know", () => {
    expect(changedPeople("opens_record", true)).toEqual({ opens_record: true, opens_known: undefined });
    expect(changedPeople("opens_record.known", true)).toEqual({ opens_known: true });
    expect(peopleValues(NO_PEOPLE)).toMatchObject({ "opens_record.known": false });
  });

  test("whether the history is told is one more answer", () => {
    expect(changedPeople("tells_history", true)).toEqual({ tells_history: true });
    expect(peopleToSend("", sales).tells_history).toBe(false);
  });

  test("no team is the whole company", () => {
    expect(changedPeople("among_team", "")).toEqual({ among_team: null });
    expect(changedPeople("required", true)).toBeNull();
  });
});
