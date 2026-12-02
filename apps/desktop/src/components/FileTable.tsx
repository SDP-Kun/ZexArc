import { useVirtualizer } from "@tanstack/react-virtual";
import {
  useLayoutEffect,
  useRef,
  useState,
  type RefObject,
} from "react";

import i18n, { useT } from "../i18n";
import { formatBytes, formatTime } from "../lib/format";
import type { Entry } from "../lib/types";
import { ContextMenu } from "./ContextMenu";
import { FileIcon, FolderIcon } from "./icons";

/** 文件表固定行高（px），与设计 token `--zx-row-h` 保持一致。 */
export const ROW_HEIGHT = 32;
/** 视口上下各多渲染的行数。 */
export const OVERSCAN = 12;

/**
 * 计算视口内可同时渲染的行数上限。
 *
 * 虚拟化组件按滚动位置取窗口；这个纯函数从同样的行高、视口高度与
 * overscan 推出理论上限，组件把它用作实际渲染行数的硬上限。jsdom 量不到
 * 真实高度，测试通过它来固定 10 万条目时的 DOM 规模。
 */
export function computeWindow(
  itemCount: number,
  rowHeight: number,
  viewportHeight: number,
  overscan: number,
): { start: number; end: number } {
  if (itemCount <= 0 || rowHeight <= 0 || viewportHeight <= 0) {
    return { start: 0, end: 0 };
  }

  const visibleRows = Math.ceil(viewportHeight / rowHeight);
  const extraRows = Math.max(0, Math.floor(overscan));
  const end = Math.min(itemCount, visibleRows + extraRows * 2);

  return { start: 0, end };
}

/** 观察滚动容器高度；虚拟化计算与渲染上限共用同一个测量值。 */
function useViewportHeight(ref: RefObject<HTMLDivElement | null>): number {
  const [height, setHeight] = useState(0);

  useLayoutEffect(() => {
    const element = ref.current;
    if (element === null) {
      return;
    }

    const update = () => {
      setHeight(element.clientHeight);
    };

    update();

    if (typeof ResizeObserver === "undefined") {
      return;
    }

    const observer = new ResizeObserver(update);
    observer.observe(element);

    return () => {
      observer.disconnect();
    };
  }, [ref]);

  return height;
}

/** 取路径最后一段作为行内显示名（行只展示当前目录的直接子项）。 */
function baseName(path: string): string {
  const normalized = path.replace(/\/+$/, "");
  const slash = normalized.lastIndexOf("/");

  if (slash < 0) {
    return normalized;
  }

  return normalized.slice(slash + 1);
}

function ratioPercent(entry: Entry): number | null {
  if (entry.is_dir || entry.compressed === null || entry.size <= 0) {
    return null;
  }

  return Math.round((entry.compressed / entry.size) * 100);
}

function LockIcon() {
  return (
    <svg
      className="zx-row-lock"
      viewBox="0 0 12 12"
      width="11"
      height="11"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.3"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <rect x="2.25" y="5.25" width="7.5" height="5" rx="1" />
      <path d="M4 5.25v-1.5a2 2 0 0 1 4 0v1.5" />
    </svg>
  );
}

