# 枫墨 FInk

枫墨 FInk 是一款开源屏幕批注软件：流畅跟手的笔迹、完整的教学批注功能、自研绘图引擎。Rust + GPUI，Win32 直采触屏与压感。

> 仓库：https://github.com/youringer/FInk
> 官网：https://fink.148368.xyz

## 目标

既要流畅的书写手感，也要完整的功能覆盖——两者都做到，不打折：

- **流畅**：跟手的笔迹、实时笔锋与墨迹预测、可打断的回弹动效、克制的美观界面、超级置顶。
- **完整**：形状识别、端点吸附、白板、PPT 联动、墨迹回放、教学工具、插件机制、时间胶囊。
- **自研**：Rust 笔迹内核 + GPUI 界面外壳 + Win32 输入层，绕开 GPUI 上游触摸事件未分发的缺口。

全部自研，不依赖任何第三方闭源墨迹组件（详见 `docs/背景与决策.md`）。

## 现状（1.3.19，持续开发中）

应用图标：`assets/fink.ico`（Fi 连笔书法字 + nk，半透明墨底，朱砂笔锋），生成脚本 `scripts/make_icon.py`，已嵌入 exe 与官网。

官网视觉：墨、纸、朱砂三色，非对称排版与汉字编号，不用渐变与发光配色。

窗口形态（1.3.4）：
- 默认普通白板窗口；点工具栏"悬浮批注"切到全屏透明覆盖层
- 覆盖层**默认鼠标穿透**，不挡下层应用；`Ctrl+Shift+Space` 唤醒/退出批注模式（取消/恢复穿透）
- `Ctrl+Shift+B` 在悬浮覆盖层与白板窗口间切换
- 真实设置页面（书写/画布/自动化三组开关），"检查更新"按钮走加速源检查新版本

已实现：
- `fink-ink` 笔迹引擎内核：采样、去噪平滑（Chaikin + Catmull-Rom）、压感与速度笔锋、墨迹预测、直线拉直、形状识别（矩形/三角/圆/椭圆）、点擦与笔画擦、笔速橡皮、几何工具集（直线/箭头/虚线/平行线/矩形/圆/椭圆/坐标系）、**手写美化与端点吸附、同心圆/相切圆/球截面生成**。**29 项单测通过**。
- `fink-platform` Win32 输入层：`WM_POINTER` 捕获压感/倾斜/多指、超级置顶、鼠标穿透、全局热键、UIA 超级置顶诊断与回退、**多指手势识别（缩放/平移/旋转、双指撤销、三指重做、掌压屏蔽、仅笔书写）**、**掌压质心检测（手掌擦）**、**GDI 屏幕截图**。**9 项单测通过**。
- `fink-render` 渲染桥接：笔迹几何 → GPUI 描边路径，压感线宽与荧光/激光透明度。
- `fink-ui` GPUI 界面：自绘画布（canvas 原语 + PathBuilder）、工具栏（笔/几何/橡皮/多页/视图/存盘/教学）、调色盘、撤销/重做/清屏、深浅色主题、**无限画布（多页 + 背景网格 + 视图变换）、墨迹存盘/回放、橡皮模式、激光淡出、倒计时/点名/截图**。
- `fink-scene` 场景层：墨迹 JSON 存盘与回放、PPT 联动抽象（COM/ROT/Agent）、**教学工具内核、插件 SDK（清单/索引/事件派发）、联动抽象（ClassIsland/NamePicker/WebDAV/PPT Agent）、视频展台状态机**。**22 项单测通过**。
- `fink-updater` 自更新系统：清单解析、多加速源（官方 CDN / v4 / gh-proxy / 直连）自动择优与回退、SHA-256 校验。**7 项单测通过**。
- 官网与文档站：`web/`（首页 / 下载页多源检测 / 7 页文档），域名 `fink.148368.xyz` 已上线，Cloudflare 部署配置见 `web/DEPLOY.md`。

1.3.10 新增（端口 ICC-CE Controls）：按 ICC-CE InkCanvas.Controls 逐控件端口 BoardToolbarButton、ColorPickerButton、CopyButton、GeometryButton、LabeledSettingsCard、LabeledToggleSwitch、PenColorButton、QuickPanelButton、ToolMenuButton、ToolbarImageButton、SidePanelToggle；全部通过 `cargo check --workspace` 编译通过。

1.3.8 新增（inkeys 动效与流畅）：动效内核扩展出**可打断弹簧 Spring**与**动态光影 GlowPulse**原语；弹出面板（笔/几何/更多/调色）与设置面板接入 **EaseOutBack 回弹 + 正弦透明度**（展开过冲回弹、关闭倒放可见、中途打断不跳变）；工具栏所有按钮接入**按压光影反馈**（按下瞬间朝白色/朱砂插值高亮，140ms 自然淡出）。9 项动效单测通过。

1.3.7 新增：移除 GPUI 顶部标题栏（纯全屏画布，命中坐标与视觉完全一致）；补齐 ICC-CE 标志性功能——**手掌擦**（手指并拢贴屏即大橡皮，沿掌压质心按区域擦除，可在「更多」面板开关）与**墨迹克隆**（一键把当前页笔迹克隆为新页）；修复设置面板全部 35+ 页面编译问题；提供智教联盟宣传稿（`docs/智教联盟宣传.md`）。

