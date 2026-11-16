import { devLogin, fetchMe, fetchProviders, fetchWorlds, guestLogin, logout, saveCharacter } from "./api";
import { loadAssets } from "./assets/load";
import { createSound } from "./audio/sound";
import { browserStore, loadSettings } from "./feel/settings";
import { startGame } from "./game/game";
import { type GameEnd, retryDelay, worthRetrying } from "./net/reconnect";
import type { Appearance } from "./protocol/Appearance";
import type { Character } from "./protocol/Character";
import type { ClassId } from "./protocol/ClassId";
import type { Gender } from "./protocol/Gender";
import type { Me } from "./protocol/Me";
import type { ProviderInfo } from "./protocol/ProviderInfo";
import type { WorldInfo } from "./protocol/WorldInfo";
import { feedbackAvailable, openFeedback, setTag, startTelemetry, track } from "./telemetry";
import { authErrorMessage, authNoticeMessage } from "./ui/messages";
import { padMenu } from "./ui/padMenu";
import { type Preview, createPreview } from "./ui/preview";
import { versionTag } from "./ui/version";
import { isFull, pickWorld, rememberWorld, rememberedWorld, worldLabel } from "./ui/worlds";

// First, so that whatever goes wrong from here on is reported.
startTelemetry();

const CLASSES: ClassId[] = ["Knight", "Barbarian", "Rogue", "Ranger", "Engineer", "Mage", "Druid"];

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const menu = $("menu");
const error = $("error");
const notice = $("notice");
const sections = { signin: $("signin"), create: $("create"), lobby: $("lobby"), reconnecting: $("reconnecting") };
const canvas = $<HTMLCanvasElement>("game");
const nameInput = $<HTMLInputElement>("name");
const classSelect = $<HTMLSelectElement>("class");
const genderSelect = $<HTMLSelectElement>("gender");
const headgear = $<HTMLInputElement>("headgear");
const back = $<HTMLInputElement>("back");
const createForm = $<HTMLFormElement>("create-form");
const cancelCreate = $<HTMLButtonElement>("cancel-create");
const worldPick = $("world-pick");
const worldSelect = $<HTMLSelectElement>("world");
const playButton = $<HTMLButtonElement>("play");

const feedbackButton = $<HTMLButtonElement>("feedback");
feedbackButton.hidden = !feedbackAvailable();
feedbackButton.addEventListener("click", () => openFeedback());
menu.append(versionTag());

const assets = loadAssets();
// The settings the game saves; sound starts with the first click or key press.
const sound = createSound(loadSettings(browserStore(), window.matchMedia("(prefers-reduced-motion: reduce)").matches));
// The lobby's buttons click; the game's menus have sounds of their own.
menu.addEventListener("click", (e) => {
  if ((e.target as Element | null)?.closest("button, a.provider")) sound.play("ui.click");
});
let preview: Preview | null = null;
let current: Me | null = null;
/** Stops the pad from driving the lobby. */
let stopPad = () => {};
/** The worlds the lobby last heard of. */
let worlds: WorldInfo[] = [];
/** Counts up each time the player gives up on coming back, so a pending retry knows to stop. */
let reconnects = 0;
/** Whether this visit has counted its sign-in yet. */
let signInTracked = false;

for (const cls of CLASSES) classSelect.add(new Option(cls, cls));

function show(section: keyof typeof sections): void {
  stopPad();
  stopPad = () => {};
  menu.hidden = false;
  for (const [name, element] of Object.entries(sections)) element.hidden = name !== section;
  if (section !== "create" && preview) {
    preview.dispose();
    preview = null;
  }
}

function fail(err: unknown): void {
  error.textContent = err instanceof Error ? err.message : String(err);
}

/** Runs a UI action, showing whatever goes wrong instead of failing silently. */
async function attempt(action: () => Promise<void>): Promise<void> {
  error.textContent = "";
  notice.textContent = "";
  try {
    await action();
  } catch (err) {
    fail(err);
  }
}

