import type { Assets } from "../assets/load";
import { Ambience } from "../audio/ambience";
import { CombatSound, LATE_SECONDS } from "../audio/combat";
import { BIG_STEP_RATE, BIG_STEP_SECONDS, Footsteps, STEP_RANGE, STEP_SECONDS, type SurfaceMap, stepSound } from "../audio/footsteps";
import { drank, inventorySounds } from "../audio/interface";
import type { Sound } from "../audio/sound";
import { Connection } from "../net/connection";
import { type GameEnd, RESTART_CLOSE_CODE } from "../net/reconnect";
import type { DayLengths } from "../protocol/DayLengths";
import type { EntityInfo } from "../protocol/EntityInfo";
import type { Event } from "../protocol/Event";
import type { InventoryView } from "../protocol/InventoryView";
import type { MonsterKind } from "../protocol/MonsterKind";
import type { ItemInfo } from "../protocol/ItemInfo";
import type { ServerMsg } from "../protocol/ServerMsg";
import type { SelfState } from "../protocol/SelfState";
import type { SkillInfo } from "../protocol/SkillInfo";
import type { CryptData } from "../protocol/CryptData";
import type { TavernData } from "../protocol/TavernData";
import { burstShake, hitFeedback, healNumber, strongestShake, type DamageEvent } from "../feel/hits";
import { browserStore, loadSettings, saveSettings, type Settings } from "../feel/settings";
import { Shake } from "../feel/shake";
import { MONSTER_SOUNDS } from "../feel/sounds";
import { MusicDirector } from "../music/director";
import { Drops } from "../render/drops";
import { dodgeClip } from "../render/clips";
import { Effects } from "../render/effects";
import { CombatFx, type Stage } from "../render/fx/combat";
import { FxKit } from "../render/fx/kit";
import { StatusFx } from "../render/fx/statusFx";
import type { EntityView, Held } from "../render/entityView";
import { fpsText, pickQuality } from "../render/graphics";
import { type GameScene, createScene } from "../render/scene";
import { skyAt } from "../render/sky";
import { feedbackAvailable, openFeedback, setRedraw } from "../telemetry";
import { keyLabel, label, setKeys } from "../ui/bindings";
import { createChat } from "../ui/chat";
import { createTouchControls } from "../ui/touchControls";
import { clockText } from "../ui/clock";
import { type Hud, createHud } from "../ui/hud";
import { createInventoryPanel } from "../ui/inventory";
import { createItemIcons } from "../ui/itemIcons";
import { createLeaderboard } from "../ui/leaderboard";
import { type Dot, type Minimap, createMinimap } from "../ui/minimap";
import { Overlay } from "../ui/overlay";
import { createSettingsPanel } from "../ui/settings";
import { createShopPanel } from "../ui/shop";
import { createStatsOverlay } from "../ui/stats";
import { FLAG, plateName, statusLabel } from "../ui/status";
import { createWorldLog } from "../ui/worldLog";
import { cryptRoom } from "../world/crypt";
import { arrivalYaw, inRoom } from "../world/tavern";
import { firstOnly } from "./firstOnly";
import { FrameStats, statsText, statsWanted } from "./frameStats";
import type { Device } from "./gamepad";
import { DayClock } from "./dayClock";
import { consumeSteps } from "./fixedStep";
import { Input } from "./input";
import { SnapshotBuffer } from "./interpolation";
import { forward, nextAim } from "./orbit";
import { ActionPredictor, type SelfView, blowAt, slotOf } from "./actions";
import { EventDelay, playsNow } from "./eventDelay";
import { mayFight, shelterNotice } from "./pvp";
import type { PvpRules } from "../protocol/PvpRules";
import { BlockList, localCommand } from "../ui/blockList";
import { createPartyPanel } from "../ui/partyPanel";
import { TALENT_LEVELS, createTalentPanel } from "../ui/talents";
import { championNotice } from "../ui/champion";
import { FIRST_STEPS_UNTIL_LEVEL, FirstSteps, type StepId, createFirstStepsPanel, gained } from "../ui/firstSteps";
import { type MoveEnv, type Press, Predictor, SLOT_DODGE, type Vec2, moveDef, moveEnvFromWorld } from "./prediction";

const INTERP_DELAY_MS = 100;
const MAX_STEPS_PER_FRAME = 5;
/** Seconds within which hits of one server batch, split by the event delay, still shake the camera once. */
const BATCH_SHAKE_WINDOW = (INTERP_DELAY_MS + 50) / 1000;
const FLAG_DEAD = FLAG.dead;
/** Where nameplates and damage numbers sit above the ground. */
const PLATE_HEIGHT = 3.3;
const DAMAGE_HEIGHT = 2.4;
/** Seconds the rain takes to set in or to clear. */
const RAIN_FADE_SECONDS = 8;

interface Entity {
  info: EntityInfo;
  view: EntityView;
  buffer: SnapshotBuffer;
  hp: number;
  flags: number;
  /** The last snapshot this entity appeared in; players in stealth drop out of ours. */
  seen: number;
  x: number;
  z: number;
}

