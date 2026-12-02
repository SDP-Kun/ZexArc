/**
 * 需要用户确认后才能运行的归档内扩展名。
 *
 * 大小写不敏感；只比较最后一段的最后一个扩展名，`notes.exe.txt` 不算可执行。
 */
const EXECUTABLE_EXTENSIONS = new Set([
  "exe",
  "bat",
  "cmd",
  "com",
  "scr",
  "msi",
  "ps1",
  "vbs",
  // Windows 还会通过这些类型的默认处理器执行脚本 / 控制面板 / 快捷方式。
  "hta",
  "lnk",
  "js",
  "jse",
  "wsf",
  "wsh",
  "cpl",
  "msc",
  "pif",
  "application",
  "appref-ms",
  "reg",
  "vbe",
  "jar",
  "chm",
  "settingcontent-ms",
  "msix",
  "appx",
  "appxbundle",
  "msixbundle",
  "appinstaller",
]);

/** 取路径最后一段的文件名（归档路径固定使用 `/`，同时容忍 `\`）。 */
function fileName(path: string): string {
  const normalized = path.replace(/[\\/]+$/, "");
  const index = Math.max(
    normalized.lastIndexOf("/"),
    normalized.lastIndexOf("\\"),
  );
  return index >= 0 ? normalized.slice(index + 1) : normalized;
}

/**
 * 归档条目是否需要在运行前弹出确认框。
 *
 * 目录（以 `/` 结尾）与无扩展名文件一律返回 false；不存在的路径也按普通
 * 文件处理，由后端在解压阶段报错。
 */
export function isExecutableEntryPath(path: string): boolean {
  // 与后端一致：Windows 会忽略文件名末尾的空格和点。
  const name = fileName(path).replace(/[ .]+$/, "");
  const dot = name.lastIndexOf(".");
  if (dot < 0 || dot === name.length - 1) {
    return false;
  }

  return EXECUTABLE_EXTENSIONS.has(name.slice(dot + 1).toLowerCase());
}
