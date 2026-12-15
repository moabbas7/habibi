// Renders the launch video from the showcase (Habibi's own interface, mocked
// backend, fictional data) in a headless browser, frame by frame, then encodes
// it with ffmpeg. Never the desktop or the real app. Usage, from app/:
//   npm run showcase:video                       render, encode into ../docs/media, clean up
//   npm run showcase:video -- stills 1.5,9.5,18  only save those moments (seconds) as PNGs
// Needs ffmpeg and uv (for numpy, used by music.py) on the PATH. Working files go
// in ../target/showcase-video and are deleted after encoding.

import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, rmSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = fileURLToPath(new URL(".", import.meta.url));
const app = resolve(here, "..");
// Playwright's own browser, kept inside the project (see docs/development.md).
process.env.PLAYWRIGHT_BROWSERS_PATH ??= resolve(app, ".playwright");

const { chromium } = await import("playwright");
const { createServer } = await import("vite");

const [mode, arg] = process.argv.slice(2);
const FPS = 30;
const DURATION = 24;
const POSTER = 16.5; // a settled frame (notes, with the ⚠ flag ringed), used as frame 0
const work = resolve(app, "../target/showcase-video");
const media = resolve(app, "../docs/media");
mkdirSync(work, { recursive: true });

function run(cmd, args) {
  const r = spawnSync(cmd, args, { stdio: "inherit", cwd: app });
  if (r.status !== 0) throw new Error(`${cmd} failed (${r.error?.message ?? `exit ${r.status}`})`);
}

// No file watching or hot reload: a reload mid-render would reset the scenes.
const server = await createServer({
  configFile: resolve(app, "vite.showcase.config.ts"),
  logLevel: "warn",
  server: { hmr: false, watch: null },
});
await server.listen();
const base = "http://localhost:1421";

const browser = await chromium.launch();
const context = await browser.newContext({
  viewport: { width: 1920, height: 1080 },
  deviceScaleFactor: 1,
  colorScheme: "light",
  locale: "en-GB",
  timezoneId: "UTC",
  reducedMotion: "reduce",
});
const page = await context.newPage();
page.on("pageerror", (e) => console.error("page error:", e.message));
const START = new Date("2026-12-15T10:30:00Z").getTime();
await page.clock.setFixedTime(START);
await page.goto(`${base}/video.html`);
const scenes = ["live", "arabic", "hindi", "notes"];
await page.waitForFunction(
  (ids) => window.videoReady && ids.every((id) => document.querySelector(`#f-${id}`).contentWindow?.showcase?.ready),
  scenes,
);

// Set each window up the way a user would: start a recording, open three meetings.
// The windows overlap, so the clicks are dispatched rather than made with the mouse.
const frame = (id) => page.frameLocator(`#f-${id}`);
// seek() shows one window at a time; show them all while setting up.
await page.evaluate(() => document.querySelectorAll("iframe").forEach((f) => (f.style.display = "block")));
await frame("live").getByRole("button", { name: /^Record$/ }).dispatchEvent("click");
await frame("live").getByRole("button", { name: /Stop/ }).waitFor();
for (const [id, title] of [["arabic", "11 Dec 2026"], ["hindi", "9 Dec 2026"], ["notes", "14 Dec 2026"]]) {
  await frame(id).getByRole("button", { name: new RegExp(title) }).dispatchEvent("click");
  await frame(id).locator(".notes").waitFor();
}
for (const id of ["arabic", "hindi"]) await frame(id).locator(".sheet").evaluate((s) => s.scrollTo({ top: s.scrollHeight }));
await page.evaluate(() => document.fonts.ready);
await page.waitForFunction(() => [...document.images].every((i) => i.complete && i.naturalWidth > 0));

async function shoot(t, path, type = "jpeg") {
  // The recording timer follows the live transcript (see seek in video.html).
  await page.clock.setFixedTime(START + 2600 + Math.max(0, Math.min(t, 4)) * 4300);
  await page.evaluate((t) => window.seek(t), t);
  // Let the app's 500 ms clock tick catch up while the timer is on screen.
  if (t < 4) await page.waitForTimeout(520);
  await page.screenshot({ path, type, ...(type === "jpeg" ? { quality: 92 } : {}) });
}

const frames = resolve(work, "frames");
if (mode === "stills") {
  for (const t of arg.split(",").map(Number)) {
    await shoot(t, resolve(work, `still-${t.toFixed(2)}.png`), "png");
    console.log(`still ${t} s`);
  }
} else {
  rmSync(frames, { recursive: true, force: true });
  mkdirSync(frames);
  const name = (i) => resolve(frames, `f${String(i).padStart(4, "0")}.jpg`);
  for (let i = 0; i < FPS * DURATION; i++) {
    await shoot(i / FPS, name(i));
    if (i % 60 === 0) console.log(`frame ${i} of ${FPS * DURATION}`);
  }
  // The poster replaces frame 0, so thumbnails show it and the timing stays the same.
  copyFileSync(name(Math.round(POSTER * FPS)), name(0));
}
await browser.close();
await server.close();
if (mode === "stills") process.exit(0);

const wav = resolve(work, "music.wav");
run("uv", ["run", "-q", "--with", "numpy", "python", "-I", resolve(here, "music.py"), wav]);
const input = ["-hide_banner", "-loglevel", "error", "-y", "-framerate", String(FPS), "-i", resolve(frames, "f%04d.jpg")];
run("ffmpeg", [
  ...input,
  ...["-i", wav, "-c:v", "libx264", "-preset", "slow", "-crf", "24", "-pix_fmt", "yuv420p", "-profile:v", "high"],
  ...["-tune", "stillimage", "-c:a", "aac", "-b:a", "128k", "-shortest", "-movflags", "+faststart"],
  resolve(media, "habibi-launch.mp4"),
]);
run("ffmpeg", [
  ...input,
  "-vf",
  "fps=10,scale=720:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=128:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle",
  resolve(media, "habibi-launch.gif"),
]);
rmSync(work, { recursive: true, force: true });
console.log("wrote docs/media/habibi-launch.mp4 and docs/media/habibi-launch.gif");