/** Plays in the server's world `worldId` until the game ends, then says how through `onEnded`. */
export function startGame(
  canvas: HTMLCanvasElement,
  assets: Assets,
  sound: Sound,
  worldId: number,
  onEnded: (end: GameEnd) => void,
): void {
  const hudRoot = document.getElementById("hud") as HTMLElement;
  const input = new Input(canvas);
  // The Play click may still count as a gesture; if not, the hint asks for a click. A touch screen has no mouse to take.
  if (input.device === "keyboard") input.capture();
  const overlay = new Overlay(hudRoot);
  let hud: Hud | null = null;
  const conn = new Connection(worldId);
  /** Whether the server has welcomed us; a connection that fails before then never got in. */
  let joined = false;
  const icons = createItemIcons(assets.props);
  const panel = createInventoryPanel(hudRoot, (msg) => conn.send(msg), icons);
  const shop = createShopPanel(hudRoot, (msg) => conn.send(msg), icons);
  const chat = createChat(
    hudRoot,
    (text) => {
      const answer = localCommand(text, blocks, entities.get(myId)?.info.name ?? null);
      if (answer) for (const line of answer) chat.notice(line);
      else conn.send({ type: "Chat", text });
    },
    () => {
      if (stopped) return;
      input.typing = false;
      // Back to the fight, unless a menu was open underneath.
      if (!panel.open && !shop.open && input.device === "keyboard") input.capture();
    },
  );
  const board = createLeaderboard(hudRoot, () => entities.get(myId)?.info.name ?? null);
  let minimap: Minimap | null = null;
  const log = createWorldLog(hudRoot);
  const store = browserStore();
  const blocks = new BlockList(store);
  /** Who may fight whom among players; told in Welcome. */
  let pvp: PvpRules = { min_level: 1, max_gap: Number.MAX_SAFE_INTEGER };
  /** The newcomer's checklist, for characters still learning. */
  let firstSteps: ReturnType<typeof createFirstStepsPanel> | null = null;
  const takeStep = (id: StepId) => firstSteps?.take(id);
  /** The viewer's party: its leader first. Empty when there is none. */
  let party: number[] = [];
  /** The champion abroad, where it was last seen. */
  let champion: { id: number; x: number; z: number } | null = null;
  const partyPanel = createPartyPanel(hudRoot);
  const talentPanel = createTalentPanel(hudRoot, (tier, talent) => conn.send({ type: "ChooseTalent", tier, talent }));
  /** Marks the players the viewer cannot fight at their levels, and the party's members. */
  const markSheltered = () => {
    const mine = entities.get(myId)?.info.level;
    if (mine === undefined) return;
    for (const [id, entity] of entities) {
      if (id === myId || entity.info.body.type !== "Player") continue;
      const ally = party.includes(id);
      overlay.setAlly(id, ally);
      overlay.setSheltered(id, !ally && !mayFight(pvp, mine, entity.info.level));
    }
  };
  /** Party members' names and health, as far as this client can see them. */
  const partyRows = () =>
    party.map((id, i) => {
      const entity = entities.get(id);
      const seen = entity !== undefined && (id === myId || entity.seen === snapshots);
      return { name: entity?.info.name ?? "?", hp: seen && entity ? entity.hp / Math.max(1, entity.info.max_hp) : null, leader: i === 0 };
    });
  let settings: Settings = loadSettings(
    store,
    window.matchMedia("(prefers-reduced-motion: reduce)").matches,
    pickQuality(window.devicePixelRatio, navigator.hardwareConcurrency),
  );
  setKeys(settings.keys);
  input.keys = settings.keys;
  /** The settings make way, so the screenshot shows the game; the cursor stays free for the dialog. */
  function sendFeedback(): void {
    settingsPanel.close();
    openFeedback();
  }
  const settingsPanel = createSettingsPanel(hudRoot, settings, (next) => {
    const ticked =
      next.shake !== settings.shake ||
      next.allNumbers !== settings.allNumbers ||
      next.muteHidden !== settings.muteHidden ||
      next.showFps !== settings.showFps;
    const rebound = JSON.stringify(next.keys) !== JSON.stringify(settings.keys);
    settings = next;
    saveSettings(store, next);
    sound.apply(next);
    if (ticked) sound.play("ui.toggle");
    world?.setQuality(next.quality);
    if (rebound) {
      setKeys(next.keys);
      input.keys = next.keys;
      // Every hint names the keys anew.
      input.onDeviceChange(input.device);
      firstSteps?.refresh();
    }
  }, feedbackAvailable() ? sendFeedback : undefined);
  const touch = createTouchControls(
    hudRoot,
    (button, down) => input.touchButton(button, down),
    (command) => input.onCommand(command),
  );
  const settingsButton = document.createElement("button");
  settingsButton.className = "hud-settings";
  hudRoot.append(settingsButton);
  /** The button and the panel name the key or pad button of the device last used. */
  const nameSettings = (device: Device) => {
    settingsButton.textContent = `Settings (${label("Settings", device)})`;
    settingsPanel.setDevice(device);
  };
  nameSettings(input.device);
  // `?stats` in the address: frame times and draw counts in a corner, and from the console.
  const frameStats = statsWanted(location.search) ? new FrameStats() : null;
  const statsOverlay = frameStats ? createStatsOverlay(hudRoot) : null;
  let statsShownAt = 0;
  /** The frame rate in a corner, when the settings ask for it. */
  const fpsStats = new FrameStats(1000);
  const fpsReadout = document.createElement("div");
  fpsReadout.className = "hud-fps";
  fpsReadout.hidden = true;
  hudRoot.append(fpsReadout);
  let fpsShownAt = 0;
  if (frameStats) {
    (window as unknown as { fightworldStats?: () => unknown }).fightworldStats = () => ({
      ...frameStats.read(),
      ...world?.drawStats(),
    });
  }
  let stopped = false;
  // The server closes the socket right after a rejection; keep the first reason.
  // Tear everything down so a later login starts from a clean canvas.
  const end = firstOnly((how: Omit<GameEnd, "joined">) => {
    stopped = true;
    stopRedraw();
    input.dispose();
    overlay.dispose();
    hud?.dispose();
    panel.dispose();
    shop.dispose();
    settingsPanel.dispose();
    settingsButton.remove();
    touch.dispose();
    statsOverlay?.dispose();
    fpsReadout.remove();
    chat.dispose();
    firstSteps?.dispose();
    partyPanel.dispose();
    talentPanel.dispose();
    board.dispose();
    minimap?.dispose();
    icons.dispose();
    log.dispose();
    ambience?.stop();
    sound.music.stop();
    drops?.dispose();
    world?.dispose();
    onEnded({ ...how, joined });
  });
  let world: GameScene | null = null;
  // The feedback screenshot draws the world once more, so the picture has it in.
  const stopRedraw = setRedraw(() => world?.render(performance.now() / 1000));
  let tavern: TavernData | null = null;
  let crypt: CryptData | null = null;
  let day: DayLengths | null = null;
  let dayClock: DayClock | null = null;
  /** What the server last said of the sky; it may speak before the world has arrived. */
  let sky = { seconds: 0, raining: false, heardAt: performance.now() };
  /** How hard it rains on screen, easing toward what the server says. */
  let rain = 0;
  let effects: Effects | null = null;
  let fx: FxKit | null = null;
  let combat: CombatFx | null = null;
  let statuses: StatusFx | null = null;
  /** Birds, crickets, rain, and the tavern's murmur and fire. */
  let ambience: Ambience | null = null;
  let combatSound: CombatSound | null = null;
  /** What the music follows: the area, the situation, the sky. */
  let music: MusicDirector | null = null;
  const steps = new Footsteps();
  /** What the ground is made of, once the world has arrived. */
  let surfaces: SurfaceMap | null = null;
  /** The fighters as drawn, for the effects that follow them. */
  const stage: Stage = {
    get me() {
      return myId;
    },
    actor: (id) => entities.get(id),
    ids: () => entities.keys(),
    truth: (id) => {
      const entity = entities.get(id);
      if (!entity?.view.object.visible) return null;
      if (id !== myId) return { x: entity.x, z: entity.z };
      return selfTruth.sample(performance.now() - INTERP_DELAY_MS);
    },
  };
  const shake = new Shake();
  let drops: Drops | null = null;
  let env: MoveEnv | null = null;
  let myId = 0;
  let dt = 0.05;
  let speed = 0;
  let kit: SkillInfo[] = [];
  let maxResource = 100;
  let items: ItemInfo[] = [];
  let inventory: InventoryView | null = null;
  let lastLevel = 0;
  /** The player died: the next bags the server sends are what dying cost, not anything they did. */
  let lossesDue = false;
  let lastXp = 0;
  let predictor: Predictor | null = null;
  let actions: ActionPredictor | null = null;
  /** The player's own state from the latest snapshot, and when it arrived. */
  let you: SelfState | null = null;
  let youAt = 0;
  /** Our own snapshots, to sample the path the server moved us along. */
  const selfTruth = new SnapshotBuffer();
  /** Projectiles of predicted moves, waiting for their wind-up to end. */
  let launches: { at: number; seq: number; slot: number; facing: number }[] = [];
  /** Events about other fighters, held until their interpolated bodies get there. */
  const delayed = new EventDelay(INTERP_DELAY_MS);
  /** Ids of the player's own projectiles in flight, so their ends play at once too. */
  const myShots = new Set<number>();
  let snapshots = 0;
  const entities = new Map<number, Entity>();

  /** The models a player's info says it holds. */
  const heldFor = (info: EntityInfo): Held => ({
    weapon: info.weapon === null ? undefined : items[info.weapon]?.model,
    offhand: info.offhand === null ? undefined : items[info.offhand]?.model,
  });

  /** The kind of monster `id` is; null for a player or someone gone. */
  const kindOf = (id: number): MonsterKind | null => {
    const body = entities.get(id)?.info.body;
    return body?.type === "Monster" ? body.kind : null;
  };

  /** Our own class, once our character has spawned. */
  const myClass = () => {
    const body = entities.get(myId)?.info.body;
    return body?.type === "Player" ? body.appearance.class : null;
  };
  /** The panel needs both the bags and our class; whichever arrives last draws it. */
  const renderPanel = () => {
    const cls = myClass();
    if (inventory && cls) {
      panel.render(inventory, items, cls);
      shop.render(inventory, items, cls);
    }
  };
  const renderTalents = () => {
    const level = entities.get(myId)?.info.level ?? 1;
    const inTavern = tavern !== null && inRoom(tavern, here.x, here.z);
    talentPanel.render(level, inventory?.talents ?? [], inTavern);
  };

  /** The bars and skill bar, counting moves the server has not reported yet. */
  const showSelf = (now: number) => {
    const me = entities.get(myId);
    if (!hud || !me || !you || !actions) return;
    // One entry per slot of `you.cooldowns`, so the tuple type holds.
    const cooldowns = actions.cooldowns(you, (now - youAt) / 1000, now) as SelfState["cooldowns"];
    hud.update(me.hp, me.info.max_hp, { ...you, cooldowns });
  };

  /** What the client knows of its own character for deciding a press; null before the first snapshot. */
  const selfView = (now: number, at: Vec2): SelfView | null => {
    const me = entities.get(myId);
    if (!you || !me) return null;
    return { you, flags: me.flags, age: (now - youAt) / 1000, inRoom: tavern !== null && inRoom(tavern, at.x, at.z) };
  };

  /** A predicted move starts: clip, skill bar and, after the wind-up, its projectiles. */
  const beginOwn = (press: Press, now: number, facing: number) => {
    const skill = kit[press.slot];
    const me = entities.get(myId);
    if (!skill || !actions || !me) return;
    actions.started(press, now);
    // A roll plays the clip for its direction: where the player heads, or ahead when standing still.
    const heading = press.moveX !== 0 || press.moveZ !== 0;
    const clip =
      press.slot === SLOT_DODGE
        ? dodgeClip(heading ? press.moveX : Math.sin(facing), heading ? press.moveZ : Math.cos(facing), facing)
        : undefined;
    me.view.playAction(skill.anim, blowAt(skill), skill.lock, clip);
    const cls = myClass();
    if (cls) {
      const ref = { type: "Class", class: cls, slot: press.slot } as const;
      combat?.action(myId, ref, skill.windup, skill.area, facing, now / 1000);
      combatSound?.action(myId, ref, skill.windup, now / 1000);
    }
    if (skill.volley) launches.push({ at: now + skill.windup * 1000, seq: press.seq, slot: press.slot, facing });
    showSelf(now);
  };

  /** How close to the innkeeper the shop can be opened. */
  const SHOP_RANGE = 4;
  const nearInnkeeper = (x: number, z: number) =>
    tavern !== null && inRoom(tavern, x, z) && Math.hypot(x - tavern.innkeeper_x, z - tavern.innkeeper_z) <= SHOP_RANGE;
  // Where we were drawn last frame.
  let here = { x: 0, z: 0 };

  /** Close the bags and the shop; with the mouse, the game takes it back. */
  const closeMenus = () => {
    if (panel.open || shop.open || settingsPanel.open || talentPanel.open) sound.play("ui.close");
    panel.close();
    shop.close();
    settingsPanel.close();
    talentPanel.close();
    input.menuOpen = false;
    if (input.device === "keyboard") input.capture();
  };
  /** Open the bags or the shop in place of the other; menus need the cursor, or the pad's buttons. */
  const openMenu = (menu: { toggle(): boolean }) => {
    panel.close();
    shop.close();
    settingsPanel.close();
    talentPanel.close();
    menu.toggle();
    sound.play("ui.open");
    input.menuOpen = true;
    input.release();
  };
  // Clicking the world leaves the bags and the shop.
  input.onCaptureClick = () => {
    chat.close();
    panel.close();
    shop.close();
    settingsPanel.close();
    talentPanel.close();
    input.menuOpen = false;
  };
  input.onCommand = (command) => {
    if (command === "PickUp") {
      if (!nearInnkeeper(here.x, here.z)) conn.send({ type: "PickUp" });
      else if (shop.open) closeMenus();
      else openMenu(shop);
    } else if (command === "Inventory") {
      if (panel.open) closeMenus();
      else openMenu(panel);
    } else if (command === "Leaderboard") board.toggle();
    else if (command === "Minimap") minimap?.cycle();
    else if (command === "Chat") {
      input.typing = true;
      input.release();
      chat.open();
    } else if (command === "HealthPotion") conn.send({ type: "UsePotion", kind: "Health" });
    else if (command === "ResourcePotion") conn.send({ type: "UsePotion", kind: "Resource" });
    else if (command === "WorldLog") log.toggle();
    else if (command === "Talents") {
      if (talentPanel.open) closeMenus();
      else {
        renderTalents();
        openMenu(talentPanel);
      }
    }
    else if (command === "Settings") {
      if (settingsPanel.open) closeMenus();
      else openMenu(settingsPanel);
    }
  };
  settingsButton.addEventListener("click", () => (settingsPanel.open ? closeMenus() : openMenu(settingsPanel)));
  input.onMenu = (command) => {
    if (command === "Close") closeMenus();
    else if (panel.open) {
      if (command === "Use") panel.use();
      else if (command === "Drop") panel.drop();
      else panel.navigate(command);
    } else if (shop.open) {
      if (command === "Use") shop.use();
      else if (command !== "Drop") shop.navigate(command);
    } else if (settingsPanel.open) {
      if (command === "Use") settingsPanel.use();
      else if (command !== "Drop") settingsPanel.navigate(command);
    }
  };
  /** A touch screen gets its stick and buttons; the HUD lays itself out for thumbs. */
  const showTouch = (device: Device) => {
    hudRoot.classList.toggle("touch", device === "touch");
    touch.setActive(device === "touch");
  };
  showTouch(input.device);
  input.onDeviceChange = (device) => {
    showTouch(device);
    nameSettings(device);
    hud?.setDevice(device);
    panel.setDevice(device);
    shop.setDevice(device);
    log.setDevice(device);
  };
  panel.setDevice(input.device);
  shop.setDevice(input.device);
  log.setDevice(input.device);

  /** Flash, flinch, hit-stop and number for one hit, returning its camera shake; anyone this client cannot see is skipped. */
  const showHit = (event: DamageEvent): number => {
    if (!world) return 0;
    const feel = hitFeedback(event, myId, settings);
    const target = entities.get(event.target);
    target?.view.flash(feel.flash);
    target?.view.react(feel.react);
    if (feel.freeze) for (const id of feel.freeze.ids) entities.get(id)?.view.freeze(feel.freeze.seconds);
    if (feel.number) {
      const at = target ? { x: target.x, z: target.z } : { x: event.x, z: event.z };
      overlay.number(feel.number, world.toScreen(at.x, world.heightAt(at.x, at.z) + DAMAGE_HEIGHT, at.z));
    }
    return feel.shake;
  };

  /** Camera shake asked for by the hits of the event batch being handled. */
  let batchShakes: number[] = [];

  const handleEvent = (event: Event) => {
    switch (event.type) {
      case "Action":
        // A move we predicted is already playing.
        if (event.id === myId && event.skill.type === "Class" && actions?.heard(event.skill.slot)) break;
        const actor = entities.get(event.id);
        const roll = event.skill.type === "Class" && event.skill.slot === SLOT_DODGE;
        const clip = roll && actor ? dodgeClip(event.dir_x, event.dir_z, actor.view.object.rotation.y) : undefined;
        actor?.view.playAction(event.anim, event.windup, event.lock, clip);
        combat?.action(event.id, event.skill, event.windup, event.area, Math.atan2(event.dir_x, event.dir_z), performance.now() / 1000);
        combatSound?.action(event.id, event.skill, event.windup, performance.now() / 1000);
        break;
      case "Damage":
        batchShakes.push(showHit(event));
        combat?.hit(event);
        combatSound?.hit(event);
        music?.hit(event, myId, here, performance.now() / 1000);
        break;
      case "Burst": {
        const me = entities.get(myId);
        const distance = me ? Math.hypot(event.x - me.x, event.z - me.z) : Number.POSITIVE_INFINITY;
        batchShakes.push(burstShake(event, settings, distance));
        combat?.burst(event);
        combatSound?.burst(event);
        break;
      }
      case "Healed":
        if (world) {
          const n = healNumber(event, myId, settings);
          const healed = entities.get(event.target);
          const at = healed ? { x: healed.x, z: healed.z } : { x: event.x, z: event.z };
          if (n) overlay.number(n, world.toScreen(at.x, world.heightAt(at.x, at.z) + DAMAGE_HEIGHT, at.z));
        }
        combat?.healed(event);
        break;
      case "LevelUp": {
        const entity = entities.get(event.id);
        if (entity && world) {
          combat?.levelUp(event.id);
          // The player's own level-up is the music's fanfare, unless the music is off.
          if (event.id === myId && settings.volume.music > 0) sound.music.stinger("levelUp");
          else combatSound?.levelUp(event.id);
          const at = world.toScreen(entity.x, world.heightAt(entity.x, entity.z) + PLATE_HEIGHT + 0.6, entity.z);
          overlay.float(`Level ${event.level}!`, at, "level-up");
        }
        break;
      }
      case "Champion": {
        const known = champion?.id === event.id;
        champion = { id: event.id, x: event.x, z: event.z };
        // A joiner hears of one already abroad, and is told where it is too.
        if (!known) chat.notice(championNotice(entities.get(event.id)?.info.name ?? "A champion", event.x, event.z));
        break;
      }
      case "Dropped":
      case "DropGone":
        drops?.handle(event);
        break;
      case "Died":
        if (champion?.id === event.id) {
          champion = null;
          chat.notice("The champion has fallen.");
        }
        // Snapshots carry the dead flag, and the world log tells who fell to whom; this is only the sound.
        combatSound?.died(event.id, kindOf(event.id));
        if (event.id === myId) lossesDue = true;
        if (event.killer === myId && kindOf(event.id)) takeStep("slay");
        break;
      case "Respawned":
        // The snapshot that shows them alive again plays the rising.
        break;
      case "Aggro": {
        const kind = kindOf(event.id);
        if (kind) combatSound?.aggro(event.id, kind);
        break;
      }
      default:
        effects?.handle(event, myId);
        combatSound?.projectile(event);
    }
  };

  /**
   * Handles events that play together, with one camera shake for the strongest hit among them. A
   * `late` batch (held back while the tab was hidden) is shown but not heard.
   */
  const handleBatch = (events: Event[], late = false) => {
    batchShakes = [];
    combatSound?.hush(late);
    for (const event of events) handleEvent(event);
    combatSound?.hush(false);
    shake.addBatch(strongestShake(batchShakes), performance.now() / 1000, BATCH_SHAKE_WINDOW);
  };

  conn.onMessage = (msg: ServerMsg) => {
    switch (msg.type) {
      case "Welcome":
        joined = true;
        myId = msg.your_id;
        dt = 1 / msg.tick_rate;
        speed = msg.player_speed;
        kit = msg.kit;
        actions = new ActionPredictor(msg.kit);
        maxResource = msg.max_resource;
        items = msg.items;
        pvp = msg.pvp;
        break;
      case "World":
        env = moveEnvFromWorld(msg.world);
        world = createScene(canvas, msg.world, assets.props, assets.npc("Innkeeper"), settings.quality);
        tavern = msg.world.tavern;
        crypt = msg.world.crypt;
        surfaces = msg.world;
        day = msg.world.day;
        dayClock = new DayClock(day.dawn + day.day + day.dusk + day.night);
        dayClock.sync(sky.seconds, sky.heardAt);
        rain = sky.raining ? 1 : 0;
        fx = new FxKit(world.scene, world.heightAt);
        effects = new Effects(fx, world.scene, world.heightAt, assets.props);
        combat = new CombatFx(fx, stage);
        statuses = new StatusFx(fx);
        ambience = new Ambience((id) => sound.bed(id));
        combatSound = new CombatSound(sound, stage);
        // Only fighters in the latest snapshot count: the rest stand where they were last seen, or at the origin.
        music = new MusicDirector(sound.music, msg.world, (id) => id === myId || entities.get(id)?.view.object.visible === true);
        drops = new Drops(world.scene, world.heightAt, assets.props, () => items);
        hud = createHud(hudRoot, kit, maxResource);
        minimap = createMinimap(hudRoot, msg.world);
        hud.setDevice(input.device);
        break;
      case "Sky":
        sky = { seconds: msg.seconds, raining: msg.raining, heardAt: performance.now() };
        dayClock?.sync(sky.seconds, sky.heardAt);
        break;
      case "Notice":
        chat.notice(msg.text);
        break;
      case "Party":
        party = msg.members;
        markSheltered();
        partyPanel.render(partyRows());
        break;
      case "PartyChat":
        if (blocks.has(msg.from)) break;
        chat.add(msg.from, msg.text, true);
        if (msg.from !== entities.get(myId)?.info.name) sound.play("ui.chat");
        break;
      case "Chat":
        if (blocks.has(msg.from)) break;
        chat.add(msg.from, msg.text);
        if (msg.from !== entities.get(myId)?.info.name) sound.play("ui.chat");
        break;
      case "Leaderboard":
        board.render(msg.entries);
        break;
      case "Rejected":
        end({ reason: msg.reason, rejected: true, restart: false });
        break;
      case "Spawned": {
        if (!world) break;
        const { info } = msg;
        const view =
          info.body.type === "Player" ? assets.characters(info.body.appearance, heldFor(info)) : assets.monsters(info.body.kind);
        world.scene.add(view.object);
        overlay.plate(info.id, plateName(info.name, info.level), info.body.type === "Monster");
        entities.set(info.id, {
          info,
          view,
          buffer: new SnapshotBuffer(),
          hp: info.max_hp,
          flags: 0,
          seen: snapshots,
          x: 0,
          z: 0,
        });
        if (info.id === myId) {
          renderPanel();
          const told = shelterNotice(pvp, info.level, null);
          if (told) chat.notice(told);
          if (!firstSteps && info.level < FIRST_STEPS_UNTIL_LEVEL) {
            firstSteps = createFirstStepsPanel(hudRoot, new FirstSteps(store, info.name));
          }
        }
        markSheltered();
        break;
      }
      case "Changed": {
        const entity = entities.get(msg.info.id);
        if (!entity || !world) break;
        const before = heldFor(entity.info);
        const levelBefore = entity.info.level;
        entity.info = msg.info;
        overlay.rename(msg.info.id, plateName(msg.info.name, msg.info.level));
        if (msg.info.id === myId && msg.info.level !== levelBefore) {
          const told = shelterNotice(pvp, msg.info.level, levelBefore);
          if (told) chat.notice(told);
          if (msg.info.level >= 2) takeStep("level");
          renderTalents();
          if (TALENT_LEVELS.some((at) => levelBefore < at && msg.info.level >= at)) {
            chat.notice(`A talent opened up. Press ${keyLabel("Talents")} to choose it.`);
          }
        }
        markSheltered();
        const after = heldFor(msg.info);
        // Only new gear in hand needs a fresh view (it picks up where the old one stood);
        // rebuilding for a level-up would replay the death animation and drop action animations.
        if (msg.info.body.type === "Player" && (before.weapon !== after.weapon || before.offhand !== after.offhand)) {
          world.scene.remove(entity.view.object);
          entity.view = assets.characters(msg.info.body.appearance, heldFor(msg.info));
          world.scene.add(entity.view.object);
        }
        break;
      }
      case "Inventory":
        for (const id of inventorySounds(inventory, msg.inventory, items, { bags: panel.open, shop: shop.open, died: lossesDue })) sound.play(id);
        lossesDue = false;
        if (inventory && !indoors && gained(inventory, msg.inventory)) takeStep("loot");
        hud?.setInventory(msg.inventory, items);
        inventory = msg.inventory;
        renderPanel();
        renderTalents();
        break;
      case "Despawned": {
        if (champion?.id === msg.id) champion = null;
        const entity = entities.get(msg.id);
        if (entity && world) world.scene.remove(entity.view.object);
        overlay.remove(msg.id);
        entities.delete(msg.id);
        combat?.forget(msg.id);
        combatSound?.forget(msg.id);
        steps.forget(msg.id);
        statuses?.remove(msg.id);
        break;
      }
      case "Log":
        // What arrives before the first snapshot is the backlog, not news.
        log.add(msg.entries, snapshots > 0);
        break;
      case "Events": {
        const now = performance.now();
        const atOnce: Event[] = [];
        for (const event of msg.events) {
          if (event.type === "Shot" && event.owner === myId) myShots.add(event.id);
          if (playsNow(event, myId, myShots)) atOnce.push(event);
          else delayed.push(event, now);
          if (event.type === "ShotEnded") myShots.delete(event.id);
        }
        handleBatch(atOnce);
        break;
      }
      case "Snapshot": {
        if (!env) break;
        snapshots += 1;
        const now = performance.now();
        for (const e of msg.entities) {
          const entity = entities.get(e.id);
          if (!entity) continue;
          const returning = entity.seen < snapshots - 1;
          const revived = (entity.flags & FLAG_DEAD) !== 0 && (e.flags & FLAG_DEAD) === 0;
          if (revived) {
            combat?.respawned(e.x, e.z);
            combatSound?.respawned(e.x, e.z, e.id === myId);
          }
          if (entity.flags !== e.flags) combatSound?.statuses(e.id, entity.flags, e.flags);
          entity.hp = e.hp;
          entity.flags = e.flags;
          entity.seen = snapshots;
          if (e.id === myId) {
            if (!predictor) predictor = new Predictor(env, speed, dt, { x: e.x, z: e.z }, e.facing);
            if (drank(you, msg.you)) sound.play("ui.drink");
            you = msg.you;
            youAt = now;
            selfTruth.push({ t: now, x: e.x, z: e.z, facing: e.facing, moving: e.moving });
            for (const refused of actions?.snapshot(msg.last_input_seq, msg.you.action_seq, now) ?? []) {
              predictor.cancel(refused.seq);
              launches = launches.filter((l) => l.seq !== refused.seq);
              effects?.dropOwn(refused.seq);
              if (refused.seq === actions?.latest) {
                entity.view.cancelAction();
                combat?.cancel(myId);
                combatSound?.cancel(myId);
              }
            }
            // A stun, stagger or death stops the move in progress, as Fighter::interrupt does.
            if ((e.flags & (FLAG.stunned | FLAG.staggered | FLAG.dead)) !== 0) {
              predictor.interrupt();
              // Projectiles still waiting for their wind-up will not be thrown.
              for (const l of launches) effects?.dropOwn(l.seq);
              launches = [];
            }
            predictor.speedFactor = msg.you.speed_factor;
            predictor.reconcile({ x: e.x, z: e.z }, msg.last_input_seq);
            showSelf(now);
            hud?.setDead((e.flags & FLAG_DEAD) !== 0);
            if (lastLevel === msg.you.level && msg.you.xp > lastXp && world) {
              const at = world.toScreen(e.x, world.heightAt(e.x, e.z) + DAMAGE_HEIGHT + 0.6, e.z);
              overlay.float(`+${msg.you.xp - lastXp} XP`, at, "xp-gain");
            }
            lastLevel = msg.you.level;
            lastXp = msg.you.xp;
          } else {
            // Someone back from the dead is drawn where they rose, not slid there from their corpse.
            if (returning || revived) entity.buffer.clear();
            entity.buffer.push({ t: now, x: e.x, z: e.z, facing: e.facing, moving: e.moving });
          }
        }
        break;
      }
    }
  };
  conn.onClose = (code) =>
    end(
      code === RESTART_CLOSE_CODE
        ? { reason: "The server restarted.", rejected: false, restart: true }
        : { reason: "Disconnected from the server.", rejected: false, restart: false },
    );

  let last = performance.now();
  let acc = 0;
  // Start looking where the camera does, away from it.
  let aim = forward(0);
  let indoors = false;
  /** In one of the Crypt's rooms. */
  let underground = false;

  const frame = (now: number) => {
    if (stopped) return;
    requestAnimationFrame(frame);
    const frameDt = (now - last) / 1000;
    last = now;
    const me = entities.get(myId);
    // Nothing to frame until the first snapshot has placed our own character.
    if (!world || !predictor || !me) return;
    const dead = (me.flags & FLAG_DEAD) !== 0;
    input.poll(frameDt);
    const turn = input.takeTurn();
    world.turn(turn.dx, turn.dy);

    const r = consumeSteps(acc + frameDt, dt, MAX_STEPS_PER_FRAME);
    acc = r.remainder;
    for (let i = 0; i < r.steps; i++) {
      const move = input.moveDir(world.yaw);
      const action = input.takeAction();
      // Moving or acting turns the character to where the crosshair points.
      aim = nextAim(aim, world.yaw, move.x !== 0 || move.z !== 0 || action !== "None");
      const slot = slotOf(action);
      const view = selfView(now, predictor.pos);
      const skill = slot === null ? undefined : kit[slot];
      const press = slot !== null && skill && view && actions?.allows(slot, view, now) ? { slot, def: moveDef(skill) } : null;
      const { seq, started } = predictor.applyLocal(move.x, move.z, aim.x, aim.z, press);
      conn.send({ type: "Input", seq, move_x: move.x, move_z: move.z, aim_x: aim.x, aim_z: aim.z, action });
      for (const begun of started) beginOwn(begun, now, Math.atan2(aim.x, aim.z));
    }
    predictor.decay(frameDt);
    const p = predictor.renderPos(acc / dt);
    launches = launches.filter((l) => {
      if (now < l.at) return true;
      const volley = kit[l.slot]?.volley;
      if (volley) effects?.launchOwn(l.seq, volley, p.x, p.z, l.facing);
      return false;
    });
    here = p;
    const inside = tavern !== null && inRoom(tavern, p.x, p.z);
    if (inside !== indoors) {
      indoors = inside;
      if (inside) takeStep("tavern");
      // Walking out with the shop open closes it and hands the mouse back, as F does.
      if (!inside && shop.open) closeMenus();
      // The camera turns, so a key still held would walk back through the door.
      input.holdMovementUntilReleased();
      world.setIndoors(inside);
      // Look the way the door leads, so the room (or the plaza) opens up in front of the player.
      if (tavern) world.setYaw(arrivalYaw(inside ? tavern.entrance : tavern.exit));
      aim = forward(world.yaw);
    }
    const below = crypt !== null && cryptRoom(crypt, p.x, p.z) !== null;
    if (below !== underground) {
      underground = below;
      input.holdMovementUntilReleased();
      world.setIndoors(below, below);
      // Into the room or out into the graveyard, both doors face north (+Z).
      if (crypt) world.setYaw(arrivalYaw(crypt.exit));
      aim = forward(world.yaw);
    }
    const move = input.moveDir(world.yaw);
    me.x = p.x;
    me.z = p.z;
    if (!dead) me.view.object.rotation.y = Math.atan2(aim.x, aim.z);
    const meMoving = !dead && predictor.speedFactor > 0 && (move.x !== 0 || move.z !== 0);
    me.view.setMoving(meMoving);
    if (meMoving) takeStep("move");
    world.follow(p.x, p.z, shake.update(frameDt, now / 1000));
    sound.listen(p.x, p.z, world.yaw);
    const menuOpen = panel.open || shop.open || settingsPanel.open || chat.typing;
    hudRoot.classList.toggle("menu-open", menuOpen || talentPanel.open);
    touch.drawStick(input.touchStick);
    // A pad plays without the mouse.
    hud?.setCaptured(input.captured || (input.device !== "keyboard" && !menuOpen), menuOpen);

    for (const [id, entity] of entities) {
      let walking = id === myId && meMoving;
      if (id !== myId) {
        const s = entity.buffer.sample(now - INTERP_DELAY_MS);
        // Not in the latest snapshot means hidden from us (stealth).
        entity.view.object.visible = s !== null && entity.seen === snapshots;
        if (s) {
          entity.x = s.x;
          entity.z = s.z;
          entity.view.object.rotation.y = s.facing;
          entity.view.setMoving(s.moving);
          walking = s.moving;
        }
      }
      const y = world.heightAt(entity.x, entity.z);
      entity.view.object.position.set(entity.x, y, entity.z);
      entity.view.setDead((entity.flags & FLAG_DEAD) !== 0);
      const big = entity.info.body.type === "Monster" && MONSTER_SOUNDS[entity.info.body.kind].big;
      const stepping = walking && entity.view.object.visible && (entity.flags & FLAG_DEAD) === 0;
      if (steps.step(id, stepping, frameDt, big ? BIG_STEP_SECONDS : STEP_SECONDS) && surfaces && Math.hypot(entity.x - p.x, entity.z - p.z) <= STEP_RANGE) {
        sound.play(stepSound(surfaces, entity.x, entity.z), {
          at: { x: entity.x, z: entity.z },
          mine: id === myId,
          rate: big ? BIG_STEP_RATE : 1,
        });
      }
      statuses?.update(id, entity.view, entity.flags, frameDt, now / 1000);
      if (entity.view.object.visible) entity.view.update(frameDt);
      const plateAt = world.toScreen(entity.x, y + PLATE_HEIGHT, entity.z);
      plateAt.visible &&= entity.view.object.visible;
      overlay.place(id, plateAt, entity.hp / Math.max(1, entity.info.max_hp), statusLabel(entity.flags));
    }

    // Events held back while the tab was hidden come due all at once: seen, but not heard in a pile.
    const late = delayed.lateness(now) > LATE_SECONDS * 1000;
    const due = delayed.take(now);
    if (due.length > 0) handleBatch(due, late);

    const dots: Dot[] = [];
    for (const [id, entity] of entities) {
      const dead = (entity.flags & FLAG_DEAD) !== 0;
      if (id === champion?.id && !dead && entity.view.object.visible) [champion.x, champion.z] = [entity.x, entity.z];
      else if (id !== myId && !dead && entity.view.object.visible) {
        dots.push({ x: entity.x, z: entity.z, monster: entity.info.body.type === "Monster", ally: party.includes(id) });
      }
    }
    // Last seen where it was, out of sight.
    if (champion) dots.push({ x: champion.x, z: champion.z, monster: true, champion: true });
    minimap?.draw(p.x, p.z, aim.x, aim.z, dots);
    if (party.length > 0) partyPanel.render(partyRows());

    effects?.update(frameDt);
    combat?.update(now / 1000, frameDt);
    combatSound?.update(now / 1000);
    fx?.update(frameDt, world.camera, window.innerHeight * world.pixelRatio);
    drops?.update(frameDt);
    const near = dead ? null : drops?.nearest(p.x, p.z);
    const key = label("PickUp", input.device);
    hud?.setPrompt(nearInnkeeper(p.x, p.z) ? `${key}  Trade with the innkeeper` : near ? `${key}  Pick up ${near.label}` : "");
    hud?.setNotice(
      indoors
        ? "The Tavern \u2014 no fighting here. The innkeeper trades, and lets you leave the game safely."
        : underground
          ? "The Crypt \u2014 your group alone. The door behind you leads back to the graveyard."
          : "",
    );
    if (day && dayClock) {
      const target = sky.raining ? 1 : 0;
      rain += Math.max(-1, Math.min(1, (target - rain) * RAIN_FADE_SECONDS)) * (frameDt / RAIN_FADE_SECONDS);
      rain = Math.max(0, Math.min(1, rain));
      const seconds = dayClock.at(now);
      const look = skyAt(seconds, day, rain);
      world.setSky(look, rain);
      ambience?.update({ night: look.night, rain, indoors, underground });
      music?.update(now / 1000, myId, p, entities, look.night, rain);
      hud?.setClock(clockText(seconds, day, sky.raining));
    }
    world.render(now / 1000);
    if (frameStats && statsOverlay) {
      frameStats.add(now, frameDt * 1000);
      if (now - statsShownAt >= 500) {
        statsShownAt = now;
        statsOverlay.show(statsText(frameStats.read(), world.drawStats()));
      }
    }
    fpsReadout.hidden = !settings.showFps;
    if (settings.showFps) {
      fpsStats.add(now, frameDt * 1000);
      if (now - fpsShownAt >= 500) {
        fpsShownAt = now;
        fpsReadout.textContent = fpsText(fpsStats.read().fps);
      }
    }
  };
  requestAnimationFrame(frame);
}
