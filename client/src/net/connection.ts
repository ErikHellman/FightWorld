import { decode, encode } from "@msgpack/msgpack";
import type { ClientMsg } from "../protocol/ClientMsg";
import type { ServerMsg } from "../protocol/ServerMsg";

export class Connection {
  private ws: WebSocket;
  onMessage: (msg: ServerMsg) => void = () => {};
  /** Called with the close code; `RESTART_CLOSE_CODE` means the server is restarting. */
  onClose: (code: number) => void = () => {};

  /** Opens the game socket for one of the server's worlds. */
  constructor(world: number) {
    const scheme = location.protocol === "https:" ? "wss" : "ws";
    this.ws = new WebSocket(`${scheme}://${location.host}/ws?world=${world}`);
    this.ws.binaryType = "arraybuffer";
    this.ws.onmessage = (ev) => this.onMessage(decode(new Uint8Array(ev.data as ArrayBuffer)) as ServerMsg);
    this.ws.onclose = (ev) => this.onClose(ev.code);
  }

  send(msg: ClientMsg): void {
    if (this.ws.readyState === WebSocket.OPEN) this.ws.send(encode(msg));
  }
}