function formAppearance(): Appearance {
  const scheme = createForm.querySelector<HTMLInputElement>('input[name="scheme"]:checked');
  return {
    class: classSelect.value as ClassId,
    color_scheme: Number(scheme?.value ?? 0),
    show_headgear: headgear.checked,
    show_back: back.checked,
  };
}

/** Fills `list` with a link for each OAuth provider and returns the links. */
function providerLinks(list: HTMLElement, providers: ProviderInfo[]): HTMLAnchorElement[] {
  list.replaceChildren();
  for (const provider of providers) {
    if (provider.id === "dev" || provider.id === "guest") continue;
    const link = document.createElement("a");
    link.className = "provider";
    link.href = `/auth/${encodeURIComponent(provider.id)}/login`;
    link.textContent = `Sign in with ${provider.name}`;
    list.append(link);
  }
  return [...list.querySelectorAll("a")];
}

async function showSignIn(): Promise<void> {
  show("signin");
  const providers = await fetchProviders();
  providerLinks($("providers"), providers);
  $("guest").hidden = !providers.some((p) => p.id === "guest");
  $("dev").hidden = !providers.some((p) => p.id === "dev");
  if (providers.length === 0) fail("No sign-in method is configured on this server.");
}

async function showCreate(existing: Character | null): Promise<void> {
  show("create");
  cancelCreate.hidden = existing === null;
  if (existing) {
    nameInput.value = existing.name;
    classSelect.value = existing.appearance.class;
    genderSelect.value = existing.gender;
    headgear.checked = existing.appearance.show_headgear;
    back.checked = existing.appearance.show_back;
    const scheme = createForm.querySelector<HTMLInputElement>(`input[name="scheme"][value="${existing.appearance.color_scheme}"]`);
    if (scheme) scheme.checked = true;
  }
  const loaded = await assets;
  preview = createPreview($<HTMLCanvasElement>("preview"), loaded.characters);
  preview.show(formAppearance());
}

async function showLobby(me: Me): Promise<void> {
  show("lobby");
  const c = me.character!;
  const guest = me.provider === "guest";
  $("who").textContent = guest
    ? `${c.name} the ${c.appearance.class}, playing as a guest.`
    : `${c.name} the ${c.appearance.class}, signed in as ${me.display_name}.`;
  // A guest is offered the sign-in that keeps their character: signing in from this session
  // moves the character onto the account.
  const links = guest ? providerLinks($("keep-providers"), await fetchProviders()) : [];
  $("keep").hidden = links.length === 0;
  stopPad = padMenu([playButton, $("reroll"), $("signout"), ...links]);
  // Without the list the first world is entered, as on a server that runs only one.
  worlds = await fetchWorlds().catch(() => []);
  showWorlds();
}

/** Fills the world picker, offering the last world played or the fullest with room. */
function showWorlds(): void {
  const chosen = pickWorld(worlds, rememberedWorld(browserStore()));
  worldSelect.replaceChildren();
  for (const world of worlds) {
    const option = new Option(worldLabel(world), String(world.id));
    option.disabled = isFull(world);
    worldSelect.add(option);
  }
  if (chosen !== null) worldSelect.value = String(chosen);
  // One world needs no choosing.
  worldPick.hidden = worlds.length <= 1;
  playButton.disabled = worlds.length > 0 && chosen === null;
  if (playButton.disabled) fail("Every world is full. Try again in a little while.");
}

/** The world the player picked; the first when the server runs only one. */
function chosenWorld(): number {
  return worlds.length > 1 ? Number(worldSelect.value) : (worlds[0]?.id ?? 0);
}

async function refresh(): Promise<void> {
  current = await fetchMe();
  if (current && !signInTracked) {
    signInTracked = true;
    track("signed_in", { provider: current.provider, has_character: current.character !== null });
    setTag("provider", current.provider);
  }
  if (current?.character) setTag("class", current.character.appearance.class);
  if (!current) await showSignIn();
  else if (!current.character) await showCreate(null);
  else await showLobby(current);
}

createForm.addEventListener("input", () => preview?.show(formAppearance()));

