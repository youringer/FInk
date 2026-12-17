# ICC-CE 复刻参考文档（FInk 项目）

> 本文档是 FInk（Rust + GPUI，Win32 屏幕批注工具）复刻 ICC-CE 功能的权威参考。上下文压缩后优先阅读本文，避免重复调研和遗忘。

## 项目基础信息

| 项 | 值 |
|---|---|
| 位置 | `E:\FInk` |
| GitHub | `youringer/FInk` (GPL-3.0) |
| 技术栈 | Rust + GPUI (0.3.11 本地补丁版 `third_party/gpui-pre`) + Win32 |
| 构建环境 | `scripts/env.bat` (CARGO_HOME=E:\cargo-home, CARGO_TARGET_DIR=E:\FInk\target), MinGW dlltool 在 `D:\arke\tools\mingw\mingw64\bin` |
| 版本号 | 1.3.21 (独立管理，不受 LumenView 约束) |
| 硬约束 | 放 E 盘，C 盘剩余约 600MB 绝不能占用；GPUI exe manifest 的 Common-Controls v6 SxS 依赖**绝不能删** |

## ICC-CE 三种工作模式

1. **屏幕批注（Screen Annotation，默认）**：覆盖层接收笔/触摸，落笔即写
2. **白板（Whiteboard）**：独立画布，支持背景切换
3. **鼠标（Mouse）**：纯鼠标操作模式

## 已完成的模块（代码已落地）

| 模块 | 文件 | 状态 | 备注 |
|---|---|---|---|
| PPT 联动 (ROT/COM) | `crates/fink-platform/src/ppt.rs` | ✅ | RotPptController / ComPptController，通过 ROT 查找已运行 PowerPoint |
| PPT 安全控制器 | `crates/fink-ui/src/windows/ppt.rs` | ✅ | SafePptController 懒加载，避免启动时 CoInitialize 导致 Segfault |
| 画布视图 | `crates/fink-ui/src/canvas_view.rs` | ✅ | 已集成 SafePptController，编译通过 |
| 工具栏 | `crates/fink-ui/src/toolbar.rs` | ✅ | 9+1 中文按钮，参考 Inkeys3 官方图 |
| 设置面板 | `crates/fink-ui/src/settings_window.rs` | ✅ | 三级导航，含 PPT 联动、更新、通知、存储、云存储/WebDAV、插件、开发者调试 |
| 矢量图标 | `crates/fink-ui/src/icons.rs` | ✅ | Lucide 风格 SVG，已全部补上 text_color |
| 主题配色 | `crates/fink-ui/src/theme.rs` | ✅ | 墨黑/朱砂两套 |
| 动画内核 | `crates/fink-ui/src/animation.rs` | ✅ | Timeline/EaseOutBack/Spring/GlowPulse |
| 主入口 | `crates/fink-app/src/main.rs` | ✅ | 8ms 主循环，热键 id 1 (Ctrl+Shift+Space), id 2 (Ctrl+Shift+B) |
| 窗口控制 | `crates/fink-platform/src/window_ctl.rs` | ✅ | 置顶/穿透/热键，FloatingBar/Overlay/Board 三种形态 |
| 全局热键 | `crates/fink-platform/src/hotkey.rs` | ✅ | Ctrl/Alt/Shift/Win + 单键 |
| 崩溃处理 | `crates/fink-platform/src/logging.rs` | ✅ | panic hook，写 crash.log |
| Win32 指针输入 | `crates/fink-platform/src/win32_input.rs` | ✅ | SetWindowSubclass，拦截 WM_POINTER* |
| 安装包 | `installer/FInk.iss` | ✅ | Inno Setup 6.7.3，版本 1.3.20 |
| 更新清单 | `updates/manifest.json` | ✅ | 已修复 JSON 语法错误 |
| 下载页 | `web/download.html` | ⚠️ | 已部署 Cloudflare Pages，但仍硬编码 v1.3.5，需改为 GitHub API 自动获取 |
| GitHub Actions CI | `.github/workflows/build-ipa.yml` | ⚠️ | run #34 Queued 中，调试 commit 8285ebc 已推送 |

## 闪退修复（已完成）

**根因**：`canvas_view.rs` 第 410 行启动时直接构造 `RotPptController::new()` → `ComInitializer::new()` 调用 `CoInitialize` → 在 GPUI 窗口回调线程中导致 Segmentation fault。

