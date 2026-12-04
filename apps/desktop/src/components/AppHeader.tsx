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
export function baseName(path: string): string {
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

function ArchiveMark() {
  return (
    <svg
      viewBox="0 0 16 16"
      width="15"
      height="15"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.35"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M2.25 5.25h11.5v8.5H2.25v-8.5Z" />
      <path d="M1.5 2.25h13v3h-13v-3Z" />
      <path d="M7 8h2v2.4H7V8Z" />
    </svg>
  );
}

function OpenIcon() {
  return (
    <svg
      viewBox="0 0 16 16"
      width="14"
      height="14"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M1.75 4.5c0-.55.45-1 1-1h3.1l1.4 1.5h5.4c.55 0 1 .45 1 1v1H1.75v-2.5Z" />
      <path d="M2.4 7h11.9l-1.5 6.25H3.9L2.4 7Z" />
    </svg>
  );
}

function ExtractIcon() {
  return (
    <svg
      viewBox="0 0 16 16"
      width="14"
      height="14"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M8 2v7.2" />
      <path d="M5.2 6.6 8 9.4l2.8-2.8" />
      <path d="M2.25 10.75v2.5h11.5v-2.5" />
    </svg>
  );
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
 * 合并后的标题栏 + 工具栏。
 *
 * 左侧品牌与打开/解压动作，中段是归档标题与拖拽区，右侧是窗口控件。
 * 关闭时若有运行中的任务，先弹确认框；拖动与双击最大化都由 Tauri 的
 * `data-tauri-drag-region` 原生处理。
 */
export function AppHeader({
  archivePath,
  running = false,
  onCancelRunning,
  showActions = true,
  canOpen = true,
  canExtract = false,
  onOpen,
  onExtract,
}: {
  /** 当前归档路径；`null` 表示未打开归档。 */
  archivePath: string | null;
  /** 解压任务是否正在运行。 */
  running?: boolean;
  /** 确认关闭时取消运行中的任务。 */
  onCancelRunning?: () => void | Promise<void>;
  /** 设置页只显示品牌与窗口控件，不显示打开/解压。 */
  showActions?: boolean;
  /** 打开动作是否可用；读取或解压期间禁用。 */
  canOpen?: boolean;
  /** 已打开归档且没有任务在跑时才允许解压。 */
  canExtract?: boolean;
  onOpen?: () => void;
  onExtract?: () => void;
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

  const title = archivePath === null ? null : baseName(archivePath);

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
        className={`zx-appheader${maximized ? " zx-appheader--maximized" : ""}`}
        data-tauri-drag-region="deep"
      >
        <div className="zx-brand">
          <span className="zx-brand__mark" aria-hidden="true">
            <ArchiveMark />
          </span>
          <span className="zx-brand__name">{t("brand.name")}</span>
        </div>

        {showActions && (
          <div className="zx-appheader__actions">
            <button
              type="button"
              className="zx-button"
              onClick={onOpen}
              disabled={!canOpen}
            >
              <OpenIcon />
              {t("common.open")}
            </button>
            <button
              type="button"
              className="zx-button zx-button--primary"
              onClick={onExtract}
              disabled={!canExtract}
            >
              <ExtractIcon />
              {t("common.extract")}
            </button>
          </div>
        )}

        {title !== null && (
          <span className="zx-appheader__title" title={archivePath ?? undefined}>
            {title}
          </span>
        )}

        <div className="zx-appheader__drag" />

        <div className="zx-appheader__controls">
          <button
            type="button"
            className="zx-appheader__btn"
            aria-label={t("titlebar.minimize")}
            title={t("titlebar.minimize")}
            onClick={() => withWindow((win) => win.minimize())}
          >
            <MinimizeIcon />
          </button>
          <button
            type="button"
            className="zx-appheader__btn"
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
            className="zx-appheader__btn zx-appheader__btn--close"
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
