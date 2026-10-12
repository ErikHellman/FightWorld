import type { Character } from "./protocol/Character";
import type { Me } from "./protocol/Me";
import type { ProviderInfo } from "./protocol/ProviderInfo";
import type { WorldInfo } from "./protocol/WorldInfo";

/** The server's `{ "error": "…" }` sentence, or a generic one. */
async function errorOf(response: Response): Promise<Error> {
  try {
    const body: unknown = await response.json();
    if (body && typeof body === "object" && "error" in body && typeof body.error === "string") {
      return new Error(body.error);
    }
  } catch {
    // Not JSON; fall through.
  }
  return new Error(`The server refused the request (${response.status}).`);
}

/** The signed-in account, or null when nobody is signed in. */
export async function fetchMe(): Promise<Me | null> {
  const response = await fetch("/api/me");
  if (response.status === 401) return null;
  if (!response.ok) throw await errorOf(response);
  return (await response.json()) as Me;
}

export async function fetchProviders(): Promise<ProviderInfo[]> {
  const response = await fetch("/auth/providers");
  if (!response.ok) throw await errorOf(response);
  return (await response.json()) as ProviderInfo[];
}

/** The server's worlds and how full each is. */
export async function fetchWorlds(): Promise<WorldInfo[]> {
  const response = await fetch("/api/worlds");
  if (!response.ok) throw await errorOf(response);
  return (await response.json()) as WorldInfo[];
}

async function send(method: string, url: string, body?: unknown): Promise<void> {
  const response = await fetch(url, {
    method,
    headers: body === undefined ? undefined : { "content-type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  if (!response.ok) throw await errorOf(response);
}

export const devLogin = (name: string) => send("POST", "/auth/dev", { name });
export const guestLogin = () => send("POST", "/auth/guest");
export const saveCharacter = (character: Character) => send("PUT", "/api/character", character);
export const logout = () => send("POST", "/auth/logout");
