import { useEffect, useRef, useState } from "react";

import { useT } from "../i18n";
import { appWindow } from "../lib/window";

type AppWindow = NonNullable<ReturnType<typeof appWindow>>;

/** 与 `@tauri-apps/api/window` 内部的 `ResizeDirection` 保持一致。 */
type ResizeDirection =
  | "East"
  | "North"
  | "NorthEast"
  | "NorthWest"
  | "South"
  | "SouthEast"
  | "SouthWest"
  | "West";

/** 8 个方向与 CSS 类名后缀；顺序与视觉位置一致。 */
const RESIZE_DIRECTIONS: readonly {
  direction: ResizeDirection;
  className: string;
}[] = [
  { direction: "North", className: "n" },
  { direction: "NorthEast", className: "ne" },
  { direction: "East", className: "e" },
  { direction: "SouthEast", className: "se" },
  { direction: "South", className: "s" },
  { direction: "SouthWest", className: "sw" },
  { direction: "West", className: "w" },
  { direction: "NorthWest", className: "nw" },
];

/** 取 Windows / POSIX 路径的文件名。 */
function baseName(path: string): string {
  const normalized = path.replace(/[\\/]+$/, "");
  const index = Math.max(
    normalized.lastIndexOf("/"),
    normalized.lastIndexOf("\\"),
  );
  return index >= 0 ? normalized.slice(index + 1) : normalized;
}

function withWindow(action: (win: AppWindow) => Promise<void>): void {
  const win = appWindow();
  if (win !== null) {
    void action(win).catch(() => undefined);
  }
}

function MinimizeIcon() {
  return (
    <svg
      viewBox="0 0 12 12"
      width="12"
      height="12"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.2"
      strokeLinecap="round"
      aria-hidden="true"
    >
      <path d="M2.25 6h7.5" />
    </svg>
  );
}

function MaximizeIcon() {
  return (
    <svg
      viewBox="0 0 12 12"
      width="11"
      height="11"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.2"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <rect x="2.25" y="2.25" width="7.5" height="7.5" rx="0.75" />
    </svg>
  );
}

function RestoreIcon() {
  return (
    <svg
      viewBox="0 0 12 12"
      width="11"
      height="11"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.2"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M4 2.25h5.75V8H4V2.25Z" />
      <path d="M8 8v1.75H2.25V4H4" />
    </svg>
  );
}

function CloseIcon() {
  return (
    <svg
      viewBox="0 0 12 12"
      width="12"
      height="12"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.2"
      strokeLinecap="round"
      aria-hidden="true"
    >
      <path d="m2.5 2.5 7 7M9.5 2.5l-7 7" />
    </svg>
  );
}

/**
 * 自绘标题栏。
 *
 * 关闭时若有运行中的任务，先弹确认框；确认后取消任务再关窗。拖动由
 * `data-tauri-drag-region` 交给 Tauri，双击在这里用 `toggleMaximize()` 处理。
 *
 * 双击的处理要注意：Tauri 注入的 drag-region 脚本也会在 document 上响应
 * `mousedown` 的 `detail === 2` 并调用 `internal_toggle_maximize`。我们在
 * 第二次 mousedown 时阻止冒泡，只让下面的 `onDoubleClick` 切换一次，避免
 * 原生与 JS 各切一次互相抵消。
 */
