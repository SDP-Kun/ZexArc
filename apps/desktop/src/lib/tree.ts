import type { Entry } from "./types";

/**
 * 目录树节点。
 *
 * `path` 用 `/` 连接各段，根节点为 `''`；`files` 只包含直接位于该目录下的
 * 文件条目，与目录同名的文件不会合并进 `dirs`。
 */
export interface TreeNode {
  name: string;
  path: string;
  dirs: TreeNode[];
  files: Entry[];
}

/** 目录 → 节点索引；`buildTree` 构建时顺带保存，供 `listAt` O(1) 定位。 */
const directoryIndexes = new WeakMap<TreeNode, Map<string, TreeNode>>();

function splitPath(path: string): string[] {
  return path.split("/").filter((segment) => segment !== "");
}

function compareNames(a: string, b: string): number {
  return a.localeCompare(b, undefined, {
    numeric: true,
    sensitivity: "base",
  });
}

function byNodeName(a: TreeNode, b: TreeNode): number {
  return compareNames(a.name, b.name);
}

/** 文件在所属目录中的显示名；路径已按 `/` 拆分。 */
function entryName(entry: Entry): string {
  const segments = splitPath(entry.path);
  return segments[segments.length - 1] ?? entry.path;
}

function byEntryName(a: Entry, b: Entry): number {
  return compareNames(entryName(a), entryName(b));
}

/**
 * 把扁平条目列表构建为目录树。
 *
 * 单次遍历，路径的每一段最多创建一次节点；隐式目录（只有文件路径、没有目录
 * 条目）也会生成节点。10 万条目下的复杂度为 O(n · 路径深度)，不会对每个
 * 目录重复扫描整个列表。
 */
export function buildTree(entries: Entry[]): TreeNode {
  const root: TreeNode = { name: "", path: "", dirs: [], files: [] };
  const directories = new Map<string, TreeNode>([["", root]]);

  const ensureDir = (segments: string[]): TreeNode => {
    let path = "";
    let node = root;

    for (const segment of segments) {
      path = path === "" ? segment : `${path}/${segment}`;
      let child = directories.get(path);
      if (child === undefined) {
        child = { name: segment, path, dirs: [], files: [] };
        directories.set(path, child);
        node.dirs.push(child);
      }
      node = child;
    }

    return node;
  };

  for (const item of entries) {
    const segments = splitPath(item.path);
    if (segments.length === 0) {
      continue;
    }

    if (item.is_dir) {
      ensureDir(segments);
    } else {
      const parent = ensureDir(segments.slice(0, -1));
      const normalized = segments.join("/");
      // 后端已规范化路径；这里只兜底非规范输入，避免右键解压回传带空段的路径。
      parent.files.push(
        normalized === item.path ? item : { ...item, path: normalized },
      );
    }
  }

  directoryIndexes.set(root, directories);
  return root;
}

/** 目录不存在时返回空列表，避免调用方为过期路径写分支。 */
export function listAt(
  root: TreeNode,
  dir: string,
): { dirs: TreeNode[]; files: Entry[] } {
  const normalized = splitPath(dir).join("/");
  const node = directoryIndexes.get(root)?.get(normalized);

  if (node === undefined) {
    return { dirs: [], files: [] };
  }

  return {
    dirs: [...node.dirs].sort(byNodeName),
    files: [...node.files].sort(byEntryName),
  };
}

/** 扁平化后的一行：节点与缩进层级。 */
export interface VisibleTreeNode {
  node: TreeNode;
  depth: number;
}

/**
 * 按展开状态扁平化目录树，供虚拟化侧栏只渲染可见行。
 *
 * 根节点始终可见；只有 `expanded` 中的目录才继续展开其直接子目录。
 * 文件不属于侧栏，不参与扁平化。
 */
export function flattenVisible(
  root: TreeNode,
  expanded: ReadonlySet<string>,
): VisibleTreeNode[] {
  const visible: VisibleTreeNode[] = [];

  const visit = (node: TreeNode, depth: number) => {
    visible.push({ node, depth });
    if (!expanded.has(node.path)) {
      return;
    }
    for (const child of node.dirs) {
      visit(child, depth + 1);
    }
  };

  visit(root, 0);
  return visible;
}

/**
 * 右键解压时传给后端的路径。
 *
 * 目录追加结尾 `/`，让后端把同名文件与目录区分开：不带 `/` 的选择只匹配
 * 文件，带 `/` 的选择匹配目录自身及其全部子项。
 */
export function extractionSelection(
  entry: Pick<Entry, "path" | "is_dir">,
): string {
  if (!entry.is_dir) {
    return entry.path;
  }

  return `${entry.path.replace(/\/+$/, "")}/`;
}
