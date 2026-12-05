ZexArch 0.1.0 绿色版（Windows x64）

免安装：解压后直接运行 ZexArch.exe。

系统要求
- Windows 10 1809 或更高版本 / Windows 11（64 位）
- 不再需要 WebView2、Node.js 或管理员权限

功能
- 双击压缩包按设置执行动作（打开列表 / 解压到当前文件夹 /
  解压到独立文件夹 / 先询问 / 忽略）
- 支持 zip、7z、rar、tar、gz、bz2、xz、zst 等常见格式
- 同一时间只运行一个实例；再次双击会把路径转给已运行的窗口

文件说明
- ZexArch.exe                主程序
- zex-shell-win-0.1.0.dll    资源管理器右键菜单 COM 组件
- LICENSE-MIT / LICENSE-APACHE
- THIRD-PARTY-NOTICES.md / THIRD-PARTY-LICENSES.txt
- THIRD-PARTY-NOTICES\unrar-rs-LICENSE.txt

注意
- 默认不写注册表。在设置 →「系统集成」里可开启资源管理器右键菜单和
  文件关联；只写当前用户 HKCU，不需要管理员。关闭开关或运行
  `ZexArch.exe --uninstall-shell` 可清理。
- 文件关联只把方寸加入“打开方式”，不会强行改默认应用；设为默认请在
  Windows 设置里确认。
- Windows 11 顶层右键菜单需要可选的 MSIX sparse package；未安装时仍可在
  “显示更多选项”里使用传统菜单。
- 设置保存在当前用户的应用数据目录（%APPDATA%\com.sutonzex.zexarch），
  删除该目录可恢复默认设置。
