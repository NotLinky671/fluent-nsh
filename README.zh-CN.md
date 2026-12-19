# Fluent on Native Shell

[English](README.md) | **简体中文**

**Fluent NSH** 是一个以 Microsoft Fluent 2 / WinUI 3 为设计参考的 Rust 原生桌面组件库，基于 crates.io 发布的 Native Shell（`nsh-*` `0.9.0`）构建。

- **设计基准**：颜色、字体、间距、动效与控件默认值均对照 WinUI 模板，详见 [WinUI 样式规范](docs/winui-style-guide.md) 与 [Fluent token 快照](design/fluent-tokens.json)。
- **平台与当前限制**：
  - **Windows**：已在原生桌面完成交互、无障碍（UI Automation）与像素探针验证；窗口内容默认使用 Segoe UI（WinUI `XamlAutoFontFamily`）。
  - **macOS**：已通过 Apple Silicon 编译检查与部分样张验证，完整桌面交互与像素回归仍在持续完善中；默认跟随系统 UI 字体。
  - 任意元素可通过 `font_family` 覆盖默认字体。历史 GPUI 版本与迁移基线见 [迁移档案](docs/migration-from-gpui.md)。

## 工作区结构

| Crate / 目录 | 说明 |
| --- | --- |
| [`fluent-nsh`](Cargo.toml) | 核心组件库，导出主题、窗口、导航、图标与全部 Fluent 控件 API |
| [`fluent-nsh-gallery`](gallery/Cargo.toml) | 综合组件画廊应用，通过公开 API 演示导航、设置、图标浏览器与交互示例 |
| [`fluent-nsh-showcase`](showcase/Cargo.toml) | 独立单控件样张（无侧栏与外壳），用于逐项对照 WinUI Gallery 页面评审与截图 |

## 快速开始

仓库通过 [`rust-toolchain.toml`](rust-toolchain.toml) 固定 Rust 工具链（`1.98.0`，MSRV `1.97`）。在 Windows 或 macOS 的仓库根目录运行：

### 运行 Gallery

```sh
cargo run -p fluent-nsh-gallery --locked
```

Gallery 包含自定义标题栏、响应式三档侧栏导航（`>= 1008 DIP` 停靠、`641–1007 DIP` 紧凑图标栏、`< 641 DIP` 隐藏浮层）、`Ctrl+K` 搜索、页面状态保持、Fluent 图标浏览器，以及 **Settings** 中的主题与窗口材质切换：

- **App theme**：支持 Light / Dark 实时切换（Windows 开启对比度主题时自动遵循系统色并禁用选择器）。
- **Window backdrop**：Windows 11 22H2+ 支持 Mica（默认）、Mica Alt、Desktop Acrylic 与 Solid；macOS 支持 System material（默认）与 Solid，系统开启「降低透明度」时自动回退为实色。

Windows 上也可单独启动精简示例窗口（Dialog、TextInput、Carousel）：

```powershell
cargo run -p fluent-nsh-gallery --bin fluent-nsh --locked
```

### 运行单控件样张（Showcase）

```sh
cargo run -p fluent-nsh-showcase --bin button --locked
cargo run -p fluent-nsh-showcase --bin auto_suggest_box --locked
cargo run -p fluent-nsh-showcase --bin slider --locked
```

所有样张均支持以下主题固定参数，便于视觉对比与截图：

- `--light` / `--dark`
- `--high-contrast-preview`
- `--reduced-motion`

可用 `--bin` 名称见下方组件表。

## 组件与公开 API

### 基础输入与选择控件

| 控件 | 主要 API | 规范文档 | Showcase `--bin` |
| --- | --- | --- | --- |
| Button | `fluent_button`, `fluent_icon_button`, `fluent_button_with` | [button.md](docs/controls/button.md) | `button` |
| DropDownButton | `fluent_drop_down_button`, `fluent_drop_down_icon_button` | [drop-down-button.md](docs/controls/drop-down-button.md) | `drop_down_button` |
| HyperlinkButton | `fluent_hyperlink`, `fluent_hyperlink_with` | [hyperlink-button.md](docs/controls/hyperlink-button.md) | `hyperlink_button` |
| RepeatButton | `fluent_repeat_button` | [repeat-button.md](docs/controls/repeat-button.md) | `repeat_button` |
| ToggleButton | `fluent_toggle_button`, `fluent_toggle_icon_button`, `fluent_toggle_button_with` | [toggle-button.md](docs/controls/toggle-button.md) | `toggle_button` |
| SplitButton | `fluent_split_button` | [split-button.md](docs/controls/split-button.md) | `split_button` |
| ToggleSplitButton | `fluent_toggle_split_button` | [split-button.md](docs/controls/split-button.md) | `toggle_split_button` |
| CheckBox | `fluent_checkbox` | [checkbox.md](docs/controls/checkbox.md) | `checkbox` |
| RadioButton | `fluent_radio`, `fluent_radio_buttons`, `fluent_radio_buttons_row` | [radio-button.md](docs/controls/radio-button.md) | `radio_button` |
| ToggleSwitch | `fluent_toggle_switch`, `fluent_toggle_switch_with_content` | [toggle-switch.md](docs/controls/toggle-switch.md) | `toggle_switch` |
| Slider | `fluent_slider` | [slider.md](docs/controls/slider.md) | `slider` |
| ComboBox | `fluent_combo_box` | [combo-box.md](docs/controls/combo-box.md) | `combo_box` |
| AutoSuggestBox | `fluent_auto_suggest_box` | [auto-suggest-box.md](docs/controls/auto-suggest-box.md) | `auto_suggest_box` |

