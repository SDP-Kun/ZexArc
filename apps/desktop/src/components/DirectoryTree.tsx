import { useEffect, useState } from "react";

import { useT } from "../i18n";
import type { TreeNode } from "../lib/tree";
import { ChevronIcon, FolderIcon } from "./icons";

interface DirectoryTreeProps {
  root: TreeNode;
  rootLabel: string;
  currentDir: string;
  onSelect: (path: string) => void;
}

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

interface TreeItemProps {
  node: TreeNode;
  label: string;
  depth: number;
  currentDir: string;
  expanded: Set<string>;
  onToggle: (path: string) => void;
  onSelect: (path: string) => void;
}

function TreeItem({
  node,
  label,
  depth,
  currentDir,
  expanded,
  onToggle,
  onSelect,
}: TreeItemProps) {
  const t = useT();
  const hasChildren = node.dirs.length > 0;
  const open = expanded.has(node.path);
  const current = currentDir === node.path;

  return (
    <li className="zx-tree__branch">
      <div
        className={`zx-tree__row${current ? " zx-tree__row--current" : ""}`}
        style={{ paddingLeft: `${8 + depth * 14}px` }}
      >
        {hasChildren ? (
          <button
            type="button"
            className={`zx-tree__twisty${
              open ? " zx-tree__twisty--open" : ""
            }`}
            aria-expanded={open}
            aria-label={
              open
                ? t("view.collapse", { name: label })
                : t("view.expand", { name: label })
            }
            onClick={() => onToggle(node.path)}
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
          onClick={() => onSelect(node.path)}
        >
          <FolderIcon />
          <span className="zx-tree__name">{label}</span>
        </button>
      </div>

      {hasChildren && open && (
        <ul className="zx-tree__children">
          {node.dirs.map((child) => (
            <TreeItem
              key={child.path}
              node={child}
              label={child.name}
              depth={depth + 1}
              currentDir={currentDir}
              expanded={expanded}
              onToggle={onToggle}
              onSelect={onSelect}
            />
          ))}
        </ul>
      )}
    </li>
  );
}

/** 左侧 220px 目录树；只渲染目录节点。 */
export function DirectoryTree({
  root,
  rootLabel,
  currentDir,
  onSelect,
}: DirectoryTreeProps) {
  const t = useT();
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
      <ul className="zx-tree__children zx-tree__children--root">
        <TreeItem
          node={root}
          label={rootLabel}
          depth={0}
          currentDir={currentDir}
          expanded={expanded}
          onToggle={toggle}
          onSelect={onSelect}
        />
      </ul>
    </aside>
  );
}
