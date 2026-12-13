# 枫墨 FInk

融合 Inkeys 流畅笔迹与 ICC-CE 丰富功能的屏幕批注软件。Rust + GPUI，自研绘图引擎，Win32 直采触屏与压感。

> 仓库：https://github.com/youringer/FInk

## 目标

取两家之长，不搬代码、自己实现：

- **来自 Inkeys**：流畅跟手的笔迹、实时笔锋/预测、可打断的回弹动效、克制的美观界面、超级置顶。
- **来自 ICC-CE**：丰富功能——形状识别、端点吸附、白板、PPT 联动、墨迹回放、教学工具、插件机制。
- **自研**：Rust 笔迹内核 + GPUI 界面外壳 + Win32 输入层，绕开 GPUI 上游触摸事件未分发的缺口。

定位是"继承两者长处的第三代词迹工具"，不是 1:1 照搬（详见 `docs/可行性研究结论.md`）。

## 现状（0.1.0，持续开发中）

已实现：
- `fink-ink` 笔迹引擎内核：采样、去噪平滑（Chaikin + Catmull-Rom）、压感与速度笔锋、墨迹预测、直线拉直、形状识别（矩形/三角/圆/椭圆）、点擦与笔画擦、笔速橡皮。**18 项单测通过**。
- `fink-platform` Win32 输入层：`WM_POINTER` 捕获压感/倾斜/多指、超级置顶、鼠标穿透、全局热键。
- `fink-render` 渲染桥接：笔迹几何 → GPUI 描边路径，压感线宽与荧光/激光透明度。
- `fink-ui` GPUI 界面：自绘画布（canvas 原语 + PathBuilder）、工具栏、调色盘、撤销/清屏、鼠标书写。
- `fink-scene` 场景层：墨迹 JSON 存盘与回放、PPT 联动抽象（COM/ROT/Agent）。

待实现：见 `docs/路线图.md`。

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
  fink-app      主程序入口
third_party/
  gpui-pre*     GPUI 本地补丁版（Apache-2.0，随仓库携带，克隆即可构建）
```

设计要点：输入层只负责采样，所有"手感"算法集中在 `fink-ink`，可独立测试与跨平台复用；实时路径（预测+轻平滑）与最终路径（高质量平滑）分离。

## 许可证

GPL-3.0-or-later。GPUI 第三方组件为 Apache-2.0，见各自 LICENSE。