1.3.0 新增：全局热键（组合解析/自定义，6 项单测）、完整设置面板（JSON 持久化、启动恢复、自动保存，4 项单测）、时间胶囊 GIF 导出（自研 GIF89a/LZW 编码器，4 项单测）、展台输入抽象（屏幕区域抓帧/裁剪，3 项单测）。

1.3.0 新增：按可行性报告记载的参数 1:1 实现动效内核（共用 0→1 时间轴、400ms、EaseOutBack c1=1.1、可打断倒放、正弦透明度，6 项单测）并接入工具栏展开/收起；形状识别扩展同心圆/相切圆/球截面（3 项单测）。

1.3.0 新增：修复工具栏固定高度裁切按钮的 bug；端点吸附（落笔靠近已有端点自动对齐）；悬浮窗拦截与置顶投票（前台 PPT/白板检测自动浮上去批注）；崩溃处理与分级日志（panic 写 E 盘 crash.log）；系统托盘图标与单实例防护。

1.3.0 形态重做（按 Inkeys/ICC-CE 的形态）：
- **启动即悬浮主栏**：760×96 底部居中小窗、置顶、无边框、按钮可点可拖动（不再是普通大窗口）
- 工具栏单行紧凑：硬笔/软笔/荧光/激光/橡皮 | 几何▼ | 颜色● | 撤销/重做/清屏 | 白板 | 设置 | 更多▦ | 批注
- **二级菜单**：点几何▼ 弹出 8 种几何工具，点颜色● 弹出调色盘，点更多▦ 弹出页面/视图/存盘/教学工具；菜单展开时窗口自动加高避免裁切
- 点笔/几何工具直接进入全屏透明批注层，工具栏仍在（批注时取消穿透故可点），点「完成」回到悬浮栏
- 白板模式 + 内嵌视频展台面板（定格/关闭）
- 三态切换：悬浮栏 → 批注层 → 白板，热键 Ctrl+Shift+B 循环
- 截图自测工具：`scripts/capture_window.py`（PrintWindow）+ `scripts/click_fink.py`（模拟点击二级菜单）

1.3.0 UI 重做（截图自测后迭代）：
- SVG 线性图标系统（`icons.rs`，40+ 图标），替换原来的纯文字按钮堆砌
- 工具栏固定三行分组：书写 / 几何 / 调色盘 / 编辑 / 页面视图 / 存盘设置 / 场景教学，选中态朱砂底
- **修复隐藏已久的颜色 bug**：GPUI `rgba()` 期望 0xRRGGBBAA，之前按 0xAARRGGBB 写，导致工具栏变粉色、选中态变绿
- 网格线调淡，顶栏精简为「状态 · 页 · 工具 · 笔迹数」
- 操作流程简化：点「悬浮」直接进入可批注状态（不再需要二次点「开始批注」）
- 自测工具：`scripts/capture_window.py` 用 PrintWindow 抓应用窗口截图（非交互会话下 ImageGrab 不可用）

**功能对照（诚实标注已实现/部分/未实现）：见 `docs/功能对照.md`**。不把抽象层当已完成。

全 workspace 单测通过。待实现：见 `docs/路线图.md` 与功能对照文档。

## 打包与下载

```bat
python scripts\package.py 1.3.4
```

本机安装 Inno Setup 6 时同时生成绿色版 zip 与 Setup.exe；否则只生成绿色版。产物在 `E:\FInk\packages\`。发布到 GitHub Release 后，下载页 `web/download.html` 的 `RELEASE.published` 才置为 true（避免死链）。

## 构建

**注意：C 盘仅剩约 2GB，本项目所有缓存与产物强制放 E 盘。**

```bat
scripts\build.bat
```

该脚本会：
1. 设 `CARGO_HOME=E:\cargo-home`（依赖缓存）
2. 设 `CARGO_TARGET_DIR=E:\FInk\target`（编译产物）
3. 把 MinGW 的 `dlltool.exe` 加入 PATH（GPUI 依赖链需要）

手动构建时需自行设置以上环境变量。依赖走 `rsproxy.cn` 镜像（见 `.cargo/config.toml`）。

## 架构

```
crates/
  fink-ink      笔迹引擎内核（纯 Rust，可单测，无平台依赖）
  fink-platform Win32 输入与系统能力（触屏/压感/置顶/穿透/热键）
  fink-render   笔迹 → GPUI 绘制原语的桥接
  fink-ui       GPUI 界面（画布、工具栏、动效）
  fink-scene    场景层（白板、PPT 联动、存盘回放、教学工具）
  fink-updater  自更新系统（加速源、校验、清单）
  fink-app      主程序入口
web/
  index.html    官网首页
  download.html 下载页（多加速源自动检测）
  docs/         文档站（7 页）
  worker.js     GitHub Release 镜像代理（Cloudflare Worker）
third_party/
  gpui-pre*     GPUI 本地补丁版（Apache-2.0，随仓库携带，克隆即可构建）
```

设计要点：输入层只负责采样，所有"手感"算法集中在 `fink-ink`，可独立测试与跨平台复用；实时路径（预测+轻平滑）与最终路径（高质量平滑）分离。

## 许可证

GPL-3.0-or-later。GPUI 第三方组件为 Apache-2.0，见各自 LICENSE。
