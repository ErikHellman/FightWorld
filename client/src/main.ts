import { startGame } from "./game/game";
import type { ClassId } from "./protocol/ClassId";
import { capsuleFactory } from "./render/entityView";

const form = document.getElementById("login") as HTMLFormElement;
const nameInput = document.getElementById("name") as HTMLInputElement;
const classSelect = document.getElementById("class") as HTMLSelectElement;
const error = document.getElementById("error") as HTMLParagraphElement;
const canvas = document.getElementById("game") as HTMLCanvasElement;

form.addEventListener("submit", (e) => {
  e.preventDefault();
  form.hidden = true;
  startGame(canvas, nameInput.value, classSelect.value as ClassId, capsuleFactory, (reason) => {
    error.textContent = reason;
    form.hidden = false;
  });
});
