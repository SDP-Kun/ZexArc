/** 字节单位；只做到 GB，超出后继续用 GB 表示。 */
const BYTE_UNITS = ["B", "KB", "MB", "GB"] as const;

const DASH = "—";

/**
 * 把字节数格式化为 B / KB / MB / GB。
 *
 * B 不带小数；KB 以上保留一位小数，小数分隔符交给 `Intl.NumberFormat`
 * 按 locale 决定（英文句点、部分语言逗号）。
 */
export function formatBytes(bytes: number, locale: string): string {
  if (!Number.isFinite(bytes)) {
    return DASH;
  }

  const sign = bytes < 0 ? "-" : "";
  let value = Math.abs(bytes);
  let unitIndex = 0;

  while (value >= 1024 && unitIndex < BYTE_UNITS.length - 1) {
    value /= 1024;
    unitIndex += 1;
  }

  const fractionDigits = unitIndex === 0 ? 0 : 1;
  const formatted = new Intl.NumberFormat(locale, {
    minimumFractionDigits: fractionDigits,
    maximumFractionDigits: fractionDigits,
  }).format(value);

  return `${sign}${formatted} ${BYTE_UNITS[unitIndex]}`;
}

/**
 * 把 Unix 秒时间戳格式化为本地日期时间（24 小时制）。
 * `null` 或无有效时间时返回破折号。
 */
export function formatTime(
  unixSeconds: number | null,
  locale: string,
): string {
  if (unixSeconds === null || !Number.isFinite(unixSeconds)) {
    return DASH;
  }

  const date = new Date(unixSeconds * 1000);
  if (Number.isNaN(date.getTime())) {
    return DASH;
  }

  return new Intl.DateTimeFormat(locale, {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  }).format(date);
}
