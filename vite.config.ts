import { defineConfig, Plugin } from "vite";
import vue from "@vitejs/plugin-vue";
import tailwindcss from "@tailwindcss/vite";
import vueDevTools from 'vite-plugin-vue-devtools'
import svgLoader from 'vite-svg-loader'
import { readdirSync, rmSync } from 'node:fs'
import { join } from 'node:path'
// @ts-expect-error process is a nodejs global
const host = process.env.TAURI_DEV_HOST;

function removeStandingPngs(): Plugin {
  return {
    name: 'remove-standing-pngs',
    apply: 'build',
    closeBundle() {
      const standingDir = join('dist', 'characters', 'standing')
      for (const file of readdirSync(standingDir)) {
        if (file.endsWith('.png') && !file.startsWith('placeholder_character')) {
          rmSync(join(standingDir, file))
        }
      }
    },
  }
}

// https://vite.dev/config/
export default defineConfig(async () => ({
  plugins: [vue(), tailwindcss(), vueDevTools(), svgLoader(), removeStandingPngs()],

  build: {
    rollupOptions: {
      input: {
        main: "index.html",
        "thumbnail-renderer": "thumbnail-renderer.html",
      },
    },
  },

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1421,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
