import { expect, it } from "vitest";
import { firstOnly } from "./firstOnly";

it("passes on only the first call, so a rejection reason is not replaced by the close that follows", () => {
  const seen: string[] = [];
  const report = firstOnly((reason: string) => seen.push(reason));
  report("sign-in required");
  report("Disconnected from the server.");
  expect(seen).toEqual(["sign-in required"]);
});
