import type { Assets } from "../assets/load";
import { Connection } from "../net/connection";
import type { ClassId } from "../protocol/ClassId";
import type { ServerMsg } from "../protocol/ServerMsg";
import type { EntityView } from "../render/entityView";
import { type GameScene, createScene } from "../render/scene";
import { firstOnly } from "./firstOnly";
import { consumeSteps } from "./fixedStep";
import { Input } from "./input";
import { SnapshotBuffer } from "./interpolation";
import { type MoveEnv, Predictor, moveEnvFromWorld } from "./prediction";

const INTERP_DELAY_MS = 100;
const MAX_STEPS_PER_FRAME = 5;

interface Remote {
  view: EntityView;
  buffer: SnapshotBuffer;
}

export function startGame(
  canvas: HTMLCanvasElement,
  name: string,
  cls: ClassId,
  assets: Assets,
  onRejected: (reason: string) => void,
): void {
  const input = new Input(canvas);
  let stopped = false;
  // The server closes the socket right after a rejection; keep the first reason.
  // Tear everything down so a later login starts from a clean canvas.
  const end = firstOnly((reason: string) => {
    stopped = true;
    input.dispose();
    world?.dispose();
    onRejected(reason);
  });
  const conn = new Connection({ type: "Hello", name, class: cls });

  let world: GameScene | null = null;
  let env: MoveEnv | null = null;
  let myId = 0;
  let dt = 0.05;
  let speed = 0;
  let predictor: Predictor | null = null;
  let myView: EntityView | null = null;
  const remotes = new Map<number, Remote>();

  conn.onMessage = (msg: ServerMsg) => {
    switch (msg.type) {
      case "Welcome":
        myId = msg.your_id;
        dt = 1 / msg.tick_rate;
        speed = msg.player_speed;
        break;
      case "World":
        env = moveEnvFromWorld(msg.world);
        world = createScene(canvas, msg.world, assets.props);
        break;
      case "Rejected":
        end(msg.reason);
        break;
      case "Spawned": {
        if (!world) break;
        const view = assets.characters(msg.info.class);
        world.scene.add(view.object);
        if (msg.info.id === myId) myView = view;
        else remotes.set(msg.info.id, { view, buffer: new SnapshotBuffer() });
        break;
      }
      case "Despawned": {
        const remote = remotes.get(msg.id);
        if (remote && world) world.scene.remove(remote.view.object);
        remotes.delete(msg.id);
        break;
      }
      case "Snapshot": {
        if (!env) break;
        const now = performance.now();
        for (const e of msg.entities) {
          if (e.id === myId) {
            if (!predictor) predictor = new Predictor(env, speed, dt, { x: e.x, z: e.z });
            else predictor.reconcile({ x: e.x, z: e.z }, msg.last_input_seq);
          } else {
            remotes.get(e.id)?.buffer.push({ t: now, x: e.x, z: e.z, facing: e.facing, moving: e.moving });
          }
        }
        break;
      }
    }
  };
  conn.onClose = () => end("Disconnected from the server.");

  let last = performance.now();
  let acc = 0;
  let aim = { x: 0, z: 1 };

  const frame = (now: number) => {
    if (stopped) return;
    requestAnimationFrame(frame);
    const frameDt = (now - last) / 1000;
    last = now;
    // Nothing to frame until the first snapshot has placed our own character.
    if (!world || !predictor || !myView) return;

    const r = consumeSteps(acc + frameDt, dt, MAX_STEPS_PER_FRAME);
    acc = r.remainder;
    for (let i = 0; i < r.steps; i++) {
      const move = input.moveDir();
      aim = input.aimDir(world.camera, predictor.pos, world.heightAt(predictor.pos.x, predictor.pos.z));
      const seq = predictor.applyLocal(move.x, move.z);
      conn.send({ type: "Input", seq, move_x: move.x, move_z: move.z, aim_x: aim.x, aim_z: aim.z });
    }
    const p = predictor.renderPos(acc / dt);
    const move = input.moveDir();
    myView.object.position.set(p.x, world.heightAt(p.x, p.z), p.z);
    myView.object.rotation.y = Math.atan2(aim.x, aim.z);
    myView.setMoving(move.x !== 0 || move.z !== 0);
    myView.update(frameDt);
    world.follow(p.x, p.z);

    for (const remote of remotes.values()) {
      const s = remote.buffer.sample(now - INTERP_DELAY_MS);
      if (!s) continue;
      remote.view.object.position.set(s.x, world.heightAt(s.x, s.z), s.z);
      remote.view.object.rotation.y = s.facing;
      remote.view.setMoving(s.moving);
      remote.view.update(frameDt);
    }

    world.render(now / 1000);
  };
  requestAnimationFrame(frame);
}