createForm.addEventListener("submit", (e) => {
  e.preventDefault();
  const old = current?.character;
  if (old && !confirm(`Creating a new character replaces ${old.name}: their level, gold and gear are lost. Continue?`))
    return;
  void attempt(async () => {
    const appearance = formAppearance();
    await saveCharacter({ name: nameInput.value, gender: genderSelect.value as Gender, appearance });
    track("character_created", { class: appearance.class, replaced: old !== undefined && old !== null });
    await refresh();
  });
});

cancelCreate.addEventListener("click", () => void attempt(refresh));

$("dev").addEventListener("submit", (e) => {
  e.preventDefault();
  void attempt(async () => {
    await devLogin($<HTMLInputElement>("dev-name").value);
    await refresh();
  });
});

$("guest-play").addEventListener("click", () =>
  void attempt(async () => {
    await guestLogin();
    await refresh();
  }),
);

$("reroll").addEventListener("click", () => void attempt(() => showCreate(current?.character ?? null)));

$("signout").addEventListener("click", () => {
  const c = current?.character;
  if (
    current?.provider === "guest" &&
    c &&
    !confirm(`You are playing as a guest: signing out loses ${c.name} for good. Sign out anyway?`)
  )
    return;
  void attempt(async () => {
    await logout();
    await refresh();
  });
});

$("play").addEventListener("click", () =>
  void attempt(async () => {
    const world = chosenWorld();
    rememberWorld(browserStore(), world);
    track("enter_world", { world, class: current?.character?.appearance.class ?? "unknown" });
    await play(world, null);
  }),
);

$("reconnect-cancel").addEventListener("click", () => {
  reconnects++;
  void attempt(refresh);
});

/** Back to the menu; the session may have ended, so ask the server again. */
function backToMenu(reason: string): void {
  void attempt(async () => {
    await refresh();
    fail(reason);
  });
}

/**
 * Plays in `world`. When the server restarts the game comes back by itself: `retrying` says when
 * the current run of tries began and how many there have been.
 */
async function play(world: number, retrying: { since: number; tries: number } | null): Promise<void> {
  const loaded = await assets;
  stopPad();
  menu.hidden = true;
  setTag("world", String(world));
  startGame(canvas, loaded, sound, world, (end: GameEnd) => {
    track("game_end", { joined: end.joined, rejected: end.rejected, restart: end.restart });
    if (!worthRetrying(end, retrying !== null)) backToMenu(end.reason);
    // A game that got in and later restarts again starts a new run of tries.
    else if (retrying && !end.joined) void reconnect(world, retrying.since, retrying.tries + 1);
    else void reconnect(world, Date.now(), 0);
  });
}

/** Waits, then tries to enter `world` again, showing that it is on its way back. */
async function reconnect(world: number, since: number, tries: number): Promise<void> {
  const wait = retryDelay(tries, since, Date.now());
  if (wait === null) return backToMenu("The server did not come back in time. Try again in a moment.");
  const run = reconnects;
  show("reconnecting");
  $("reconnect-detail").textContent =
    tries === 0 ? "The server is restarting. You'll be back in a moment." : "Still waiting for the server\u2026";
  stopPad = padMenu([$("reconnect-cancel")]);
  await new Promise((resolve) => setTimeout(resolve, wait));
  if (run !== reconnects) return;
  // Asking who is signed in tells a server still down from one that is up again.
  let me: Me | null;
  try {
    me = await fetchMe();
  } catch {
    return reconnect(world, since, tries + 1);
  }
  if (run !== reconnects) return;
  // A server without a database forgets sessions and characters as it restarts.
  if (!me?.character) return backToMenu("The server restarted. Sign in and enter the world again.");
  await play(world, { since, tries });
}

const params = new URLSearchParams(location.search);
const authError = authErrorMessage(params.get("auth_error"));
const authNotice = authNoticeMessage(params.get("auth_notice"));
if (params.has("auth_error") || params.has("auth_notice")) history.replaceState(null, "", location.pathname);
void attempt(async () => {
  await refresh();
  if (authError) fail(authError);
  notice.textContent = authNotice;
});
