import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

// Tauri 通过固定端口连接开发服务器；strictPort 避免端口被占用时静默漂移。
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  test: {
    environment: "jsdom",
    setupFiles: "./src/test-setup.ts",
  },
});
