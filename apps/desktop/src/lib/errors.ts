import type { ArchiveErrorDto } from "./types";

/** 允许带密码重试的错误类别。 */
export type PasswordRetryKind = "PasswordRequired" | "WrongPassword";

/**
 * 判断错误是否值得再要一次密码（重试表：`PasswordRequired` /
 * `WrongPassword` 允许带密码重试；`Corrupt` 等一律不给密码框）。
 *
 * 重试表的唯一事实源：打开归档（`useArchiveStore.openArchive`）、条目打开
 * （`App.openPlainEntry` 等）与解压任务（`ProgressDialog`）三处的密码分流
 * 都用它，表格变化只改这里，不允许各处内联复制。
 */
export function passwordRetryKind(
  dto: ArchiveErrorDto,
): PasswordRetryKind | null {
  if (dto.kind === "PasswordRequired" || dto.kind === "WrongPassword") {
    return dto.kind;
  }
  return null;
}