DropDownButton、SplitButton 与 ToggleSplitButton 的 `on_open_change` 表示请求。回调返回后，`Some(open)` 以调用方为准，`None` 则由组件在本地应用本次请求。详见[菜单开合](docs/controls/drop-down-button.md#菜单开合)。

### 导航、容器与表单

- **NavigationView**（[`src/navigation_view.rs`](src/navigation_view.rs)）：支持嵌套分组、响应式三档侧栏、搜索、返回历史、无障碍语义，以及 `navigation_view_with_content_background` + `Palette::content_layer()` 透出窗口材质；浮动侧栏采用窗口内 Acrylic（高对比度或关闭透明效果时实色回退）。
- **Dialog**（[`src/dialog.rs`](src/dialog.rs)）：基于 NSH 原生模态容器，支持 250 ms 缩放与淡入淡出、减少动效和键盘循环。每次打开聚焦默认样式的取消按钮；主操作使用 Accent。关闭卸载后请求回焦，`on_focus_return` 只表示已尝试，实际焦点请用 `trigger.on_focus_in` 观察。
- **TextInput**（[`src/text_input.rs`](src/text_input.rs)）：原生单行输入，支持受控值、UTF-16 选区、提交、只读、禁用及密码遮罩（聚焦时 `F2` 切换）。
- **Carousel**（[`src/carousel.rs`](src/carousel.rs)）：支持两侧预览、方向键循环切换、反向重定向与减少动效。两页起显示标准 Default 按钮和页码；UIA 组名描述当前页，预览不重复暴露。
- **Form 与单选 Combobox**（[`src/form.rs`](src/form.rs)、[`src/combobox.rs`](src/combobox.rs)）：提供 `Field`、`Label`、`Textarea` 表单校验组合，以及可搜索单选 Combobox（支持方向键跳过禁用项、Enter 确认、Escape 收起）。

### 主题、窗口与图标

- **主题与窗口**（[`src/theme.rs`](src/theme.rs)、[`src/window.rs`](src/window.rs)）：`FluentTheme` 统一管理配色、高对比度与动效偏好；窗口 API 封装原生应用启动、自定义标题栏与系统背景材质。
- **Fluent System Icons**（[`src/icons.rs`](src/icons.rs)）：内置 Microsoft MIT 许可快照 [`a3de6324`](https://github.com/microsoft/fluentui-system-icons/tree/a3de63245b4fa49c30e20d9838593a105affe774) 的 3,004 个图标名称、20,957 个 SVG 变体，按精确名称 / 尺寸 / 样式（Regular、Filled、Light、Color）与方向查找，不做隐式替代。可通过 [生成脚本](scripts/generate_icons.py) 与 [固定源码归档](https://codeload.github.com/microsoft/fluentui-system-icons/tar.gz/a3de63245b4fa49c30e20d9838593a105affe774) 重建，或运行 `python scripts/generate_icons.py <archive.tar.gz> --check` 校验生成物。

## 验证

工程规范、验证矩阵与子系统索引见 [工程规范](docs/code-standards.md) 和 [子系统导航](docs/subsystems/README.md)。

### 基础检查

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo doc --workspace --no-deps --locked
cargo build --workspace --bins --locked
cargo deny --locked check
```

### Windows 自动化探针与手动复验

[`scripts/windows/`](scripts/windows) 下的 Python 探针需要交互式 Windows 桌面、Pillow 与 Windows PowerShell（UI Automation）。探针会启动目标进程、校验 UIA 树与像素断言并输出截图：

```powershell
# Gallery 综合、控件、表单与导航探针
python scripts/windows/smoke_windows.py
python scripts/windows/smoke_windows.py --mode reduced-motion --out target/windows-smoke-reduced-motion
python scripts/windows/smoke_windows.py --mode high-contrast --out target/windows-smoke-high-contrast
python scripts/windows/smoke_button_windows.py
python scripts/windows/smoke_controls_windows.py
python scripts/windows/smoke_unified_windows.py
python scripts/windows/smoke_form_windows.py
python scripts/windows/smoke_navigation_windows.py

# 单控件样张探针示例（更多脚本见 scripts/windows/）
python scripts/windows/smoke_button_specimen.py
python scripts/windows/smoke_auto_suggest_box_specimen.py
python scripts/windows/smoke_slider_specimen.py
```

- 默认通过启动参数预览高对比度与减少动效（不修改系统设置）；在 Windows「辅助功能」中开启对应选项后，可附加 `--system-settings` 按真实系统配置校验。
- 详细验证证据、讲述人（Narrator）与中文 IME（微软拼音）复验记录见 [Windows 验证记录](docs/validation-windows.md)。

## 文档导航

- [WinUI 样式规范](docs/winui-style-guide.md)
- [工程规范与组件清单](docs/code-standards.md)
- [子系统导航](docs/subsystems/README.md)
- [Windows 验证记录](docs/validation-windows.md)
- [GPUI 迁移档案](docs/migration-from-gpui.md)

## 许可证

本项目采用 [Apache-2.0](Cargo.toml) 许可证；内置 Fluent System Icons 资源遵循其附带的 [MIT 许可证](assets/fluent-icons.LICENSE)。
