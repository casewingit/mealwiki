import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  server: {
    port: 5174,
    proxy: {
      "/__document": { target: "http://127.0.0.1:8000", rewrite: path => path.replace(/^\/__document/, "") },
      "/api": "http://127.0.0.1:8000",
      "/og-card.svg": "http://127.0.0.1:8000",
    },
  },
});