**修复**：
- 新增 `SafePptController`（`crates/fink-ui/src/windows/ppt.rs`），内部持有 `Option<RotPptController>`，不在构造时初始化 COM，懒加载模式，实现 `PptController` trait。
- `canvas_view.rs` 字段类型改为 `Option<SafePptController>` 和 `PptLink<SafePptController>`，启动时构造 `SafePptController::new()`（不触发 COM）。
- 需要 PPT 时调用 `ensure_loaded()` 动态创建 `RotPptController`。

**验证**：`cargo check -p fink-ui` 通过（无 error，仅 warnings）。

## 尚未开始 / 待办模块（按 ICC-CE 功能清单）

### P1（高优先级，用户明确要求）
1. **闪退验证** — 编译通过后，实际运行程序确认不再闪退
2. **菜单交互修复** — 一级/二级菜单点不了，需检查 `cx.listener()` 闭包签名和命中测试
3. **超级置顶** — 缺失，参考 ICC-CE 设置指南的“置顶投票/窗口置顶”
4. **任务栏 z-order** — 任务栏浮在工具栏上面，需调整窗口层级
5. **浮动栏 Logo 矢量图** — 替换为矢量 SVG 图标
6. **白板背景切换** — 白板模式缺少背景切换功能
7. **开发者模式** — 参考 ICC-CE 设置指南新增
8. **下载页 GitHub API 自动获取版本** — 避免版本不一致导致 404
9. **GitHub Actions 自动构建发布** — 完善工作流

### P2（中优先级）
10. **多显示器 / DPI / ARM64** — ICC-CE 支持多显示器
11. **MP4 导出** — 录制批注过程为 MP4
12. **选区旋转** — 墨迹选区支持旋转
13. **COM/Agent PPT 架构** — 目前只有 ROT，需补 Com/Agent
14. **WebDAV 网络收发** — 设置面板已有入口，需实现
15. **ClassIsland 真实对接** — 
16. **插件生态** — 设置面板已有插件页，需实现
17. **摄像头采集源** — 展台功能相关

### P3（低优先级）
18. **官网文档站**
19. **B站宣传片** — 脚本已在 `E:/fengyue/B站宣传片实拍脚本.md`

## ICC-CE 设置指南关键功能（待复刻）

- 多实例、多显示器、管理员权限运行
- 上下文菜单
- 画布模式（覆盖/窗口/全屏）
- 窗口透明度、窗口置顶、临时置顶
- 窗口圆角、窗口阴影、无边框窗口
- 置顶投票

## GPUI 关键注意事项（已踩坑）

1. `svg().data()` **必须同时设置 `.text_color(...)`** 才会 paint，否则图标显示为空白“棍母”。之前面板/预览框漏了 text_color，已全部补上。
2. `rgba(hex: u32)` 是 `0xRRGGBBAA` 格式。
3. `fink_render::unpack_color(u32)` 返回 `(f32, f32, f32, f32)`，访问用 `.0/.1/.2/.3`。
4. `cx.listener()` 闭包签名：`Fn(&mut T, &E, &mut Window, &mut Context<T>)`，需 4 个参数，必须 `Fn + 'static`。
5. GPUI fork 的 `flex_wrap`/`justify_between` 在多行菜单里布局算错会重叠或留大片空白。

## 构建/发布流程

1. 修改代码 → 递增版本号（Cargo.toml, crates/common/src/lib.rs, installer/FInk.iss, updates/manifest.json, README, 自检脚本, 输出安装包名）
2. `cargo check -p fink-ui` 验证编译
3. `scripts/capture_window.py` + ViewImage 亲眼检查 GUI 渲染（非交互会话 ImageGrab 抓到全黑）
4. `python scripts/package.py <版本>` → zip → GitHub Release (token + api.github.com/uploads.github.com)
5. 上传成功后才把 `download.html` 的 `RELEASE.published` 改 `true`

## 网络环境

- GitHub 直连 SSL 失败，remote 与资料抓取统一用 `https://v4.gh-proxy.org/` 前缀
- 推送带 token extraHeader：`https://youringer:${TOKEN}@v4.gh-proxy.org/https://github.com/youringer/FInk.git`
- 需 `dangerouslyDisableSandbox=true` 才能推送

## 用户偏好

- 文案**不提竞品名**、不说“取长补短”
- 说“一直干到最后”时不要中途提问确认，自主推进到完成再汇报
- 每个功能落地后测试一遍，再递增版本号并发布
