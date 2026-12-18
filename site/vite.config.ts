import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

declare const process: { env: Record<string, string | undefined> };

// GitHub Pages отдаёт сайт по адресу /cappy-bridge/; Cloudflare Pages — от корня (там задан BASE_PATH=/).
export default defineConfig({
  base: process.env.BASE_PATH ?? "/cappy-bridge/",
  plugins: [react(), tailwindcss()],
});
