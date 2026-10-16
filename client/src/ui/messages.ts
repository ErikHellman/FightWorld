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

const AUTH_NOTICES: Record<string, string> = {
  linked: "Your character is now saved to your account for good.",
  existing: "You already had an account there, so you are signed in to it. The guest character stays behind.",
};

/** The message for the `auth_notice` query parameter the server redirects with; unknown codes say nothing. */
export function authNoticeMessage(code: string | null): string {
  return code && Object.hasOwn(AUTH_NOTICES, code) ? AUTH_NOTICES[code] : "";
}
