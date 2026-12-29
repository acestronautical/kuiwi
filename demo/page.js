const $ = (name) => document.querySelector(name);
const screen = $("#screen"), ink = screen.getContext("2d"), says = $("#says");
const worker = new Worker("worker.js", { type: "module" });

let down = null, now = null, holding = false, moving = false, timer = 0, busy = false, wheeled = 0;

const send = (step) => { busy = true; worker.postMessage({ step }); };

worker.onmessage = ({ data }) => {
  if (data.done) busy = false;
  if (data.restart) location.reload();
  if (data.problem) {
    says.textContent = data.problem;
    says.hidden = false;
  }
  if (!data.picture) return;
  says.hidden = true;
  if (screen.width !== data.w || screen.height !== data.h) {
    [screen.width, screen.height] = [data.w, data.h];
    // As someone would turn a real one.
    document.body.classList.toggle("sideways", data.w > data.h);
  }
  ink.putImageData(new ImageData(new Uint8ClampedArray(data.picture), data.w, data.h), 0, 0);
  // Up to 24 of each. Asleep, the light is off. The darkest is still easy to read here.
  const [bright, warm] = data.asleep ? [0, 0] : [Math.min(1, data.brightness / 16), Math.min(1, data.warmth / 24)];
  screen.style.filter = `brightness(${data.asleep ? 0.9 : 0.75 + 0.25 * bright})`;
  $("#warmth").style.opacity = warm * 0.35;
};

const at = (e) => {
  const box = screen.getBoundingClientRect();
  return [(e.clientX - box.x) / box.width * screen.width, (e.clientY - box.y) / box.height * screen.height].map(Math.round);
};
screen.onpointerdown = (e) => {
  down = now = at(e);
  holding = moving = false;
  screen.setPointerCapture(e.pointerId);
  timer = setTimeout(() => { holding = true; send(`hold:${down}`); }, 500);
};
screen.onpointermove = (e) => {
  if (!down) return;
  now = at(e);
  if (Math.hypot(now[0] - down[0], now[1] - down[1]) > 28) { clearTimeout(timer); moving = true; }
  // One at a time, so that a slow answer does not leave a queue behind it.
  if (busy) return;
  if (holding) send(`drag:${now}`);
  else if (moving) send(`move:${[...down, ...now]}`);
};
screen.onpointerup = (e) => {
  clearTimeout(timer);
  if (!down) return;
  const from = down;
  down = null;
  if (!holding) return send(`swipe:${[...from, ...at(e)]}`);
  send(`drag:${at(e)}`);
  send("drop");
};
screen.onpointercancel = () => { clearTimeout(timer); down = null; };
screen.oncontextmenu = (e) => e.preventDefault();
screen.addEventListener("wheel", (e) => {
  e.preventDefault();
  // A trackpad sends dozens of small movements for one flick.
  if (Math.abs(e.deltaY) < 4 || Date.now() - wheeled < 180) return;
  wheeled = Date.now();
  send(`scroll:${e.deltaY > 0 ? "down" : "up"}`);
}, { passive: false });

$("#upper").onclick = () => send("upper");
$("#lower").onclick = () => send("lower");
const power = $("#power");
let pressed = 0, long = false;
power.onpointerdown = () => { long = false; pressed = setTimeout(() => { long = true; send("power:hold"); }, 700); };
power.onpointerup = power.onpointerleave = () => clearTimeout(pressed);
power.onclick = () => { if (!long) send("power"); };

onkeydown = (e) => {
  if (e.metaKey || e.ctrlKey || e.altKey) return;
  // These press whatever on the page has the focus.
  if ((e.key === "Enter" || e.key === " ") && e.target.closest("a, button, input")) return;
  const step = { ArrowRight: "next", PageDown: "next", ArrowLeft: "back", PageUp: "back", ArrowDown: "scroll:down", ArrowUp: "scroll:up",
    Enter: "key:enter", Escape: "power", Backspace: "key:backspace" }[e.key] || (e.key.length === 1 && `type:${e.key}`);
  if (step) { e.preventDefault(); send(step); }
};

const add = async (files) => {
  for (const file of files) {
    if (/\.(epub|mobi|azw3?|prc|fb2|txt|md)$/i.test(file.name)) worker.postMessage({ name: file.name, add: await file.arrayBuffer() });
  }
};
$("#files").onchange = (e) => add([...e.target.files]);
ondragover = (e) => e.preventDefault();
ondrop = (e) => { e.preventDefault(); add([...e.dataTransfer.files]); };
