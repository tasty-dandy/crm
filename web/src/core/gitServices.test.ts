import { expect, test } from "vitest";
import { gitServiceOf } from "./gitServices.ts";

const pageOf = (address: string) => gitServiceOf(address, "Norélia")?.keyPage;

test("a known git service has a page to make a key", () => {
  expect(pageOf(" https://github.com/tasty-dandy/Norelia.git ")).toBe(
    "https://github.com/settings/personal-access-tokens/new?name=CRM+Nor%C3%A9lia&target_name=tasty-dandy&expires_in=365&contents=write",
  );
  expect(pageOf("https://gitlab.example.com/a/b/c")).toBe(
    "https://gitlab.example.com/-/user_settings/personal_access_tokens?name=CRM+Nor%C3%A9lia&scopes=write_repository",
  );
  expect(pageOf("https://codeberg.org/a/b")).toBe("https://codeberg.org/user/settings/applications");
});

test("nothing is offered for the others, or before the address is complete", () => {
  for (const address of [
    "",
    "https://github.com",
    "https://github.com/tasty-dandy",
    "http://github.com/a/b",
    "https://github.com.example.com/a/b",
    "https://git.example.com/a/b",
  ]) {
    expect(gitServiceOf(address, "Norélia")).toBeNull();
  }
});
