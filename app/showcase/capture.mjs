// Renders the showcase (Habibi's own interface, mocked backend, fictional
// data) in a headless browser and saves README images. Never the desktop or
// the real app. Usage, from app/:
//   npm run showcase:capture -- <output dir>      (default: ../target/showcase-raw)
// then compress them into docs/media with showcase/compress.py.

import { mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = fileURLToPath(new URL(".", import.meta.url));
// Playwright's own browser, kept inside the project (see docs/development.md).
process.env.PLAYWRIGHT_BROWSERS_PATH ??= resolve(here, "../.playwright");

const { chromium } = await import("playwright");
const { createServer } = await import("vite");

const out = resolve(process.argv[2] ?? resolve(here, "../../target/showcase-raw"));
mkdirSync(out, { recursive: true });

const server = await createServer({ configFile: resolve(here, "../vite.showcase.config.ts"), logLevel: "warn" });
await server.listen();
const base = "http://localhost:1421";

const browser = await chromium.launch();
const START = new Date("2026-12-15T10:30:00Z").getTime();

async function open(theme, { remind = false, imported = false, width = 1280, height = 800 } = {}) {
  const context = await browser.newContext({
    viewport: { width, height },
    deviceScaleFactor: 2,
    colorScheme: theme,
    locale: "en-GB",
    timezoneId: "UTC",
    reducedMotion: "reduce",
  });
  const page = await context.newPage();
  page.on("pageerror", (e) => console.error("page error:", e.message));
  await page.clock.setFixedTime(START);
  await page.goto(`${base}/?remind=${remind ? 1 : 0}&imported=${imported ? 1 : 0}`);
  await page.waitForFunction(() => window.showcase?.ready);
  await page.getByRole("button", { name: /^Record$/ }).waitFor();
  return { context, page };
}

const meeting = (page, title) => page.getByRole("button", { name: new RegExp(title) }).click();

async function settle(page) {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForFunction(() => [...document.images].every((i) => i.complete && i.naturalWidth > 0));
  await page.waitForTimeout(700);
}

async function record(page, ms) {
  await page.getByRole("button", { name: /^Record$/ }).click();
  await page.getByRole("button", { name: /Stop/ }).waitFor();
  await page.evaluate((t) => window.showcase.liveAt(t), ms);
  await page.clock.setFixedTime(START + ms);
}

const scenes = {
  async live(page) {
    await record(page, 38_700);
  },
  async notes(page) {
    await meeting(page, "14 Dec 2026");
    await page.getByRole("heading", { name: "Notes" }).waitFor();
    await page.locator(".cite").nth(4).hover();
  },
  async citation(page) {
    await meeting(page, "14 Dec 2026");
    await page.locator(".cite").last().click();
  },
  async arabic(page) {
    await meeting(page, "11 Dec 2026");
    await page.locator("#line-0").scrollIntoViewIfNeeded();
    await page.locator(".sheet").evaluate((s) => s.scrollTo({ top: s.scrollHeight }));
  },
  async hindi(page) {
    await meeting(page, "9 Dec 2026");
    await page.locator(".sheet").evaluate((s) => s.scrollTo({ top: s.scrollHeight }));
  },
  async packs(page) {
    await page.getByRole("button", { name: "Settings" }).click();
    await page.getByRole("heading", { name: "Language packs" }).waitFor();
    // Tick two languages so the pack shows its Download button, then show the
    // end of the Indian list, the Arabic pack and the notes models.
    await page.getByLabel("Kannada · ಕನ್ನಡ").check();
    await page.getByLabel("Marathi · मराठी").check();
    await page.getByText("Tamil · தமிழ்").evaluate((e) => e.closest("li").scrollIntoView({ block: "start" }));
  },
  async consent(page) {
    await record(page, 21_000);
    await page.getByRole("button", { name: "Let people know" }).click();
    await page.getByRole("tab", { name: "العربية" }).click();
  },
};

// Guard: You and Others keep their own colours, and only an imported meeting's
// single "Speaker" label is grey. Stops before any image is written if not.
for (const theme of ["light", "dark"]) {
  const { context, page } = await open(theme, { imported: true });
  const colours = async (title) => {
    await meeting(page, title);
    await page.locator(".speaker").first().waitFor();
    return page.evaluate(() => {
      const css = getComputedStyle(document.documentElement);
      const probe = document.createElement("span");
      document.body.append(probe);
      const resolve = (v) => ((probe.style.color = css.getPropertyValue(v)), getComputedStyle(probe).color);
      const tokens = { brand: resolve("--brand"), accent: resolve("--accent"), muted: resolve("--ink-muted") };
      probe.remove();
      const seen = {};
      for (const el of document.querySelectorAll(".speaker")) seen[el.textContent.trim()] = getComputedStyle(el).color;
      return { tokens, seen };
    });
  };
  const rec = await colours("14 Dec 2026");
  const imp = await colours("WhatsApp Ptt");
  const problems = [];
  if (rec.seen.You !== rec.tokens.brand) problems.push(`You is ${rec.seen.You}, expected ${rec.tokens.brand}`);
  if (rec.seen.Others !== rec.tokens.accent) problems.push(`Others is ${rec.seen.Others}, expected ${rec.tokens.accent}`);
  if (imp.seen.Speaker !== imp.tokens.muted) problems.push(`Speaker is ${imp.seen.Speaker}, expected ${imp.tokens.muted}`);
  await context.close();
  if (problems.length) {
    console.error(`Speaker colours are wrong (${theme}):\n  ${problems.join("\n  ")}`);
    await browser.close();
    await server.close();
    process.exit(1);
  }
  console.log(`speaker colours ok (${theme})`);
}

const only = process.argv.slice(3);
for (const [name, run] of Object.entries(scenes)) {
  if (only.length && !only.includes(name)) continue;
  for (const theme of ["light", "dark"]) {
    const { context, page } = await open(theme, { height: { notes: 860, live: 720, packs: 900 }[name] ?? 800 });
    await run(page);
    await settle(page);
    await page.screenshot({ path: `${out}/${name}-${theme}.png` });
    await context.close();
    console.log(`${name}-${theme}`);
  }
}

if (!only.length || only.includes("social")) {
  const context = await browser.newContext({ viewport: { width: 1280, height: 640 }, deviceScaleFactor: 1 });
  const page = await context.newPage();
  await page.goto(`${base}/social.html`);
  await settle(page);
  await page.screenshot({ path: `${out}/social-preview.png` });
  // The README logo: the app icon at 256 px.
  await page.setViewportSize({ width: 256, height: 256 });
  await page.setContent(`<style>html,body{margin:0;background:transparent}</style><img src="${base}/@fs${resolve(here, "../src-tauri/icons/icon.svg")}" width="256" height="256">`);
  await page.waitForLoadState("networkidle");
  await page.screenshot({ path: `${out}/logo.png`, omitBackground: true });
  await context.close();
  console.log("social-preview, logo");
}

await browser.close();
await server.close();
