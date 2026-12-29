// Runs Kuiwi away from the page, so that the page never waits for it. See crates/kuiwi-demo.
import { ConsoleStdout, Directory, File, OpenFile, PreopenDirectory, WASI } from "./wasi/index.js";

const DRAWN = 1, RESTART = 2;
const SCREEN = [1264, 1680, 300];

let kuiwi, waiting = 0, later = null;
const documents = new Map();
const files = new Map();

/** Puts a file on Kuiwi's drive, which is only in memory. */
function put(path, bytes) {
  const names = path.split("/");
  const name = names.pop();
  let folder = files;
  for (const part of names) {
    if (!folder.has(part)) folder.set(part, new Directory(new Map()));
    folder = folder.get(part).contents;
  }
  folder.set(name, new File(bytes));
}

async function get(url) {
  const reply = await fetch(url);
  if (!reply.ok) throw new Error(`${url}: ${reply.status}`);
  return reply.arrayBuffer();
}

function tell() {
  const now = new Date();
  kuiwi.clock(now.getFullYear(), now.getMonth() + 1, now.getDate(), now.getHours(), now.getMinutes());
}

function show(what) {
  if (what & RESTART) setTimeout(() => postMessage({ restart: true }), 1500);
  if (!(what & DRAWN)) return;
  const [w, h] = [kuiwi.width(), kuiwi.height()];
  const gray = new Uint8Array(kuiwi.memory.buffer, kuiwi.screen(), w * h);
  const pixels = new Uint32Array(w * h);
  for (let i = 0; i < gray.length; i++) pixels[i] = 0xff000000 | (gray[i] * 0x010101);
  const lights = kuiwi.lights();
  postMessage({ picture: pixels.buffer, w, h, brightness: lights >> 8, warmth: lights & 255, asleep: !!kuiwi.asleep() }, [pixels.buffer]);
}

function step(text) {
  const bytes = new TextEncoder().encode(text);
  const at = kuiwi.text(bytes.length);
  new Uint8Array(kuiwi.memory.buffer, at, bytes.length).set(bytes);
  show(kuiwi.step());
}

/** Whatever Kuiwi puts off until nobody is waiting for it, a little at a time. */
function idle() {
  tell();
  show(kuiwi.idle());
  waiting = setTimeout(guard(idle), kuiwi.settled() ? 250 : 0);
}

/** Once Kuiwi has crashed, only starting again helps. */
const guard = (act) => (...given) => {
  try {
    act(...given);
  } catch (e) {
    console.error(e);
    clearTimeout(waiting);
    postMessage({ problem: "Kuiwi stopped. Reload the page to start it again." });
  }
};

async function start() {
  const list = await (await fetch("files.json")).json();
  for (const folder of ["documents", "extras", "data", "assets/fonts", "assets/dictionary"]) put(`${folder}/.keep`, new Uint8Array());
  const fetched = async (paths) => { for (const [path, bytes] of await Promise.all(paths.map(async (path) => [path, await get(path)]))) put(path, bytes); };
  const module = WebAssembly.compileStreaming(fetch("kuiwi.wasm"));
  await fetched([...list.first, ...list.books]);

  const say = (line) => console.warn(line);
  const drive = [new OpenFile(new File([])), ConsoleStdout.lineBuffered(say), ConsoleStdout.lineBuffered(say), new PreopenDirectory("/", files)];
  const wasi = new WASI([], [], drive, { debug: false });
  const instance = await WebAssembly.instantiate(await module, { wasi_snapshot_preview1: wasi.wasiImport });
  wasi.initialize(instance);
  kuiwi = instance.exports;
  const first = kuiwi.start(...SCREEN);
  if (!first) throw new Error("Kuiwi did not start");
  tell();
  show(first);
  idle();

  // Other fonts and the dictionary are only worth fetching for someone who stays.
  later = async () => {
    await fetched(list.later);
    guard(step)("refresh");
  };
}

onmessage = guard(({ data }) => {
  if (!kuiwi) return;
  if (data.add) {
    put(`documents/${data.name}`, data.add);
    step("refresh");
  } else {
    step(data.step);
    postMessage({ done: true });
    const more = later;
    later = null;
    more?.().catch(console.error);
  }
});

start().catch((e) => {
  console.error(e);
  postMessage({ problem: "The demo could not be loaded. Reload the page to try again." });
});