export function TitleBar({
  archivePath,
  running = false,
  onCancelRunning,
}: {
  /** 当前归档路径；`null` 表示未打开归档。 */
  archivePath: string | null;
  /** 解压任务是否正在运行。 */
  running?: boolean;
  /** 确认关闭时取消运行中的任务。 */
  onCancelRunning?: () => void | Promise<void>;
}) {
  const t = useT();
  const [maximized, setMaximized] = useState(false);
  const [confirmingClose, setConfirmingClose] = useState(false);
  const runningRef = useRef(running);
  const closingRef = useRef(false);

  useEffect(() => {
    runningRef.current = running;
  }, [running]);

  useEffect(() => {
    const win = appWindow();
    if (win === null) {
      return;
    }

    let disposed = false;
    const unlisteners: (() => void)[] = [];

    const track = (subscription: Promise<() => void>) => {
      void subscription
        .then((stop) => {
          if (disposed) {
            stop();
          } else {
            unlisteners.push(stop);
          }
        })
        .catch(() => undefined);
    };

    const sync = () => {
      void win
        .isMaximized()
        .then((value) => {
          if (!disposed) {
            setMaximized(value);
          }
        })
        .catch(() => undefined);
    };

    sync();
    track(win.onResized(sync));
    // 无边框窗口没有原生标题栏，Alt+F4 / 任务栏关闭同样走确认流程。
    track(
      win.onCloseRequested((event) => {
        if (closingRef.current) {
          return;
        }
        if (runningRef.current) {
          event.preventDefault();
          setConfirmingClose(true);
        }
      }),
    );

    return () => {
      disposed = true;
      for (const stop of unlisteners) {
        stop();
      }
    };
  }, []);

  const title =
    archivePath === null
      ? "ZexArch"
      : `${baseName(archivePath)} — ZexArch`;

  const toggleMaximize = () => {
    setMaximized((current) => !current);
    withWindow((win) => win.toggleMaximize());
  };

  const closeWindow = () => withWindow((win) => win.close());

  const requestClose = () => {
    if (running) {
      setConfirmingClose(true);
      return;
    }
    closeWindow();
  };

  const confirmClose = async () => {
    setConfirmingClose(false);
    closingRef.current = true;
    try {
      await onCancelRunning?.();
    } finally {
      closeWindow();
    }
  };

  return (
    <>
      <header
        className={`zx-titlebar${maximized ? " zx-titlebar--maximized" : ""}`}
      >
        <div className="zx-titlebar__brand">
          <img
            className="zx-titlebar__icon"
            src="/app-icons/parcel/16x16.png"
            srcSet="/app-icons/parcel/16x16.png 1x, /app-icons/parcel/24x24.png 1.5x"
            width="16"
            height="16"
            alt=""
            draggable={false}
          />
          <span
            className="zx-titlebar__title"
            title={archivePath ?? undefined}
          >
            {title}
          </span>
        </div>

        <div
          className="zx-titlebar__drag"
          data-tauri-drag-region
          onMouseDown={(event) => {
            if (event.button === 0 && event.detail === 2) {
              event.stopPropagation();
            }
          }}
          onDoubleClick={toggleMaximize}
        />

        <div className="zx-titlebar__controls">
          <button
            type="button"
            className="zx-titlebar__btn"
            aria-label={t("titlebar.minimize")}
            title={t("titlebar.minimize")}
            onClick={() => withWindow((win) => win.minimize())}
          >
            <MinimizeIcon />
          </button>
          <button
            type="button"
            className="zx-titlebar__btn"
            aria-label={
              maximized ? t("titlebar.restore") : t("titlebar.maximize")
            }
            title={maximized ? t("titlebar.restore") : t("titlebar.maximize")}
            onClick={toggleMaximize}
          >
            {maximized ? <RestoreIcon /> : <MaximizeIcon />}
          </button>
          <button
            type="button"
            className="zx-titlebar__btn zx-titlebar__btn--close"
            aria-label={t("titlebar.close")}
            title={t("titlebar.close")}
            onClick={requestClose}
          >
            <CloseIcon />
          </button>
        </div>
      </header>

      {confirmingClose && (
        <div className="zx-modal zx-modal--top" role="presentation">
          <section
            className="zx-dialog"
            role="dialog"
            aria-modal="true"
            aria-labelledby="zx-close-running-title"
          >
            <header className="zx-dialog__header">
              <h2 className="zx-dialog__title" id="zx-close-running-title">
                {t("titlebar.closeRunningTitle")}
              </h2>
            </header>
            <p className="zx-dialog__hint">{t("titlebar.closeRunningBody")}</p>
            <footer className="zx-dialog__actions">
              <button
                type="button"
                className="zx-button"
                onClick={() => setConfirmingClose(false)}
              >
                {t("common.cancel")}
              </button>
              <button
                type="button"
                className="zx-button zx-button--primary"
                onClick={() => void confirmClose()}
              >
                {t("titlebar.closeAnyway")}
              </button>
            </footer>
          </section>
        </div>
      )}

      {/* 最大化时不需要（也不应该）从边缘拖拽缩放。 */}
      {!maximized && <ResizeHandles />}
    </>
  );
}

/**
 * 窗口四边与四角的透明缩放手柄。
 *
 * 手柄只占 8px 边缘，容器本身 `pointer-events: none`，避免覆盖中间内容。
 */
export function ResizeHandles() {
  const startResize = (direction: ResizeDirection) => {
    withWindow((win) => win.startResizeDragging(direction));
  };

  return (
    <div className="zx-resize-layer" aria-hidden="true">
      {RESIZE_DIRECTIONS.map(({ direction, className }) => (
        <span
          key={direction}
          className={`zx-resize-handle zx-resize-handle--${className}`}
          data-resize-direction={direction}
          onMouseDown={(event) => {
            if (event.button === 0) {
              event.preventDefault();
              startResize(direction);
            }
          }}
        />
      ))}
    </div>
  );
}
