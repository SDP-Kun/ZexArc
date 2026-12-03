import { useMemo } from "react";

import type { Entry } from "../lib/types";
import { buildTree, listAt, type TreeNode } from "../lib/tree";
import type { ViewMode } from "../lib/viewMode";
import { Breadcrumbs } from "./Breadcrumbs";
import { DirectoryTree } from "./DirectoryTree";
import { FileTable } from "./FileTable";

interface ArchiveViewProps {
  entries: Entry[];
  archiveName: string;
  viewMode: ViewMode;
  currentDir: string;
  onNavigate: (path: string) => void;
  onOpenEntry: (entry: Entry) => void;
  onExtractEntry: (entry: Entry) => void;
}

/**
 * 目录行只用于展示与导航；大小、时间等元数据按目录约定显示为破折号，
 * 因此用占位条目送入文件表。大小留空而不是填 0：类型上与「未知大小」
 * 一致，`FileTable` / `StatusBar` 都按 `is_dir` 短路显示破折号。
 */
function directoryRow(node: TreeNode): Entry {
  return {
    path: node.path,
    size: null,
    compressed: null,
    mtime: null,
    mtime_kind: "unix",
    is_dir: true,
    encrypted: false,
  };
}

/** 归档主视图：树形侧栏或单栏面包屑，两种模式共享同一个 `currentDir`。 */
export function ArchiveView({
  entries,
  archiveName,
  viewMode,
  currentDir,
  onNavigate,
  onOpenEntry,
  onExtractEntry,
}: ArchiveViewProps) {
  const root = useMemo(() => buildTree(entries), [entries]);
  const visible = useMemo(() => listAt(root, currentDir), [root, currentDir]);

  const rows = useMemo(
    () => [...visible.dirs.map(directoryRow), ...visible.files],
    [visible],
  );

  if (viewMode === "tree") {
    return (
      <div className="zx-archive zx-archive--tree">
        <DirectoryTree
          root={root}
          rootLabel={archiveName}
          currentDir={currentDir}
          onSelect={onNavigate}
        />
        <div className="zx-archive__pane">
          <FileTable
            entries={rows}
            onOpenDir={onNavigate}
            onOpenEntry={onOpenEntry}
            onExtractEntry={onExtractEntry}
          />
        </div>
      </div>
    );
  }

  return (
    <div className="zx-archive zx-archive--browser">
      <Breadcrumbs
        archiveName={archiveName}
        currentDir={currentDir}
        onNavigate={onNavigate}
      />
      <div className="zx-archive__pane">
        <FileTable
          entries={rows}
          onOpenDir={onNavigate}
          onOpenEntry={onOpenEntry}
          onExtractEntry={onExtractEntry}
        />
      </div>
    </div>
  );
}
