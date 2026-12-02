import { describe, expect, it } from "vitest";

import type { Entry } from "./types";
import { buildTree, extractionSelection, flattenVisible, listAt } from "./tree";

function entry(path: string, isDir = false): Entry {
  return {
    path,
    size: isDir ? 0 : 12,
    compressed: isDir ? null : 6,
    mtime: null,
    mtime_kind: "unix",
    is_dir: isDir,
    encrypted: false,
  };
}

function names(nodes: { name: string }[]): string[] {
  return nodes.map((node) => node.name);
}

function paths(entries: Entry[]): string[] {
  return entries.map((item) => item.path);
}

describe("buildTree", () => {
  it("nests entries under their parent directories", () => {
    const root = buildTree([
      entry("a/", true),
      entry("a/one.txt"),
      entry("a/b/", true),
      entry("a/b/two.txt"),
      entry("root.txt"),
      entry("z/last.txt"),
    ]);

    expect(root.path).toBe("");
    expect(names(root.dirs)).toEqual(["a", "z"]);
    expect(paths(root.files)).toEqual(["root.txt"]);

    const a = root.dirs[0];
    expect(a.path).toBe("a");
    expect(names(a.dirs)).toEqual(["b"]);
    expect(paths(a.files)).toEqual(["a/one.txt"]);

    const b = a.dirs[0];
    expect(b.path).toBe("a/b");
    expect(paths(b.files)).toEqual(["a/b/two.txt"]);

    const z = root.dirs[1];
    expect(z.path).toBe("z");
    expect(paths(z.files)).toEqual(["z/last.txt"]);
  });

  it("creates directory nodes that have no explicit directory entry", () => {
    const root = buildTree([entry("implied/deep/file.txt")]);

    expect(names(root.dirs)).toEqual(["implied"]);
    expect(names(root.dirs[0].dirs)).toEqual(["deep"]);
    expect(paths(root.dirs[0].dirs[0].files)).toEqual([
      "implied/deep/file.txt",
    ]);
  });

  it("does not merge a file that shares a directory name", () => {
    const root = buildTree([entry("docs/", true), entry("docs")]);

    expect(names(root.dirs)).toEqual(["docs"]);
    expect(root.files).toHaveLength(1);
    expect(root.files[0].path).toBe("docs");
    expect(root.files[0].is_dir).toBe(false);

    const atRoot = listAt(root, "");
    expect(names(atRoot.dirs)).toEqual(["docs"]);
    expect(paths(atRoot.files)).toEqual(["docs"]);
  });

  it("ignores empty path segments", () => {
    const root = buildTree([entry("a//b.txt"), entry("c//", true)]);

    expect(names(root.dirs)).toEqual(["a", "c"]);
    expect(paths(listAt(root, "a").files)).toEqual(["a/b.txt"]);
    expect(names(listAt(root, "a/").dirs)).toEqual([]);
    expect(listAt(root, "a").files[0].path).toBe("a/b.txt");
  });

  it("skips entries without any usable path segment", () => {
    const root = buildTree([entry(""), entry("///")]);

    expect(root.dirs).toEqual([]);
    expect(root.files).toEqual([]);
  });

  it("handles 100k entries in one build", () => {
    const entries: Entry[] = [];
    for (let dir = 0; dir < 1000; dir += 1) {
      for (let file = 0; file < 100; file += 1) {
        entries.push(entry(`d${dir}/file${file}.bin`));
      }
    }

    const root = buildTree(entries);

    expect(root.dirs).toHaveLength(1000);
    expect(listAt(root, "d0").files).toHaveLength(100);
    expect(listAt(root, "d999").files).toHaveLength(100);
  });
});

describe("listAt", () => {
  const root = buildTree([
    entry("beta/", true),
    entry("alpha/", true),
    entry("zeta.txt"),
    entry("aardvark.txt"),
    entry("alpha/10.txt"),
    entry("alpha/2.txt"),
    entry("alpha/b/", true),
  ]);

  it("sorts directories before files, each by name", () => {
    const level = listAt(root, "");

    expect(names(level.dirs)).toEqual(["alpha", "beta"]);
    expect(paths(level.files)).toEqual(["aardvark.txt", "zeta.txt"]);
  });

  it("returns only direct children of the requested directory", () => {
    const level = listAt(root, "alpha");

    expect(names(level.dirs)).toEqual(["b"]);
    expect(paths(level.files)).toEqual(["alpha/2.txt", "alpha/10.txt"]);
  });

  it("normalizes the requested directory path", () => {
    expect(paths(listAt(root, "/alpha/").files)).toEqual([
      "alpha/2.txt",
      "alpha/10.txt",
    ]);
    expect(names(listAt(root, "///").dirs)).toEqual(["alpha", "beta"]);
  });

  it("returns empty lists for an unknown directory", () => {
    expect(listAt(root, "missing")).toEqual({ dirs: [], files: [] });
  });

  it("returns copies so callers cannot corrupt the tree by sorting", () => {
    const first = listAt(root, "");
    first.dirs.reverse();
    first.files.reverse();

    expect(names(listAt(root, "").dirs)).toEqual(["alpha", "beta"]);
    expect(paths(listAt(root, "").files)).toEqual([
      "aardvark.txt",
      "zeta.txt",
    ]);
  });
});

describe("flattenVisible", () => {
  const root = buildTree([
    entry("alpha/", true),
    entry("alpha/b/", true),
    entry("alpha/b/c/", true),
    entry("beta/", true),
    entry("beta/file.txt"),
    entry("root.txt"),
  ]);
  const pathsAt = (expanded: string[]) =>
    flattenVisible(root, new Set(expanded)).map((row) => row.node.path);
  const depths = (expanded: string[]) =>
    flattenVisible(root, new Set(expanded)).map((row) => row.depth);

  it("shows the root and nothing else when collapsed", () => {
    expect(pathsAt([])).toEqual([""]);
  });

  it("includes only children of expanded directories", () => {
    expect(pathsAt([""])).toEqual(["", "alpha", "beta"]);
    expect(pathsAt(["", "alpha"])).toEqual(["", "alpha", "alpha/b", "beta"]);
  });

  it("reports the depth of every visible node", () => {
    expect(depths(["", "alpha", "alpha/b"])).toEqual([0, 1, 2, 3, 1]);
  });

  it("ignores expanded paths that are not in the tree", () => {
    expect(pathsAt(["", "missing"])).toEqual(["", "alpha", "beta"]);
  });

  it("does not include files", () => {
    expect(pathsAt(["", "alpha", "beta"])).not.toContain("beta/file.txt");
  });
});

describe("extractionSelection", () => {
  it("marks directories with a trailing slash", () => {
    expect(extractionSelection({ path: "docs", is_dir: true })).toBe("docs/");
    expect(extractionSelection({ path: "docs/", is_dir: true })).toBe("docs/");
  });

  it("keeps files unchanged", () => {
    expect(extractionSelection({ path: "docs", is_dir: false })).toBe("docs");
    expect(extractionSelection({ path: "dir/file.txt", is_dir: false })).toBe(
      "dir/file.txt",
    );
  });
});
