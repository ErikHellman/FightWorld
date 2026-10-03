const AUTH_ERRORS: Record<string, string> = {
  denied: "Sign-in was cancelled.",
  state: "That sign-in attempt expired. Please try again.",
  provider: "The sign-in provider did not confirm who you are. Please try again.",
  server: "The server could not sign you in. Please try again in a moment.",
};

/** The message for the `auth_error` query parameter the server redirects with. */
export function authErrorMessage(code: string | null): string {
  if (!code) return "";
  return AUTH_ERRORS[code] ?? "Sign-in did not work. Please try again.";
}
