import { describe, expect, it } from "vitest";
import { authErrorMessage } from "./messages";

describe("authErrorMessage", () => {
  it("is empty when there is no error", () => {
    expect(authErrorMessage(null)).toBe("");
    expect(authErrorMessage("")).toBe("");
  });

  it("explains each known error", () => {
    expect(authErrorMessage("denied")).toMatch(/cancelled/i);
    expect(authErrorMessage("state")).toMatch(/try again/i);
    expect(authErrorMessage("provider")).toMatch(/provider/i);
    expect(authErrorMessage("server")).toMatch(/server/i);
  });

  it("never echoes an unknown code back to the page", () => {
    const message = authErrorMessage("<img src=x onerror=alert(1)>");
    expect(message).not.toContain("<");
    expect(message.length).toBeGreaterThan(0);
  });
});
