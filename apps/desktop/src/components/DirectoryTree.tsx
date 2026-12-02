import { useVirtualizer } from "@tanstack/react-virtual";
import { useEffect, useMemo, useRef, useState } from "react";

import { useT } from "../i18n";
import { flattenVisible, type TreeNode } from "../lib/tree";
import { computeWindow } from "./FileTable";
import { ChevronIcon, FolderIcon } from "./icons";
import { useViewportHeight } from "./useViewportHeight";

interface DirectoryTreeProps {
  root: TreeNode;
  rootLabel: string;
  currentDir: string;
  onSelect: (path: string) => void;
}

/** 目录树固定行高（px），与 CSS 中的 `.zx-tree__row` 保持一致。 */
export const TREE_ROW_HEIGHT = 28;
/** 视口上下各多渲染的行数，与 `FileTable` 保持一致。 */
export const TREE_OVERSCAN = 12;

/** 根、当前目录及其祖先，保证当前选择在树中可见。 */
function defaultExpanded(root: TreeNode, currentDir: string): Set<string> {
  const expanded = new Set<string>();

  let current = "";
  expanded.add(current);
  for (const segment of currentDir.split("/")) {
    if (segment === "") {
      continue;
    }
    current = current === "" ? segment : `${current}/${segment}`;
    expanded.add(current);
  }

  // 默认展开根与第一层。
  for (const dir of root.dirs) {
    expanded.add(dir.path);
  }

  return expanded;
}

interface TreeRowProps {
  node: TreeNode;
  label: string;
  depth: number;
  current: boolean;
  open: boolean;
  top: number;
  height: number;
  onToggle: () => void;
  onSelect: () => void;
}

function TreeRow({
  node,
  label,
  depth,
  current,
  open,
  top,
  height,
  onToggle,
  onSelect,
}: TreeRowProps) {
  const t = useT();
  const hasChildren = node.dirs.length > 0;

  return (
    <div
      className={`zx-tree__row${current ? " zx-tree__row--current" : ""}`}
      data-tree-row={node.path}
      style={{
        height: `${height}px`,
        transform: `translateY(${top}px)`,
        paddingLeft: `${8 + depth * 14}px`,
      }}
    >
      {hasChildren ? (
        <button
          type="button"
          className={`zx-tree__twisty${open ? " zx-tree__twisty--open" : ""}`}
          aria-expanded={open}
          aria-label={
            open
              ? t("view.collapse", { name: label })
              : t("view.expand", { name: label })
          }
          onClick={onToggle}
        >
          <ChevronIcon />
        </button>
      ) : (
        <span className="zx-tree__twisty-space" aria-hidden="true" />
      )}

      <button
        type="button"
        className="zx-tree__label"
        title={node.path === "" ? label : node.path}
        aria-current={current ? "location" : undefined}
        onClick={onSelect}
      >
        <FolderIcon />
        <span className="zx-tree__name">{label}</span>
      </button>
    </div>
  );
}

/**
 * 左侧 220px 目录树；只渲染目录节点。
 *
 * 展开状态先扁平化为可见行，再交给 `@tanstack/react-virtual` 只挂载视口
 * 附近的行，避免大量目录展开时把整棵树写进 DOM。
 */
export function DirectoryTree({
  root,
  rootLabel,
  currentDir,
  onSelect,
}: DirectoryTreeProps) {
  const t = useT();
  const scrollRef = useRef<HTMLDivElement>(null);
  const viewportHeight = useViewportHeight(scrollRef);
  const [expanded, setExpanded] = useState<Set<string>>(() =>
    defaultExpanded(root, currentDir),
  );

  // 打开新归档时重建默认展开状态；root 只在条目变化时换新对象。
  useEffect(() => {
    setExpanded(defaultExpanded(root, currentDir));
    // currentDir 在切换归档时一并复位，不随导航重置展开状态。
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [root]);

  // 从面包屑或另一种视图切换过来时，把当前目录的祖先展开。
  useEffect(() => {
    setExpanded((previous) => {
      const next = new Set(previous);
      let current = "";
      next.add(current);
      for (const segment of currentDir.split("/")) {
        if (segment === "") {
          continue;
        }
        current = current === "" ? segment : `${current}/${segment}`;
        next.add(current);
      }
      return next;
    });
  }, [currentDir]);

  const rows = useMemo(
    () => flattenVisible(root, expanded),
    [root, expanded],
  );

  const rowVirtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => TREE_ROW_HEIGHT,
    overscan: TREE_OVERSCAN,
  });

  const limits = computeWindow(
    rows.length,
    TREE_ROW_HEIGHT,
    viewportHeight,
    TREE_OVERSCAN,
  );
  const maxRows = limits.end - limits.start;
  const virtualItems = rowVirtualizer.getVirtualItems().slice(0, maxRows);

  const toggle = (path: string) => {
    setExpanded((previous) => {
      const next = new Set(previous);
      if (next.has(path)) {
        next.delete(path);
      } else {
        next.add(path);
      }
      return next;
    });
  };

  return (
    <aside className="zx-tree" aria-label={t("view.tree")}>
      <div className="zx-tree__viewport" ref={scrollRef}>
        <div
          className="zx-tree__canvas"
          style={{ height: `${rowVirtualizer.getTotalSize()}px` }}
        >
          {virtualItems.map((virtualRow) => {
            const row = rows[virtualRow.index];
            if (row === undefined) {
              return null;
            }
            const { node, depth } = row;

            return (
              <TreeRow
                key={virtualRow.key}
                node={node}
                label={node.path === "" ? rootLabel : node.name}
                depth={depth}
                current={currentDir === node.path}
                open={expanded.has(node.path)}
                top={virtualRow.start}
                height={virtualRow.size}
                onToggle={() => toggle(node.path)}
                onSelect={() => onSelect(node.path)}
              />
            );
          })}
        </div>
      </div>
    </aside>
  );
}
