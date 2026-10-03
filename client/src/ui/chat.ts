/** Lines kept in the log; older ones are forgotten. */
const MAX_LINES = 50;
/** Mirrors MAX_CHAT_CHARS in crates/game/src/chat.rs; the server cuts longer messages anyway. */
const MAX_CHARS = 200;

export interface Chat {
  /** Adds what `from` said to the log. */
  add(from: string, text: string): void;
  /** Shows the input and gives it the keyboard. */
  open(): void;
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
  input.placeholder = "Say something to everyone";
  input.autocomplete = "off";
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
    if (e.code === "Enter" || e.code === "NumpadEnter") {
      const text = input.value.trim();
      if (text) onSend(text);
      close();
    } else if (e.code === "Escape") close();
  });
  input.addEventListener("keyup", (e) => e.stopPropagation());
  // Clicking elsewhere ends the typing, as Esc does.
  input.addEventListener("blur", close);

  return {
    add: (from, text) => {
      const line = document.createElement("div");
      line.className = "chat-line";
      const name = document.createElement("b");
      // Text only: what players write is never read as markup.
      name.textContent = `${from}: `;
      line.append(name, document.createTextNode(text));
      log.append(line);
      while (log.childElementCount > MAX_LINES) log.firstElementChild?.remove();
      log.scrollTop = log.scrollHeight;
    },
    open: () => {
      if (typing) return;
      typing = true;
      input.hidden = false;
      box.classList.add("typing");
      input.focus();
      log.scrollTop = log.scrollHeight;
    },
    get typing() {
      return typing;
    },
    dispose: () => box.remove(),
  };
}
