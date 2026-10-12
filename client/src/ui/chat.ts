/** Lines kept in the log; older ones are forgotten. */
const MAX_LINES = 50;
/** Mirrors MAX_CHAT_CHARS in crates/game/src/chat.rs; the server cuts longer messages anyway. */
const MAX_CHARS = 200;

export interface Chat {
  /** Adds what `from` said to the log; `party` marks talk meant for the party alone. */
  add(from: string, text: string, party?: boolean): void;
  /** Adds a line from the game itself: answers to commands, warnings, tips. */
  notice(text: string): void;
  /** Shows the input and gives it the keyboard. */
  open(): void;
  /** Throws away what was typed and hands the keyboard back. */
  close(): void;
  readonly typing: boolean;
  dispose(): void;
}

/**
 * The global chat: a log at the bottom left whose lines fade, and an input that Enter opens.
 * Enter sends what was typed and Esc throws it away; both hand the keyboard back through `onDone`.
 */
export function createChat(root: HTMLElement, onSend: (text: string) => void, onDone: () => void): Chat {
  const box = document.createElement("div");
  box.className = "chat";
  const log = document.createElement("div");
  log.className = "chat-log";
  const input = document.createElement("input");
  input.className = "chat-input";
  input.maxLength = MAX_CHARS;
  input.placeholder = "Say something to everyone (/help for commands)";
  input.autocomplete = "off";
  input.enterKeyHint = "send";
  input.hidden = true;
  box.append(log, input);
  root.append(box);

  let typing = false;
  const close = () => {
    if (!typing) return;
    typing = false;
    input.value = "";
    input.hidden = true;
    box.classList.remove("typing");
    input.blur();
    onDone();
  };
  input.addEventListener("keydown", (e) => {
    // The game's own keys must not hear what is typed.
    e.stopPropagation();
    // The Enter that opened the field is still held: its repeats are not a send.
    if (e.repeat && input.value === "") return;
    // Phones' on-screen keyboards may name the key without a code.
    if (e.code === "Enter" || e.code === "NumpadEnter" || e.key === "Enter") {
      const text = input.value.trim();
      if (text) onSend(text);
      close();
    } else if (e.code === "Escape") close();
  });
  input.addEventListener("keyup", (e) => e.stopPropagation());
  // Losing focus ends the typing, as Esc does. (A click on the game does not take focus; it closes the chat itself.)
  input.addEventListener("blur", close);

  const append = (line: HTMLElement) => {
    // Faded lines stay faded when the field closes again; while typing, the whole log shows.
    line.addEventListener("animationend", () => line.classList.add("faded"));
    log.append(line);
    while (log.childElementCount > MAX_LINES) log.firstElementChild?.remove();
    log.scrollTop = log.scrollHeight;
  };

  return {
    add: (from, text, party = false) => {
      const line = document.createElement("div");
      line.className = party ? "chat-line party" : "chat-line";
      const name = document.createElement("b");
      // Text only: what players write is never read as markup.
      name.textContent = party ? `[Party] ${from}: ` : `${from}: `;
      line.append(name, document.createTextNode(text));
      append(line);
    },
    notice: (text) => {
      const line = document.createElement("div");
      line.className = "chat-line notice";
      line.textContent = text;
      append(line);
    },
    open: () => {
      if (typing) return;
      typing = true;
      input.hidden = false;
      box.classList.add("typing");
      input.focus();
      log.scrollTop = log.scrollHeight;
    },
    close,
    get typing() {
      return typing;
    },
    dispose: () => box.remove(),
  };
}
