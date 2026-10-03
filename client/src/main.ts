import { startGame } from "./game/game";
import type { ClassId } from "./protocol/ClassId";
import { loadCharacterFactory } from "./render/characters";

const form = document.getElementById("login") as HTMLFormElement;
const nameInput = document.getElementById("name") as HTMLInputElement;
const classSelect = document.getElementById("class") as HTMLSelectElement;
const error = document.getElementById("error") as HTMLParagraphElement;
const canvas = document.getElementById("game") as HTMLCanvasElement;

const factory = loadCharacterFactory();

form.addEventListener("submit", async (e) => {
  e.preventDefault();
  error.textContent = "";
  try {
    const views = await factory;
    form.hidden = true;
    startGame(canvas, nameInput.value, classSelect.value as ClassId, views, (reason) => {
      error.textContent = reason;
      form.hidden = false;
    });
  } catch (err) {
    error.textContent = `Could not load game assets: ${String(err)}`;
  }
});
