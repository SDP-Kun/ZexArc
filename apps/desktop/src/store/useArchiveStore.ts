import { create } from "zustand";

import type { ArchiveErrorDto, Entry } from "../lib/types";

export type ArchiveStatus = "idle" | "loading" | "ready" | "error";

export interface ArchiveState {
  /** 当前归档的条目；未打开归档时为空数组。 */
  entries: Entry[];
  /** 归档生命周期状态；异步动作由 Task 12 接入。 */
  status: ArchiveStatus;
  /** 最近一次失败的错误 DTO；无错误时为 null。 */
  error: ArchiveErrorDto | null;
  setEntries: (entries: Entry[]) => void;
  setStatus: (status: ArchiveStatus) => void;
  setError: (error: ArchiveErrorDto | null) => void;
}

/**
 * 主窗口共享的归档状态。
 *
 * Task 11 只搭骨架，保证界面能读条目与状态；打开、解压、取消等动作
 * 在 Task 12 中追加，不改变这里的字段含义。
 */
export const useArchiveStore = create<ArchiveState>((set) => ({
  entries: [],
  status: "idle",
  error: null,
  setEntries: (entries) => set({ entries }),
  setStatus: (status) => set({ status }),
  setError: (error) => set({ error }),
}));
