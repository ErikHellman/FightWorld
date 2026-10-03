import { decode, encode } from "@msgpack/msgpack";
import type { ClientMsg } from "../protocol/ClientMsg";
import type { ServerMsg } from "../protocol/ServerMsg";

export class Connection {
  private ws: WebSocket;
  onMessage: (msg: ServerMsg) => void = () => {};
  onClose: () => void = () => {};

  constructor(hello: ClientMsg) {
    const scheme = location.protocol === "https:" ? "wss" : "ws";
    this.ws = new WebSocket(`${scheme}://${location.host}/ws`);
    this.ws.binaryType = "arraybuffer";
    this.ws.onopen = () => this.send(hello);
    this.ws.onmessage = (ev) => this.onMessage(decode(new Uint8Array(ev.data as ArrayBuffer)) as ServerMsg);
    this.ws.onclose = () => this.onClose();
  }

  send(msg: ClientMsg): void {
    if (this.ws.readyState === WebSocket.OPEN) this.ws.send(encode(msg));
  }
}
