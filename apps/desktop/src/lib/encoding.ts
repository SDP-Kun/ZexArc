/**
 * 归档内文件名编码的界面取值。
 *
 * 与后端命令 slug（`service::parse_encoding_slug` / `ArchiveListing.encoding`）
 * 不同：设置值用 `utf8` / `shift_jis`，slug 用 `utf-8` / `shift-jis`，
 * 由 [`encodingSlug`] / [`encodingSettingFromSlug`] 互转。
 */
export type EncodingSetting =
  | "auto"
  | "utf8"
  | "gbk"
  | "big5"
  | "shift_jis"
  | "cp437";

/** 全部合法取值；设置读取的白名单。 */
export const ENCODING_SETTINGS: readonly EncodingSetting[] = [
  "auto",
  "utf8",
  "gbk",
  "big5",
  "shift_jis",
  "cp437",
];

/** 切换控件的一个选项：取值与展示文案的 i18n 键。 */
export interface EncodingOption {
  value: EncodingSetting;
  labelKey: string;
}

/** 切换控件与设置页共用的选项表（Auto + 5 种固定编码）。 */
export const ENCODING_OPTIONS: readonly EncodingOption[] = [
  { value: "auto", labelKey: "encoding.auto" },
  { value: "utf8", labelKey: "encoding.utf8" },
  { value: "gbk", labelKey: "encoding.gbk" },
  { value: "big5", labelKey: "encoding.big5" },
  { value: "shift_jis", labelKey: "encoding.shiftJis" },
  { value: "cp437", labelKey: "encoding.cp437" },
];

/** 设置值 → 后端命令 slug；`"auto"` 原样传给命令层表示不覆盖。 */
export function encodingSlug(setting: EncodingSetting): string {
  switch (setting) {
    case "utf8":
      return "utf-8";
    case "shift_jis":
      return "shift-jis";
    default:
      return setting;
  }
}

/**
 * 后端 `ArchiveListing.encoding` slug → 设置值；未知 slug 回退 `fallback`
 * （默认 `"auto"`）。覆盖生效时调用方应把当前 hint 作为 `fallback`，
 * 未知回显不能谎称用户选了 Auto。
 */
export function encodingSettingFromSlug(
  slug: string,
  fallback: EncodingSetting = "auto",
): EncodingSetting {
  switch (slug) {
    case "utf-8":
      return "utf8";
    case "shift-jis":
      return "shift_jis";
    case "gbk":
    case "big5":
    case "cp437":
      return slug;
    default:
      return fallback;
  }
}

/**
 * slug → 展示文案的 i18n 键；未知 slug 返回 `null`，由调用方原样展示，
 * 不把未知编码伪装成某个已知编码。
 */
export function encodingLabelKey(slug: string): string | null {
  switch (slug) {
    case "auto":
      return "encoding.auto";
    case "utf-8":
      return "encoding.utf8";
    case "gbk":
      return "encoding.gbk";
    case "big5":
      return "encoding.big5";
    case "shift-jis":
      return "encoding.shiftJis";
    case "cp437":
      return "encoding.cp437";
    default:
      return null;
  }
}

/**
 * 切换控件当前选中的值。
 *
 * `hint` 是本次打开请求的覆盖，`listingEncoding` 是 `ArchiveListing.encoding`
 * 报告的实际使用编码：覆盖生效时后端回显覆盖值，据此回显用户的选择；
 * Auto 时列表报告的是自动探测结果（例如探测出 GBK），不代表用户选了 GBK，
 * 控件继续显示 Auto，不把探测结果冒充成手动覆盖。列表回显未知 slug 时
 * 回退 `hint` 而不是伪装成 Auto。
 */
export function currentEncodingSetting(
  hint: EncodingSetting,
  listingEncoding: string | null,
): EncodingSetting {
  if (hint === "auto") {
    return "auto";
  }
  return listingEncoding === null
    ? hint
    : encodingSettingFromSlug(listingEncoding, hint);
}
