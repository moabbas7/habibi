import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

const here = (p: string) => decodeURIComponent(new URL(p, import.meta.url).pathname);

// The showcase (README images and video): the real UI with a mocked backend
// and fictional data. Development only, never bundled into the app, whose
// build is vite.config.ts with index.html as its only entry.
export default defineConfig({
  root: here("showcase"),
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 1421, strictPort: true },
  preview: { port: 1421, strictPort: true },
  build: {
    target: "es2022",
    outDir: "../../target/showcase",
    emptyOutDir: true,
    rollupOptions: { input: { index: here("showcase/index.html"), social: here("showcase/social.html") } },
  },
});
