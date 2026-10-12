import { describe, expect, it } from "vitest";
import { authErrorMessage, authNoticeMessage } from "./messages";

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

describe("authNoticeMessage", () => {
  it("explains what happened to a guest who signed in", () => {
    expect(authNoticeMessage("linked")).toMatch(/saved/i);
    expect(authNoticeMessage("existing")).toMatch(/guest character/i);
  });

  it("says nothing for a missing or unknown code", () => {
    expect(authNoticeMessage(null)).toBe("");
    expect(authNoticeMessage("<b>hi</b>")).toBe("");
    expect(authNoticeMessage("toString")).toBe("");
  });
});
