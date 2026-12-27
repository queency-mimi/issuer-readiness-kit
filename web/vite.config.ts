// SPDX-License-Identifier: Apache-2.0
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

// The committed packs and the page renderer live outside web/ and are bundled at build time.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  base: "./",
  server: { fs: { allow: [".."] }, proxy: { "/api": "http://127.0.0.1:7100" } },
});
