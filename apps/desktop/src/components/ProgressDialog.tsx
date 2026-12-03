import { useEffect, useRef, useState } from "react";

import i18n, { useT } from "../i18n";
import { openFolder } from "../lib/commands";
import { passwordRetryKind } from "../lib/errors";
import { formatBytes } from "../lib/format";
import { useArchiveStore } from "../store/useArchiveStore";
import { PasswordPrompt } from "./PasswordPrompt";
import { useFocusTrap } from "./useFocusTrap";

/** 成功后自动关闭的等待时间。 */
const AUTO_CLOSE_MS = 3000;

/** 取 Windows / POSIX 路径的文件名。 */
function baseName(path: string): string {
  const index = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return index >= 0 ? path.slice(index + 1) : path;
}

/**
 * 解压进度对话框。
 *
 * 运行中显示归档名、百分比、速度与取消；成功后显示「打开文件夹」并在
 * 3 秒后自动关闭（鼠标悬停时暂停计时）；失败时保留窗口并显示本地化
 * 错误与重试。
 */
export function ProgressDialog() {
  const t = useT();
  const locale = i18n.language || "en";
  const containerRef = useFocusTrap();
  const task = useArchiveStore((state) => state.task);
  const progress = useArchiveStore((state) => state.progress);
  const archivePath = useArchiveStore((state) => state.archivePath);
  const cancelling = useArchiveStore((state) => state.status === "cancelling");
  const cancel = useArchiveStore((state) => state.cancel);
  const retryTask = useArchiveStore((state) => state.retryTask);
  const dismissTask = useArchiveStore((state) => state.dismissTask);

  const [hovered, setHovered] = useState(false);
  const [speed, setSpeed] = useState(0);
  const speedSample = useRef<{ time: number; done: number } | null>(null);
  const remaining = useRef(AUTO_CLOSE_MS);
  const startedAt = useRef<number | null>(null);

  const isRunning = task?.status === "running";
  const isDone = task?.status === "done";
  const isError = task?.status === "error";

  // body 被移除时不会触发 mouseleave；在关闭对话框或开始新任务时复位悬停，
  // 避免上一次的 hover 状态让下一次成功对话框的自动关闭失效。
  useEffect(() => {
    if (task === null || task.status === "running") {
      setHovered(false);
    }
  }, [task]);

  // 新的完成状态重新给满 3 秒。
  useEffect(() => {
    if (isDone) {
      remaining.current = AUTO_CLOSE_MS;
    }
  }, [isDone, task?.dest]);

  // 悬停时暂停，离开后按剩余时间继续。
  useEffect(() => {
    if (!isDone || hovered) {
      if (startedAt.current !== null) {
        remaining.current -= performance.now() - startedAt.current;
        startedAt.current = null;
      }
      return;
    }

    startedAt.current = performance.now();
    const timer = window.setTimeout(() => {
      startedAt.current = null;
      dismissTask();
    }, Math.max(0, remaining.current));

    return () => {
      window.clearTimeout(timer);
      if (startedAt.current !== null) {
        remaining.current -= performance.now() - startedAt.current;
        startedAt.current = null;
      }
    };
  }, [isDone, hovered, dismissTask]);

  // 平均速度：从任务开始到最近一次进度事件。
  useEffect(() => {
    if (!isRunning) {
      speedSample.current = null;
      setSpeed(0);
      return;
    }

    const done = progress?.done ?? 0;
    if (speedSample.current === null) {
      speedSample.current = { time: performance.now(), done };
      return;
    }

    const elapsed = (performance.now() - speedSample.current.time) / 1000;
    if (elapsed >= 0.25) {
      setSpeed((done - speedSample.current.done) / elapsed);
    }
  }, [isRunning, progress?.done]);

  if (task === null) {
    return null;
  }

  const total = progress?.total ?? 0;
  const done = progress?.done ?? 0;
  // total 为 0 表示没有任何条目声明了已知大小（例如单文件压缩流）；
  // 此时没有可信的分母，运行中改用不确定进度条，不显示百分比。
  const indeterminate = isRunning && total === 0;
  const percent = isDone
    ? 100
    : total > 0
      ? Math.min(99, Math.max(0, Math.floor((done / total) * 100)))
      : 0;
  const fileName = archivePath === null ? "" : baseName(archivePath);
  const heading = isRunning
    ? t("progress.extracting")
    : isDone
      ? t("progress.done")
      : t("progress.failed");
  const errorKind = task.error?.kind ?? "Io";
  // 重试表（`passwordRetryKind` 是唯一事实源）：PasswordRequired /
  // WrongPassword 内联要密码并带密码重试；Corrupt 绝不给密码框——自带口令
  // 验证信号的格式（ZIP AE-2、RAR5）报 Corrupt 时密码已被证明正确，再问
  // 密码只会浪费时间并掩盖「重新下载」这个真正的修复；无信号格式的错密与
  // 损坏不可区分，统一走 WrongPassword。
  const needsPassword =
    isError && task.error !== null && passwordRetryKind(task.error) !== null;

  return (
    <div className="zx-modal" role="presentation">
      <section
        ref={containerRef}
        className="zx-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="zx-progress-title"
        onMouseEnter={() => setHovered(true)}
        onMouseLeave={() => setHovered(false)}
      >
        <header className="zx-dialog__header">
          <h2 className="zx-dialog__title" id="zx-progress-title">
            {heading}
          </h2>
          {fileName !== "" && (
            <p className="zx-dialog__file" title={fileName}>
              {fileName}
            </p>
          )}
        </header>

        {isRunning && (
          <>
            <div
              className={`zx-progress${indeterminate ? " zx-progress--indeterminate" : ""}`}
              role="progressbar"
              aria-label={t("progress.label")}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={indeterminate ? undefined : percent}
            >
              <span
                className="zx-progress__fill"
                style={indeterminate ? undefined : { width: `${percent}%` }}
              />
            </div>
            <div className="zx-dialog__meta">
              {!indeterminate && (
                <span className="zx-dialog__percent">{percent}%</span>
              )}
              {speed > 0 && (
                <span>
                  {t("progress.speed", {
                    speed: formatBytes(speed, locale),
                  })}
                </span>
              )}
            </div>
            <footer className="zx-dialog__actions">
              <button
                type="button"
                className="zx-button"
                disabled={cancelling}
                onClick={() => void cancel()}
              >
                {t("common.cancel")}
              </button>
            </footer>
          </>
        )}

        {isDone && (
          <>
            <p className="zx-dialog__hint">{t("progress.doneHint")}</p>
            <footer className="zx-dialog__actions">
              <button
                type="button"
                className="zx-button"
                onClick={dismissTask}
              >
                {t("common.close")}
              </button>
              <button
                type="button"
                className="zx-button zx-button--primary"
                onClick={() => {
                  void openFolder(task.dest).catch(() => undefined);
                }}
              >
                {t("progress.openFolder")}
              </button>
            </footer>
          </>
        )}

        {isError && (
          <>
            <p className="zx-dialog__error" role="alert">
              {t(`errors.${errorKind}`)}
            </p>
            {errorKind === "Corrupt" && (
              <p className="zx-dialog__hint">{t("errors.CorruptHint")}</p>
            )}
            {errorKind === "WrongPassword" && (
              /* 无口令验证信号的格式把「密码正确 + 密文损坏」也报成密码
                  错误，这里给出出口，避免用户困在密码重试循环里。 */
              <p className="zx-dialog__hint">{t("errors.WrongPasswordHint")}</p>
            )}
            {task.error?.entry !== null &&
              task.error?.entry !== undefined && (
                <p className="zx-dialog__entry" title={task.error.entry}>
                  {task.error.entry}
                </p>
              )}
            {needsPassword && (
              <PasswordPrompt
                onSubmit={(password) => {
                  void retryTask(password);
                }}
              />
            )}
            <footer className="zx-dialog__actions">
              <button
                type="button"
                className="zx-button"
                onClick={dismissTask}
              >
                {t("common.close")}
              </button>
              {!needsPassword && (
                <button
                  type="button"
                  className="zx-button zx-button--primary"
                  onClick={() => void retryTask()}
                >
                  {t("common.retry")}
                </button>
              )}
            </footer>
          </>
        )}
      </section>
    </div>
  );
}
