import { loadAssets } from "./assets/load";
import { startGame } from "./game/game";
import type { ClassId } from "./protocol/ClassId";

const form = document.getElementById("login") as HTMLFormElement;
const nameInput = document.getElementById("name") as HTMLInputElement;
const classSelect = document.getElementById("class") as HTMLSelectElement;
const error = document.getElementById("error") as HTMLParagraphElement;
const canvas = document.getElementById("game") as HTMLCanvasElement;

const assets = loadAssets();

form.addEventListener("submit", async (e) => {
  e.preventDefault();
  error.textContent = "";
  try {
    const loaded = await assets;
    form.hidden = true;
    startGame(canvas, nameInput.value, classSelect.value as ClassId, loaded, (reason) => {
      error.textContent = reason;
      form.hidden = false;
    });
  } catch (err) {
    error.textContent = `Could not load game assets: ${String(err)}`;
  }
});