export function FileTable({
  entries,
  onOpenDir,
  onOpenEntry,
  onExtractEntry,
}: {
  entries: Entry[];
  /** 双击目录行时调用；未提供时忽略双击（树形视图不导航）。 */
  onOpenDir?: (path: string) => void;
  /** 双击文件行或右键菜单选择「打开」时调用。 */
  onOpenEntry?: (entry: Entry) => void;
  /** 右键菜单选择解压时调用；参数是光标下的条目。 */
  onExtractEntry?: (entry: Entry) => void;
}) {
  const t = useT();
  const locale = i18n.language || "en";
  const scrollRef = useRef<HTMLDivElement>(null);
  const viewportHeight = useViewportHeight(scrollRef);
  const [menu, setMenu] = useState<{
    x: number;
    y: number;
    entry: Entry;
  } | null>(null);

  const rowVirtualizer = useVirtualizer({
    count: entries.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: OVERSCAN,
  });

  const limits = computeWindow(
    entries.length,
    ROW_HEIGHT,
    viewportHeight,
    OVERSCAN,
  );
  const maxRows = limits.end - limits.start;
  const virtualItems = rowVirtualizer.getVirtualItems().slice(0, maxRows);

  return (
    <div
      className="zx-table"
      role="table"
      aria-rowcount={entries.length + 1}
      aria-colcount={5}
    >
      <div className="zx-table__header" role="rowgroup">
        <div
          className="zx-table__header-row"
          role="row"
          aria-rowindex={1}
        >
          <span className="zx-cell zx-cell--name" role="columnheader">
            {t("archive.name")}
          </span>
          <span className="zx-cell zx-cell--num" role="columnheader">
            {t("archive.size")}
          </span>
          <span className="zx-cell zx-cell--num" role="columnheader">
            {t("archive.compressed")}
          </span>
          <span
            className="zx-cell zx-cell--num zx-cell--ratio"
            role="columnheader"
          >
            {t("archive.ratio")}
          </span>
          <span className="zx-cell zx-cell--num" role="columnheader">
            {t("archive.modified")}
          </span>
        </div>
      </div>

      <div className="zx-table__viewport" ref={scrollRef}>
        {entries.length === 0 && (
          <div className="zx-table__empty">{t("view.emptyDir")}</div>
        )}
        <div
          className="zx-table__canvas"
          role="rowgroup"
          style={{ height: `${rowVirtualizer.getTotalSize()}px` }}
        >
          {virtualItems.map((virtualRow) => {
            const entry = entries[virtualRow.index];
            if (entry === undefined) {
              return null;
            }
            const name = baseName(entry.path);
            const ratio = ratioPercent(entry);

            return (
              <div
                key={virtualRow.key}
                className={`zx-table__row${
                  entry.is_dir ? " zx-table__row--dir" : ""
                }`}
                data-row={virtualRow.index}
                role="row"
                aria-rowindex={virtualRow.index + 2}
                onDoubleClick={() => {
                  if (entry.is_dir) {
                    onOpenDir?.(entry.path);
                  } else {
                    onOpenEntry?.(entry);
                  }
                }}
                onContextMenu={(event) => {
                  event.preventDefault();
                  setMenu({
                    x: event.clientX,
                    y: event.clientY,
                    entry,
                  });
                }}
                style={{
                  height: `${virtualRow.size}px`,
                  transform: `translateY(${virtualRow.start}px)`,
                }}
              >
                <span className="zx-cell zx-cell--name" role="cell">
                  {entry.is_dir ? <FolderIcon /> : <FileIcon />}
                  <span className="zx-name" title={entry.path}>
                    {name}
                    {entry.is_dir ? "/" : ""}
                  </span>
                  {entry.encrypted && (
                    <>
                      <LockIcon />
                      <span className="zx-visually-hidden">
                        {t("archive.encrypted")}
                      </span>
                    </>
                  )}
                </span>

                <span className="zx-cell zx-cell--num" role="cell">
                  {entry.is_dir ? "—" : formatBytes(entry.size, locale)}
                </span>

                <span className="zx-cell zx-cell--num" role="cell">
                  {entry.is_dir || entry.compressed === null
                    ? "—"
                    : formatBytes(entry.compressed, locale)}
                </span>

                <span
                  className="zx-cell zx-cell--num zx-cell--ratio"
                  role="cell"
                >
                  {ratio === null ? (
                    "—"
                  ) : (
                    <>
                      <span className="zx-ratio__track" aria-hidden="true">
                        <span
                          className="zx-ratio__fill"
                          style={{
                            width: `${Math.min(100, Math.max(0, ratio))}%`,
                          }}
                        />
                      </span>
                      <span className="zx-ratio__value">{ratio}%</span>
                    </>
                  )}
                </span>

                <span className="zx-cell zx-cell--num" role="cell">
                  {formatTime(entry.mtime, locale, entry.mtime_kind)}
                </span>
              </div>
            );
          })}
        </div>
      </div>

      {menu !== null && (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          ariaLabel={t("menu.label")}
          items={[
            ...(menu.entry.is_dir
              ? []
              : [
                  {
                    label: t("menu.open"),
                    onSelect: () => {
                      const entry = menu.entry;
                      setMenu(null);
                      onOpenEntry?.(entry);
                    },
                  },
                ]),
            {
              label: menu.entry.is_dir
                ? t("menu.extractFolder")
                : t("menu.extractItem"),
              onSelect: () => {
                const entry = menu.entry;
                setMenu(null);
                onExtractEntry?.(entry);
              },
            },
          ]}
          onClose={() => setMenu(null)}
        />
      )}
    </div>
  );
}
