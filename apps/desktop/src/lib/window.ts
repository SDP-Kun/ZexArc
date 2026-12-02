import { getCurrentWindow, type Window } from "@tauri-apps/api/window";

/**
 * 取当前窗口；在非 Tauri 环境（例如浏览器里跑测试或 Vite dev）返回 null。
 *
 * `getCurrentWindow()` 会读取 Tauri 注入的 `__TAURI_INTERNALS__`，缺失时
 * 同步抛错；标题栏应安静降级，而不是让整个界面挂掉。
 */
export function appWindow(): Window | null {
  try {
    return getCurrentWindow();
  } catch {
    return null;
  }
}
