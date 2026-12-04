# 合并标题栏与工具栏、偏好控件下沉状态栏

日期：2026-12-04
状态：待批准

## 意图

当前窗口顶部占两行：38px 自绘标题栏 + 52px 工具栏。标题栏只放图标、文件名和窗口控件，工具栏放品牌、打开/解压和视图/主题/语言/设置。两行都常驻，但归档标题与「打开」等动作不常同时需要。

目标：

1. 标题栏与工具栏合并为一行，整行可拖动窗口。
2. 原工具栏右侧的视图模式、主题、语言、设置按钮移到状态栏右侧。
3. 最小化 / 最大化 / 关闭移到合并行最右。
4. 品牌名随语言变化：中文「方寸」，其它语言「ZexArch」。
5. 归档标题只显示文件名，去掉「— ZexArch」后缀。

结果：内容区多出 38px 垂直空间，顶部只剩一行，底部状态栏承载低频偏好控件。

## 非目标

- 不改动归档列表、目录树、解压流程。
- 不新增依赖。
- 不改变窗口无边框（`decorations: false`）与 8px 缩放手柄的既有行为。
- 不改变设置页内部布局。

## 方案

考虑过三种：

1. **合并为一个 `AppHeader` 组件（选用）**：把 `TitleBar` 的窗口控件、拖拽区和关闭确认逻辑搬进新的 `AppHeader`，把 `Toolbar` 拆成 `HeaderActions`（打开/解压）与 `PreferenceControls`（视图/主题/语言/设置）。`AppHeader` 左侧放品牌与动作，中段为标题与拖拽区，右侧为窗口控件；`PreferenceControls` 放进 `StatusBar`。
2. 保留 `TitleBar` 与 `Toolbar` 两个组件、仅交换内容位置：仍占两行，达不到合并目标。
3. 改用系统原生标题栏（`decorations: true`）：窗口控件与拖动由系统绘制，视觉与现有 token 体系不一致，且会失去关闭前取消任务的确认流程。
4. 用 Tauri 的 overlay 标题栏（`titleBarStyle: "overlay"`）：Windows 支持有限，仍需自绘控件，收益不明确。

选 1：改动集中在三个组件与 CSS，现有测试大部分可迁移。

## 细节

### 合并行（`AppHeader`，高 52px）

```
[logo] 方寸/ZexArch  [打开] [解压到…]      文件名           —  □  ×
```

- 左侧品牌：沿用 `.zx-brand` 的方块图标，名称改由 `t("brand.name")` 提供。
- 动作按钮：沿用 `Toolbar` 的 `canOpen` / `canExtract` / `onOpen` / `onExtract`。
- 中段：`data-tauri-drag-region="deep"` 的拖拽区，归档标题靠左显示，仅 `baseName(archivePath)`，无后缀；未打开归档时为空。
- 右侧：`.zx-titlebar__controls` 的三个按钮，样式与行为不变（含最大化状态同步、运行中关闭确认）。
- 设置页复用同一行：只显示品牌 + 拖拽区 + 窗口控件，不渲染打开/解压与归档标题。

### 状态栏（`StatusBar`，保持 28px）

```
4 个项目 · 共 278.3 MB · 压缩后 278.3 MB     [视图][主题][语言][⚙]  编码: GBK
```

- 左侧统计不变。
- 右侧依次为 `PreferenceControls`、`EncodingSwitcher`。
- 按钮沿用 `.zx-segment` / `.zx-icon-button` 结构，但在状态栏上下文缩到 20px 高、图标 13px，与编码切换对齐。
- 空间不足时（`max-width: 720px`）隐藏语言文案中的英文标签？不：保留现有 `@media` 的品牌名隐藏规则，其余控件允许横向收缩；状态栏 `min-width: 0` + `flex: none` 由右侧控件自然占位。

### i18n

- 新增 `brand` 命名空间，加入 `NAMESPACES`：
  - `zh-CN`: `{ "name": "方寸" }`
  - `en`: `{ "name": "ZexArch" }`
- `titlebar.closeRunningBody` 中文改为「关闭方寸将取消正在进行的解压。」；英文保持 ZexArch。
- 标题不再拼接产品名，`titlebar` 不需要新增键。

### 测试

- `AppHeader.test.tsx`：品牌随语言切换、归档标题只含文件名、窗口控件存在、设置页不渲染动作。
- `PreferenceControls.test.tsx`（从 `Toolbar.test.tsx` 迁移）：视图/主题/语言/设置的交互与按下态。
- `StatusBar.test.tsx`：统计仍正确、偏好控件出现。
- `App.test.tsx`：确认合并后打开/解压/设置入口仍可用；删除对旧两行结构的断言。

## 风险

- `data-tauri-drag-region="deep"` 覆盖整行后，按钮点击需确保不被拖拽区吞掉。现有 `TitleBar` 已用同样属性包裹按钮且工作正常，合并后沿用即可。
- 状态栏加入 5 个按钮后，窄窗口可能挤压统计文字。`StatusBar` 的统计区已有 `min-width: 0`，可截断；必要时在 `@media` 中隐藏「压缩后」一段。
