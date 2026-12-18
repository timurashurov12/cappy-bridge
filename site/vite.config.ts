import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

// GitHub Pages отдаёт сайт по адресу /cappy-bridge/.
export default defineConfig({
  base: "/cappy-bridge/",
  plugins: [react(), tailwindcss()],
});
