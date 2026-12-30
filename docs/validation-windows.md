# Windows 组件库与独立样张验证记录

## Popup 瞬关后在 Closed 回调内重开修复（2026-12-30）

基线：分支 `Popup` 的工作树 `.agents/worktrees/Popup`，在 `9f1e469` 上修复评审发现的问题「瞬关路径的 `after_render` 回调缺少代号与当前打开状态检查：在 `Closed` 回调中立即重开时，旧回调会把新弹层卸载，且可能抢走焦点」。环境同下：Windows 11 x64 26300、150% DPI、NSH 0.11.1、rustc 1.98.0、Python 3.14.7 / Pillow 13.0.0。

- **复现与旧实现失败**。在 `src/controls/popup/tests.rs` 新增 `reopening_in_closed_keeps_an_instant_popup_mounted`（默认 `transition = None`，`light_dismiss = true`，`Closed` 回调同步 `open.set(true)`）和 `reopening_in_closed_keeps_focus_for_the_next_close`（带 `placement_target`，首次关闭重开、第二次关闭返回焦点）。修复前运行 `cargo test --locked -p fluent-nsh --lib reopening_in_closed`，第一项在 `the queued unmount must not hide the reopened popup` 处失败：`open=true opened=2 closed=1` 但 `Popup body` 已被旧 `after_render` 回调卸载。
- **修复**。`src/controls/popup.rs` 的瞬关/减少动效关闭路径在 `after_render` 回调开头检查 `is_open`：若 `Closed` 回调已重新打开，直接返回，既不调用 `return_focus`，也不清除状态；仍关闭时才回焦，并且只有 `generation == id && closing` 仍属于本次关闭时才清除 `closing` / `positioned` / `mounted` 与透明度。有过渡的关闭路径的 `after_render` 回焦同样只在 `!is_open` 时执行，避免旧关闭抢走新打开弹层的焦点；其淡出完成回调原有的 `generation`/`closing` 检查保持不变。公开 API、默认 `transition = None`、动画参数与样式均未改变。
- **工程验证（只编译 Popup 样张）**。`cargo fmt --all --check`、`cargo clippy --locked -p fluent-nsh --all-targets -- -D warnings`、`cargo test --locked -p fluent-nsh --lib popup`（18 项通过：17 项 `controls::popup` 含两项新增回归 + 1 项匹配过滤器的 `calendar_date_picker` 动效测试）、`cargo build --locked -p fluent-nsh-showcase --bin popup`、`cargo test --locked -p fluent-nsh-showcase --bin popup`（1 项通过）全部通过。日志在 `target/popup-feedback/fix-check.log`；最终样张二进制 SHA-256 为 `3cde87c1b1fb7f5c30b021a63d5df7dbd580b413778199759a5f79b1def212a4`。未运行 `--workspace` 构建/测试、其他 Showcase 二进制与 `cargo doc`：沿用用户只编译当前 Popup 样张的限制。
- **原生探针回归**。`python scripts/windows/smoke_popup.py --exe target/debug/popup.exe --out target/popup-smoke-fix` 九个用例全部通过（`light`、`dark`、`high-contrast-preview`、`reduced-motion`、`no-transition`、`slide`、`overlay-on`、`no-light-dismiss`、`near-bottom`），见 `target/popup-feedback/probe-fix.log` 与 `target/popup-smoke-fix/`；全程未调用 `SetCursorPos`/`SetForegroundWindow`，不注入真实鼠标或键盘，交互只用 `PostMessageW`、UIA 读取和 `PrintWindow`。`python scripts/windows/test_smoke_popup.py` 30 项反例继续通过，见 `target/popup-feedback/py-tests-fix.log`。
- **未验证与偏差**。`Closed` 回调内立即重开由无窗口单测覆盖（修复前失败、修复后通过），未在原生窗口探针中新增该交互路径；其余原生动画、边框、遮罩、焦点与瞬切行为由上述九用例回归确认无变化。其余未验证项沿用上一节。

## Popup 开合动效与官方外边框修复（2026-12-30）

基线：分支 `Popup` 的工作树 `.agents/worktrees/Popup`，在 `c589515` 上继续处理用户反馈「1.没有打开和关闭动画 2.加一个外边框，参数你去看官方仓库的」。环境：Windows 11 x64 26300、150% DPI、NSH 0.11.1、rustc 1.98.0、Python 3.14.7 / Pillow 13.0.0。对照上游固定提交 `144a053` 与 Gallery `6da9e3a`。

- **官方参数核对**。Gallery `WinUIGallery/Samples/Popup/PopupPage.xaml` 的示例卡片为 `MinWidth=240`、`Padding=16`、`Spacing=8`、`CornerRadius="{StaticResource OverlayCornerRadius}"`（8 DIP）、`BorderThickness="1"`、`BorderBrush="{ThemeResource SurfaceStrokeColorDefaultBrush}"`、`Background="{ThemeResource AcrylicBackgroundFillColorDefaultBrush}"`。`Common_themeresources_any.xaml` 的 `SurfaceStrokeColorDefault` 在 Default 与 Light 字典中都是 `#66757575`（第 50、254 行），高对比度字典的 `SurfaceStrokeColorDefaultBrush` 为 `SystemColorWindowTextColor`（第 468 行）。此前样张用的是 `p.section_border`（`CardStrokeColorDefault`，浅色 6% 黑/深色 10% 白），叠在白色/`#292929` 卡片上分别只有约 240/62，几乎不可见；官方 `SurfaceStrokeColorDefault` 叠在白色上为 200、叠在 `#292929` 上为 72。
- **实现调整**。`src/theme.rs` 新增公开 `Palette::surface_stroke()`：浅/深色返回 `#66757575`（`Palette::SURFACE_STROKE_DEFAULT`），高对比度返回 `p.ink`，并加单测 `surface_stroke_is_the_winui_overlay_outline`。`showcase/src/bin/popup.rs` 的卡片描边改用 `p.surface_stroke()`，仍为 1 DIP、圆角 8 DIP。样张默认过渡由零偏移的 `<PopupThemeTransition />`（仅 83 ms 淡入淡出，白卡片在浅灰画布上几乎看不出）改为官方 `PopupThemeTransition` 加 50 DIP 水平位移 `FromHorizontalOffset=-50`（卡片在按钮右侧，从按钮侧滑入）；`--slide` 仍用目标放置与 `FromVerticalOffset=±50`，`--no-transition` 仍为 Gallery 的瞬切。控件 API 与默认 `transition = None` 不变；关闭仍按官方 Unload 故事板保持位移 0、线性 83 ms 淡出（无关闭位移）。
- **工程验证（只编译 Popup 样张）**。`cargo fmt --all --check`、`cargo clippy --locked -p fluent-nsh --all-targets -- -D warnings`、`cargo test --locked -p fluent-nsh --lib popup`（16 项通过）、`cargo test --locked -p fluent-nsh --lib surface_stroke`（1 项通过）、`cargo build --locked -p fluent-nsh-showcase --bin popup`、`cargo test --locked -p fluent-nsh-showcase --bin popup`（1 项通过）全部通过。日志在 `target/popup-feedback/{test,theme-test,clippy,showcase-test,build}.log`；最终样张二进制 SHA-256 为 `fdb5c06ecfd19045af2623f4410c95bfdc1b2736454892a943859823b613e03b`。未运行 `--workspace` 构建/测试、其他 Showcase 二进制与 `cargo doc`：沿用用户只编译当前 Popup 样张的限制。
- **原生探针**。`python scripts/windows/smoke_popup.py --exe target/debug/popup.exe --out target/popup-smoke-final` 九个用例全部通过，最终二进制哈希与构建一致，见 `target/popup-feedback/probe.log` 与 `target/popup-smoke-final/`。全程未调用 `SetCursorPos`/`SetForegroundWindow`，不注入真实鼠标或键盘；交互只用 `PostMessageW`、UIA 读取和 `PrintWindow`（弹层由主窗口内 overlay 承载，不创建独立 `NshPopup` 窗口）。探针现在同时沿顶边与左边扫描位置：`check_show` 支持 `right`/`left` 并检查另一轴漂移 `<= 1 px`，`check_hide` 检查淡出期间顶边与左缘漂移都 `<= 2 px`；新增 `check_border` 在四条直边中点（避开圆角）各取 ±3 px 带核对描边像素。
- **外边框实测**。三张截图的四条直边中点像素一致：`light` 为 200、`dark` 为 72、`high-contrast-preview` 为 255，与 `#66757575` 在 `#FFFFFF`/`#292929` 上的合成值（199.8/71.4）及高对比度 `ink` 相符；见 `target/popup-smoke-final/{light/light-open.png,dark/dark-open.png,high-contrast-preview/high-contrast-open.png}`。`check_border` 在浅色/深色/高对比度三个用例中均通过。
- **打开轨迹**。`light`：首次可见 122.8 ms（含 83 ms 透明延迟与挂载/采样延迟）、淡入 71.9 ms、顶边保持 168、左缘 343→354（向右 11 px 单调）、位移持续到 376.8 ms（首可见后 254.0 ms）。`dark`：首次可见 133.4 ms、淡入 60.4 ms、顶边保持 168、左缘 343→354（向右 11 px）、位移持续到 386.3 ms。`overlay-on`：遮罩与卡片同帧首次变化（122.7 ms）、同帧达到终态（208.1 ms）、淡入 85.4 ms。`slide`：首次可见 129.1 ms、顶边 204→216（向下 12 px 单调）、淡入 81.6 ms、位移持续到 404.4 ms。`near-bottom`：首次可见 148.7 ms、顶边 612→602（向上 10 px 单调）、淡入 60.3 ms、位移持续到 293.3 ms。`reduced-motion` 首可见 10.9 ms 即终态；`no-transition` 首可见 29.0 ms 即终态。
- **关闭轨迹**。`light`：完整保持到 12.3 ms、样本 `255→253→252→250→248→247→245`、淡出 72.3 ms、84.6 ms 最后可见、96.9 ms 卸载，顶边保持 168、左缘保持 354。`dark`：淡出 60.3 ms、83.9 ms 最后可见、96.4 ms 卸载。`overlay-on`：背景在 12.3 ms 恢复、卡片完整保持到 24.7 ms 后淡出（相差 12.4 ms，在 15 ms 容差内）、淡出 60.8 ms、85.5 ms 最后可见、97.2 ms 卸载。`slide`：顶边保持 216、淡出 60.9 ms、97.7 ms 卸载。`near-bottom`：顶边保持 602、淡出 72.0 ms、99.3 ms 卸载。`reduced-motion` 与 `no-transition` 关闭可见帧到 0.0 / 17.0 ms 仍为终态、11.8 / 28.1 ms 前卸载，无中间透明度帧。
- **定向反例**。`python scripts/windows/test_smoke_popup.py` 共 30 项通过，见 `target/popup-feedback/py-tests.log`：新增水平位移有效轨迹、水平错误方向、水平反向位移、垂直/水平位移期间另一轴漂移、关闭淡出横向移动等反例，原有延迟、淡入、关闭移动、闪烁、卸载、瞬切、遮罩同步等反例继续通过。
- **未验证与偏差**。未在真实 WinUI 环境逐帧采集同一操作视频；官方 Gallery 示例本身没有 `ChildTransitions`，本样张默认加上 50 DIP 水平位移以在浅/深色下可见地展示官方故事板，控件默认仍为 `transition = None`；关闭按官方 Unload 故事板只有 83 ms 淡出，没有关闭位移；卡片背景仍用 `p.surface` 实色近似 Acrylic。其余未验证项沿用上一节：真实系统高对比度/减少动效开关、多显示器/负坐标/DPI 切换、macOS 运行、RTL 样张、屏幕阅读器完整朗读、IME、触摸及窄窗口长文本未验证；`--workspace` 检查与 `cargo doc` 未运行。详见 [Popup 规范](controls/popup.md)。

## Popup（2026-12-29）

基线：分支 `Popup` 的工作树 `.agents/worktrees/Popup`，基准 `5fc54b1`（`main` 合并 TimePicker 后、Flyout 合并前）；工作区仅本任务改动（`src/controls/popup.rs`、`src/controls/popup/tests.rs`、`src/controls.rs`、`showcase/src/bin/popup.rs`、`scripts/windows/smoke_popup.py`、`scripts/windows/test_smoke_popup.py` 及文档）。环境：Windows 11 x64 26300、150% DPI、NSH 0.11.1、rustc 1.98.0、Python 3.14.7 / Pillow 13.0.0。对照上游固定提交 `144a053`（`Popup_Partial.cpp`、`Popup.cpp`、`PopupThemeTransition_Partial.h`、`ThemeAnimations.cpp`、`ThemeGenerator.cpp`）与 Gallery `6da9e3a` 的 `Samples/Popup/PopupPage.xaml`。

- **实现与官方核对**。`Popup` 无默认模板与默认过渡，单个 `child` 只在打开时构建。放置按 `SetPositionFromPlacement`：`Auto`、缺少已挂载目标或子内容零尺寸时落在声明位置加偏移；否则按 13 种 `PopupPlacementMode`（`Left`/`Right` 在 RTL 下物理镜像）计算基础位置，越界时按 `FlipMajorPlacementAndJustificationIfOutOfBounds` 最多翻转两轮并重新计算，`ActualPlacement` 由最终主轴/对齐反推；`HorizontalOffset` / `VerticalOffset` 在翻转后加入，不参与越界判断。`ActualPlacementChanged` 只在打开且未关闭、结果变化时触发。轻关闭由窗口内遮罩实现：外部按压被消费不穿透、Escape 经 `on_cancel` 关闭、打开后焦点移入弹层、关闭时返回 `focus_return` 或 `placement_target`（NSH 扩展；WinUI 恢复打开前焦点元素）；无轻关闭时不拦截按压/Escape、不移动焦点。`LightDismissOverlayMode::On` 绘制 `#4D000000`（`SmokeFillColorDefault`），高对比度取主题 `surface`；`Auto` 桌面等同 `Off`；关闭开始即移除遮罩，与 `CPopup::Close` 一致。`transition` 默认 `None`（Gallery 无 `ChildTransitions`）；`PopupThemeTransition` 打开位移 `(FromHorizontalOffset, FromVerticalOffset)` → 0、367 ms、`cubic-bezier(0.1,0.9,0.2,1.0)`，透明度线性 83 ms 延迟 83 ms，遮罩同时间线位移 0；关闭位移归零、透明度线性 83 ms 淡出后卸载；减少动效直接终态。
- **工程验证（按用户要求只编译 Popup 样张）**。`cargo fmt --all --check`、`cargo clippy --locked -p fluent-nsh --all-targets -- -D warnings`、`cargo test --locked -p fluent-nsh --lib popup`（16 项通过，其中 15 项 `controls::popup` 与 1 项匹配过滤器的 `calendar_date_picker` 动效测试）、`cargo build --locked -p fluent-nsh-showcase --bin popup`、`cargo test --locked -p fluent-nsh-showcase --bin popup`（1 项通过）全部通过。日志在 `target/popup-final/{fmt,clippy,test,showcase-test,build}.log`；最终样张二进制 SHA-256 为 `6431b8be0459b1e5cbf61aa542856ef8142504f1e04d918ebfbd2f2965675b27`。未运行 `--workspace` 测试/构建、其他 Showcase 二进制与 `cargo doc`：用户明确要求只编译当前 Popup 样张，不编译其他 Showcase；共享逻辑的回归由上述定向单测与探针覆盖，其余范围未验证。
- **原生探针**。`python scripts/windows/smoke_popup.py --exe target/debug/popup.exe --out target/popup-smoke-final` 九个用例（`light`、`dark`、`high-contrast-preview`、`reduced-motion`、`no-transition`、`slide`、`overlay-on`、`no-light-dismiss`、`near-bottom`）全部通过，最终二进制哈希与构建一致，见 `target/popup-final/probe.log` 与 `target/popup-smoke-final/`。全程未调用 `SetCursorPos`/`SetForegroundWindow`，不注入真实鼠标或键盘；交互只用 `PostMessageW`、UIA 读取和 `PrintWindow`（弹层由主窗口内 overlay 承载，不创建独立 `NshPopup` 窗口，PrintWindow 直接捕获弹层；`near-bottom` 仅增加样张自身顶部留白，不移动窗口）。
- **几何与外观**。`light`：初始 `IsOpen=false`、`Opened=0`、`Closed=0`、`ActualPlacement=Auto`、`HorizontalOffset=200`、`VerticalOffset=0`，开关为 On；`Auto` 卡片宽 240 DIP ±4 px、高 95 DIP ±4 px，左缘 = 按钮左缘 + 200 DIP、顶缘与按钮顶缘对齐，卡片在客户区内；打开后焦点离开触发按钮、`IsLightDismissEnabled` 开关禁用，`Auto` 背景保持画布色 243，卡片采样 255。`dark` 背景 32、卡片 41。`high-contrast-preview` 画布与卡片内部为 0、卡片边框含 1 px 白色 255。`slide` 为 `BottomEdgeAlignedLeft`：卡片左缘对齐按钮左缘、顶缘贴按钮底缘。`near-bottom` 翻转为 `TopEdgeAlignedLeft`：左缘对齐、卡片底缘贴按钮顶缘，`ActualPlacement` 读数同步。`overlay-on` 背景由 243 变为 170，卡片采样 255。
- **打开轨迹**。`light`：首次可见 123.5 ms（含 83 ms 透明延迟与挂载/采样延迟）、淡入 71.6 ms（中间样本见 `show-trace.json`）、顶边 169→168（1 px 容差）、最后可见 795.2 ms。`dark`：首次可见 134.2 ms、淡入 61.1 ms、顶边 168。`overlay-on`：遮罩与卡片同帧首次变化（122.2 ms）、同帧达到终态（201.5 ms）、淡入 79.3 ms。`slide`：首次可见 129.3 ms、顶边 205→216（向下 11 px 单调）、淡入 66.6 ms、位移持续到 390.0 ms（首可见后 260.7 ms）。`near-bottom`：首次可见 122.9 ms、顶边 613→602（向上 11 px 单调）、淡入 60.5 ms、位移持续到 280.1 ms（首可见后 157.2 ms）。
- **关闭轨迹**。`light`：完整保持到 24.6 ms，样本 `255→254→252→250→249→247→245`，淡出 60.5 ms，85.1 ms 最后可见，97.1 ms 卸载，顶边保持 168。`dark`：淡出 60.0 ms、89.0 ms 最后可见、100.8 ms 卸载。`overlay-on`：遮罩在 35.0 ms 恢复且卡片同帧开始淡出，淡出 66.2 ms，101.2 ms 最后可见，113.8 ms 卸载，淡出期间背景保持 243。`slide`：顶边保持 216，淡出 60.0 ms，101.3 ms 卸载。`near-bottom`：顶边保持 602，淡出 60.8 ms，96.5 ms 卸载。`reduced-motion` 与 `no-transition` 均为瞬切：打开首可见帧 10.7 / 17.8 ms 即终态（顶边 168、透明度满），关闭 0.0 ms 仍为终态、12.2 / 12.1 ms 前卸载，无中间透明度帧。
- **交互与回调**。`light`：`Close`、外部按压 `Show`（`Opened` 不再增加）、空白处（20, 20）按压、滑块 90% 处按压均使 `Closed` 递增 1 且焦点返回 `Show`；滑块按压被轻关闭层消费，`HorizontalOffset` 保持 200；卡片内 `Simple Popup` 文本按压不关闭；Escape 关闭且焦点返回；`IsLightDismissEnabled` 开关在关闭后恢复可用。`no-light-dismiss`：点击滑块 30% 处改变 `HorizontalOffset`，弹层随偏移实时移动（卡片左缘与偏移增量一致），弹层保持打开且 `Opened=1/Closed=0`；Escape 与空白处按压不关闭；`Close` 关闭后焦点不返回 `Show`。
- **定向反例**。`python scripts/windows/test_smoke_popup.py -v` 共 26 项通过，见 `target/popup-final/py-tests.log`：`check_show`/`check_hide`/`check_instant_*`/`check_overlay_*` 的有效合成轨迹通过，错误方向、反向位移、缺少中间位置、缺少 83 ms 延迟、淡入过快/过慢、缺少中间透明度、淡入移动、关闭闪烁、透明度上升、关闭移动、无完整首帧、无淡出、滞留过久、未卸载、瞬切仍有淡入淡出、遮罩未出现、遮罩无延迟、遮罩与子内容不同步、遮罩滞留或随子内容淡出均按预期断言失败。
- **未验证与偏差**。未在真实 WinUI 环境逐帧采集同一操作视频，上游参数来自固定提交源码；弹层由窗口内 overlay 承载并限制在窗口内，无独立原生窗口、系统阴影、Acrylic 与 `ShouldConstrainToRootBounds`；`Auto` 遮罩不做 Xbox 检测；未用真实系统高对比度主题或真实系统减少动效开关运行（仅主题预览/强制），多显示器/负坐标/DPI 切换、macOS 运行、RTL 样张、屏幕阅读器完整朗读、IME、触摸及窄窗口长文本未验证；`--workspace` 检查与 `cargo doc` 因只编译 Popup 样张的限制未运行。详见 [Popup 规范](controls/popup.md)。

## CalendarDatePicker 合并到 main（2026-12-28）

基线：`main` 的 `099c227`（Native Shell 0.11.1、CalendarView 边界修复、ColorPicker）与分支 `CalendarDatePicker` 的 `d9be866` 合并。自动合并冲突仅在 `src/globalization/mod.rs`（保留 main 的 `(Rc<Parts>, bool)` 缓存与分支的 `formatted` 缓存）和本文件（保留双方记录）；合并后 CalendarView 同时保留 main 的历法边界/额外行修复与分支的 `CalendarViewRange`、`framed`、`grid_ref` 内部入口。环境：Windows 11 x64 26300、150% DPI、NSH 0.11.1、rustc 1.98.0、Python 3.14.7 / Pillow 13.0.0。

- **工程验证**。`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`（379 项库单测、3 项样张单测与 5 项文档测试通过，0 失败，5 项文档测试忽略；含 `calendar_date_picker` 8 项、`calendar_view`、`globalization` 与合并进来的 ColorPicker/CalendarView 测试）、`cargo build --workspace --bins --locked`、`cargo deny --locked check`（`advisories ok, bans ok, licenses ok, sources ok`）均通过。日志在 `target/merge-final/{fmt,clippy,test,build,deny}.log`。
- **文档构建**。rustup 1.98.0 工具链置于 PATH 最前、清空 `RUSTC_WRAPPER`、`RUSTDOCFLAGS="-D warnings"`、独立目标目录 `target/merge-final/doc`。MSVC 14.50 在编译 `zstd-sys` 的 `-Z7` 调试记录时返回 D8050，改为 `CARGO_PROFILE_DEV_DEBUG=0` 后库与 Showcase 文档无警告通过，见 `target/merge-final/doc.log`。
- **原生探针**。`python scripts/windows/smoke_calendar_date_picker.py --exe target/debug/calendar_date_picker.exe --out target/probe/calendar-date-picker-merge` 六个用例（`light`、`dark`、`high-contrast-preview`、`reduced-motion`、`disabled`、`near-bottom`）全部通过；最终样张二进制 SHA-256 为 `924047ad2489feedd0f99531d00caadcaeb6e20e4c529198c6f9c619c6ff0805`，见 `target/merge-final/probe.log` 与 `target/probe/calendar-date-picker-merge/`。探针修正了证据截图选取：原先要求同一帧同时落在 30%–80% 亮度与中间顶边位置，NSH 0.11.1 采样抖动时两者可能错开导致 `StopIteration`；现改为优先选中间顶边帧并按亮度接近 55% 取图，`check_show`/`check_hide` 的方向、单调、至少 3 个位置、至少 2 个中间透明度、时长、连续挂载等断言未放宽。`python -m unittest discover -s scripts/windows -p 'test_*.py' -v` 21 项通过，见 `target/merge-final/py-tests.log`。
- **合并后动效实测**。`light` 打开首次可见 140.1 ms（延迟 109.6 ms）、顶边 46→57（11 px）、淡入 72.9 ms、位移持续到 330.4 ms；`near-bottom` 首次可见 123.7 ms（延迟 95.1 ms）、顶边 69→56（13 px）、淡入 88.6 ms、位移持续到 308.4 ms；几何为 `light` 表面 `[804,702,1235,1203]` / 字段 `[794,648,1244,696]` / 间隙 6 px，`near-bottom` 表面 `[107,1009,538,1510]` / 字段 `[97,1516,547,1564]` / 间隙 6 px。字段关闭完整保持到 15.7 ms、样本 `255→235→193→161→147→127→89→45→12`、淡出 79.0 ms、94.7 ms 最后可见、105.9 ms 卸载；空白处关闭完整保持到 12.1 ms、样本 `255→240→214→207→142→126→107→69→69→12`、淡出 79.3 ms、91.4 ms 最后可见、105.5 ms 卸载；两条路径均从首次可见到卸载无 `None` 间隙。`reduced-motion` 首可见帧 36.6 ms 即顶边 57、透明度 255，关闭 0.1 ms 仍为终态、10.2 ms 前卸载。`interrupt_show` 首可见 123.5 ms、顶边 44→57、关闭段样本 `44→40→32→24→17→13→2`、209.0 ms 最后可见、220.5 ms 卸载且无重挂载；`interrupt_hide` 淡出最低 182 后回升至 255、顶边保持 57、0.30 s 内保持打开。
- **未验证项**。沿用分支既有验证记录：未在真实系统高对比度/减少动效开关、多显示器/负坐标/DPI 切换、macOS 运行环境、屏幕阅读器完整朗读、IME、触摸和窄窗口长文本下复验；字段仍无 UIA `ValuePattern`。

## CalendarView 十年视图跨界选择（2026-12-28）

基线 `6deee1d`，Windows x86_64、NSH 0.9.0。以公历 2239-09-29（希伯来历 5999 年）为锚点。旧逻辑在选择年份时直接相减两种纪年，且下一年探测跳过了公历 2239 年的剩余部分。仅修复点击后，年份单元格测试实测第一个回退年份为 2240，期望 2239。现在跨界探测在 390 天内二分寻找当前年份结束后的第一天，点击跨界年份直接使用单元格日期。

`cargo test --locked --lib decade_click` 通过。NSH 内存挂载后两次激活标题，点击 2239 年单元格，确认返回年份视图、标题对应目标年份、未发出选中日期提案。纯逻辑检查正反向的公历日期和视图层级。日志见 `target/decade-click.log`、`target/decade-click2.log`。未改动画参数，未打开桌面窗口或在 macOS 实机运行。

## CalendarView 原生历法边界（2026-12-28）

基线 `4ea33b1`，Windows x86_64、NSH 0.9.0。希伯来历年视图从公历 2239-09-29 到 2239-10-01，旧版把 5999 年和回退的 2239 年相减，得到 -11626 行。仅测试行差，未实际创建异常数量的节点。修复后同一输入为 0 行、0 DIP、0 ms，直接进入目标页。

`cargo test --lib --locked calendar_view` 通过 12 项。以每种历法实际能否转换日期为判据，在 Windows 上二分定位 6 种历法上下界，覆盖 3 种视图和两个方向，包含未结束动画的额外行。验证单次大跨度跳转、连续翻页重新开始、快速反向、缩放和减少动效的额外行总数不超过 12。正常翻页沿用 300 ms 曲线和中间帧采样。日志见 `target/boundary-before.log` 和 `target/boundary-after.log`。未操作桌面或实测 macOS。
## CalendarDatePicker 关闭窗口闪烁修复（2026-12-28）

基线 `04142d5` 加本次未提交变更，工作树/分支 `CalendarDatePicker`，Windows 11 x64 26300、150% DPI、NSH 0.9.0、rustc 1.98.0、Python 3.14.7 / Pillow 13.0.0。用户反馈点击空白处 CalendarView 消失会卡顿一下。

- **旧版现象**。不移动真实鼠标、不激活窗口，仅用 `EnumWindows`/`IsWindowVisible` 轮询样张进程的 `NshPopup` 窗口，并对点击空白、字段与 Escape 三种关闭路径采样：每次关闭在约 58–80 ms 先隐藏或销毁 popup 窗口，约 76–103 ms 又显示窗口并继续淡出，随后约 172–206 ms 最终隐藏/销毁，造成一次可见的消失—重现闪烁。旧探针轨迹 `target/probe/calendar-date-picker/light/hide-trace.json` 与 `interrupt-show-trace.json` 中也存在关闭过程中的 `top=None` 间隙；旧 `check_hide` 只检查淡出段连续挂载，放过了淡出前的窗口消失。
- **根因与修复**。浮层挂载条件原为 `is_open || closing`；`is_open` 变 false 时 region 条件先求值并卸载浮层，`closing = true` 要到随后用户 effect 才写入，下一帧重新挂载导致窗口闪烁。现新增独立 `mounted` 信号，`when` 只读 `mounted`；打开时置 true，普通淡出结束、减少动效关闭提交或减少动效切换完成时才置 false。公开 API、PopupThemeTransition 时长/曲线、焦点和回调语义未改。
- **修复后复测**。`target/fix-final/visibility.log` 中点击空白（3 轮）、Escape（2 轮）和字段（2 轮）均只有一次连续的“可见 → 隐藏/销毁”，无隐藏后重现；`control` 空等期间窗口保持可见。探针新增外部空白关闭轨迹并收紧 `check_hide` / `interrupt_show` 为从首次可见到卸载全程不得出现 `None` 帧：`target/probe/calendar-date-picker-fix/light/outside-hide-trace.json` 为 0.0 ms 首次可见、5.9 ms 前保持 255、样本 `255→245→226→184→…→69→33→12`、淡出 97.1 ms、116.1 ms 卸载，顶边全程 57 且无间隙；字段关闭轨迹 0.5 ms 首次可见、23.2 ms 前保持 255、样本 `255→233→191→172→…→69→25`、淡出 84.3 ms、119.5 ms 卸载，无间隙；`interrupt-show` 轨迹顶边 44→47→57、透明度 84→69→56→38→31→19→9、最后可见 282.5 ms、约 288 ms 卸载，无间隙；`reduced-motion` 关闭可见帧到 0.1 ms，10.2 ms 前卸载。其余 `dark`、`high-contrast-preview`、`disabled`、`near-bottom` 用例通过；`light` 打开轨迹为首次可见 194.7 ms（延迟 101.2 ms）、顶边 44→56（12 px）、淡入 99.6 ms、位移持续到 375.9 ms，`near-bottom` 首次可见 184.7 ms（延迟 99.4 ms）、顶边 69→56（13 px）、淡入 85.1 ms。
- **回归与工程验证**。新增反例 `test_hide_window_blink_fails` 与收紧后的 `check_hide` 要求关闭过程中出现隐藏帧即失败（旧 `target/probe/calendar-date-picker/light/hide-trace.json` 会报 `popup window vanished while closing`）；`python -m unittest discover -s scripts/windows -p 'test_*.py' -v` 共 21 项通过。`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`（371 通过、0 失败、5 忽略）、`cargo build --workspace --bins --locked`、`cargo deny --locked check` 均通过；文档按既有变通（rustup 1.98.0 PATH 前置、清空 `RUSTC_WRAPPER`、`RUSTDOCFLAGS="-D warnings"`、独立目标目录 `target/final/doc`）通过。日志在 `target/fix-final/{fmt,clippy,test,build,deny,doc,py-tests,probe,visibility}.log`；最终样张二进制 SHA-256 为 `4eff1c6641ba99b3c486777beb5fc718af0160830743859b74bedecf8f7b833e`。未验证项沿用上一节：未在真实系统高对比度/减少动效开关、多显示器/负坐标/DPI 切换、macOS 运行环境复验。

## CalendarDatePicker（2026-12-28）

基线 `4ea33b1` 加本次未提交变更，工作树 `CalendarDatePicker`（分支 `CalendarDatePicker`），Windows 11 x64 26300、150% DPI、NSH 0.9.0、rustc 1.98.0、Python 3.14.7 / Pillow 13.0.0。对照官方提交 `144a053`（含 `CalendarDatePicker_themeresources.xaml`、`CalendarView_themeresources.xaml`、`FlyoutBase_partial.cpp`、`calendardatepicker_partial.cpp`）与 Gallery `6da9e3a`。浮层直接复用现有 CalendarView 的内部入口 `fluent_calendar_view_with`，不自绘日历；探针在弹层内用 UIA 核对了月份标题按钮、42 个 ISO 日期按钮与 7 个星期文本。

- **官方实现核对**。CalendarDatePicker 模板将 `FlyoutPresenter` 的 `Padding`、`BorderThickness` 清为 0，只保留内部 CalendarView 的 1 DIP 边框（高对比度也为 1 DIP），区别于通用 `FlyoutPresenter` 的 1 DIP / 高对比度 2 DIP；浮层圆角取 `OverlayCornerRadius`（8 DIP）。`PopupThemeTransition` 在 `Bottom` 从 `-50` DIP、`Top` 从 `+50` DIP 平移，367 ms、`cubic-bezier(0.1,0.9,0.2,1.0)`；透明度线性 83 ms、延迟 83 ms；关闭平移归零并线性 83 ms 淡出。字段状态全部为 `DiscreteObjectKeyFrame KeyTime="0"`，无 `BrushTransition`。选中日期先请求关闭再写日期，再次激活已选日期清空并保持打开；`OnIsEnabledChanged` 只更新视觉状态，不关闭已打开的浮层。
- **工程验证**。`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`、`cargo build --workspace --bins --locked`、`cargo deny --locked check` 均通过。测试 371 项通过、0 项失败、5 项忽略（含文档测试 5 项通过、5 项忽略）；`calendar_date_picker` 8 项、`calendar_view` 9 项、`globalization` 4 项及样张测试 1 项通过。`cargo deny` 保留重复依赖与两条未命中豁免的警告，结果为 `advisories ok, bans ok, licenses ok, sources ok`。日志在 `target/final/{fmt,clippy,test,build,deny}.log`；最终样张二进制 SHA-256 为 `38687f75de2cf35f065671d6bcf2571797bfa5310e3148083d6de8b3be46f49f`。
- **文档构建**。默认定制 Cargo 执行 `cargo doc --workspace --no-deps --locked` 在 `fluent-nsh-showcase` 的 rustdoc 阶段重复等待文件锁（与历史记录相同的环境问题）；直接调用工具链官方 Cargo 又因 PATH 中定制 `rustc` 报 `not applicable to stable toolchain`。按既有做法把 rustup 1.98.0 工具链目录置于 PATH 最前、清空 `RUSTC_WRAPPER`，设置 `RUSTDOCFLAGS="-D warnings"`，在独立目标目录 `target/final/doc` 运行 `cargo doc --offline --locked --workspace --no-deps --target-dir target/final/doc`，库与 Showcase 文档无警告通过，见 `target/final/doc.log`。
- **原生探针**。`python scripts/windows/smoke_calendar_date_picker.py --exe target/debug/calendar_date_picker.exe --out target/probe/calendar-date-picker` 六个用例全部通过，最终二进制哈希与构建一致，见 `target/final/probe.log` 与 `target/probe/calendar-date-picker/`。全程未调用 `SetCursorPos`/`SetForegroundWindow`，不注入真实鼠标或键盘；交互只用 `PostMessageW`、UIA 读取和 `PrintWindow`，`near-bottom` 仅用 `SetWindowPos(... NOSIZE|NOZORDER)` 移动样张自身窗口。`light` 静态几何为表面 `[74,381,506,883]`、字段 `[65,327,515,375]`、间隙 6 px；`near-bottom` 将字段置于工作区底部，表面 `[106,1008,538,1510]`、字段 `[97,1516,547,1564]`，翻到字段上方且间隙 6 px。几何边界含阴影/抗锯齿边缘取整。
- **打开轨迹（`light`）**。弹窗窗口在点击后 99.8 ms 首次可捕获，198.9 ms 首次出现可见像素（延迟 99.1 ms，含官方 83 ms 透明延迟与窗口/渲染延迟）；首可见帧顶边 44，终态 57，位移 13 px 且单调向下，透明度样本 `5→76→137→162→194→230→255`，淡入 96.0 ms；淡入完成后位移仍持续到 398.0 ms，轨迹最后可见于 701.6 ms。`near-bottom` 为向上位移：首次可见 208.6 ms、延迟 120.2 ms，顶边 65→56（9 px 单调向上），淡入 62.0 ms，位移持续到 392.4 ms。`dark` 与高对比度预览核对强调色、表面/主题色与高对比度 1 DIP 边框，`disabled` 核对字段不可展开及启用后可选日。
- **关闭轨迹（`light`）**。点击字段关闭后，首帧仍为完整打开的 255 透明度，73.4 ms 前完整保持，随后顶边连续保持 57、样本 `255→237→218→199→…→142→104→46→33`（整体非增），淡出 79.1 ms，152.5 ms 最后可见、164.9 ms 卸载。探针允许关闭首帧到连续淡出段最多 1 px 的透明边缘/子像素差，但淡出期间 >1 px 位移、透明度上升、卸载断开或最终未消失均失败；本轮淡出段顶边全部为 57。
- **减少动效**。`reduced-motion` 打开时首可见帧 101.5 ms 即为顶边 57、透明度 255 的终态，所有可见帧保持终态（无位移或中间透明度）；关闭可见帧保持 255 到 47.1 ms，53.5 ms 前即卸载，无淡出帧。
- **中断**。`interrupt_show` 在打开首可见帧后立即再次点击字段：首可见 182.0 ms、顶部按 44→48→50→51→57 过渡，关闭段落在终态 57 后透明度从 108 降至 8，约 315 ms 卸载；结束后 0.45 s 内无弹窗重挂载，日期与回调次数不变。`interrupt_hide` 在关闭淡出途中再次点击字段：淡出最低到样本 94 后回升 `126→144→167→…→230→255`，顶部全程保持 57；随后 0.30 s 内弹窗保持挂载、UIA 状态为 `Expanded`，日期未变。
- **交互与容差**。选日写回并关闭、再次选已选日清空且保持打开、`Changes` 精确为 1/2/3、Escape / 外部点击 / 字段点击关闭、Space / Enter 打开、禁用态、CalendarView 月/年/日 UIA 节点与键盘导航均通过。动效阈值：首次可见延迟 `>=40 ms` 用于发现透明延迟缺失（不宣称等于 83 ms），淡入 `40..260 ms` 且至少两个中间透明度，位移要求正确方向、单调、至少 3 个位置且淡入后仍持续，关闭要求连续挂载、非增透明度和最终卸载。
- **定向反例**。`python -m unittest discover -s scripts/windows -p 'test_*.py' -v` 共 20 项通过（其中 `test_smoke_calendar_date_picker.py` 9 项），覆盖错误位移方向、反向位移、跳过中间位置、缺少 83 ms 延迟、跳过淡入、关闭时移动、关闭无淡出、淡出变亮/中途卸载均能被断言发现；现有 `smoke_session` 与 `smoke_rich_edit_math_editor` 测试同时通过，见 `target/final/py-tests.log`。
- **未验证与偏差**。未在真实 WinUI 环境逐帧采集同一操作视频，上游参数依据固定提交源码；macOS Foundation 格式器适配仅做源码静态检查，未交叉编译或运行；未用真实系统高对比度主题或真实系统减少动效开关运行（仅主题预览/强制），多显示器/负坐标/DPI 切换、屏幕阅读器完整朗读、IME、触摸及窄窗口长文本截断未验证；字段使用 NSH 按钮，UIA 无官方 `ValuePattern`。详见 [CalendarDatePicker 规范](controls/calendar-date-picker.md)。

## CalendarView 原生全球化（2026-12-28）

基线 `0ceda29`，Windows x86_64、NSH 0.9.0。原实现固定周日开头，手写中英文，泰历仅偏移年份。现用原生格式器和历法边界，样张提供 20 个语言区域选项、System 和 6 种历法。Windows 首次使用完整月份模板时中文标题测试未找到“2026年12月”，切换为系统的 `month year` 模板后，同一断言和分段字重通过。

- `cargo test --workspace --locked` 在后台通过 361 项，忽略 5 项。见 `target/glob-all.log`。原有翻页、反向、中间帧、缩放和减少动效测试通过，未修改动效时长或曲线。
- Windows 原生测试覆盖系统语言、法德英日月份和周起点、6 种历法的月年边界、希伯来历 5784 年 13 个月、尼散月跨年往返，以及月视图和年份视图间保持公历日期。希伯来历按闰月累计量对齐相邻页的行。
- `cargo clippy --locked --workspace --all-targets -- -D warnings` 通过。无桌面交互，未核对真实字体、截断或弹层位置。
- Apple Silicon 目标单独对 `src/globalization/mod.rs`、Foundation 适配及测试执行类型检查，通过。临时检查包用同版 objc2 重导出，未包含控件，故有一条未使用网格方法的警告。见 `target/foundation-only.log`。整库交叉检查缺少 macOS SDK 的 `os/log.h`，见 `target/mac-clang.log`。未在 macOS 运行。

## ComboBox 字母下伸部（2026-12-28）

基线 `7344b41`，Windows x86_64、NSH 0.9.0。CalendarView 样张的 `Single`、`GregorianCalendar` 和 `English` 复用 `fluent_combo_box`。用户截图中字段里的 `g` 底部被截，标题 `Language` 完整。用 NSH 的 `DWriteTextEngine` 无窗口挂载时，旧代码的 `English` 内容区为 18 DIP，标题为 20 DIP，20 DIP 断言失败。为字段值和共用的占位符设置 20 DIP 行高后，三个值及标题的内容区均为 20 DIP。字段高度仍为 32 DIP，未改弹层行或动画。

`cargo test --locked --lib combo_box` 五项通过，包含上述回归测试及原有动效测试。日志见 `target/descender-before.log`、`target/descender-after.log`。未启动真实窗口，未进行原生像素复验。

## CalendarView 初始状态和字重（2026-12-28）

基线 `7681c86`，Windows x86_64、NSH 0.9.0。Showcase 初始选择为空，仍从系统本地日期定位今天。无窗口挂载样张检查今天的框为 38 × 38 DIP、半径 19 DIP、零描边、有填充，且无日期选中。直径沿用参考图约 40 DIP 格内的 38 DIP 圆，选中外圈在原直径内绘制。WinUI 模板 `CalendarViewWeekDayFontWeight` 为 SemiBold。无窗口挂载控件检查七个英文星期为 600、中文年月标题依次为 600 / 400 / 600 / 400，英文标题保持 600。`cargo test --locked --lib calendar_view` 八项通过，见 `target/type-test.log`。未修改动画，未打开桌面窗口核对实际字体和像素。

## CalendarView 同心外圈（2026-12-28）

基线 `448bfc9`。用户的 72 × 69 像素截图中，选中今天的蓝边右上细、右下粗。将三层独立布局改为一张画布。`cargo test --locked --lib calendar_view` 七项通过，挂载测试检查画布命令圆心均为 (19, 19)，半径依次为 19、18、16 DIP。150% 缩放时外沿理论宽度 1.5 像素。两轮悬停和离开只改变中心画刷。见 `target/geometry.log`。未启动桌面窗口，未实测修正后的屏幕像素。未改变翻页或缩放动画。

## CalendarView 样张本地日期（2026-12-28）

基线 `6933e2c`。样张复用 `CalendarViewSettings` 的本地日期作为初始选择，Windows 探针按当月推导六周范围。`cargo test --locked -p fluent-nsh-showcase --bin calendar_view -- --nocapture` 无窗口挂载样张，读取选中日期为 `2026-12-28`，与 Windows `Get-Date` 一致。样张构建、定向 Clippy、格式和探针语法检查通过。未启动桌面探针，未测试跨午夜自动刷新。

## CalendarView 选中环与导航按钮（2026-12-27）

基线 `8f3a0b2`，Windows x86_64、rustc 1.98.0、NSH 0.9.0。根据两张用户截图修正选中今天的悬停状态和当前月份的额外焦点圈。原先用普通焦点事件画圈，鼠标按下后可能再次收到焦点事件。现在由网格的 `focus-visible` 状态驱动键盘焦点环。今天的选中样式改用三个同心填充，白色层不再随悬停隐藏。导航按钮从相邻的 38 DIP 方块改为 32 × 34 DIP，间距 6 DIP，图标可见宽度约 8 DIP。

`cargo test --locked --lib calendar_view -- --nocapture` 七项通过，见 `target/rings2.log`。无窗口挂载测试检查导航按钮的实际布局、今天和当前月年的零描边、选中今天后连续两轮悬停与移出，确认外层底色和白色层保持，中心填充随状态切换。未改翻页或缩放动画，未运行桌面探针，原生焦点和不同缩放下的像素对齐未实测。

## CalendarView 样式与翻页复核（2026-12-27）

基线 `2914835`，Windows x86_64、rustc 1.98.0、NSH 0.9.0。对照用户提供的六张参考图、WinUI `144a053` 的圆形模板、`CalendarViewBaseItemChrome` 和 `ScrollToDateWithAnimation`。旧实现日期悬停加深边线，选中线 2 DIP，月和年选择页只有三行，翻页位移固定为 40 DIP。修正后标题靠左，采用内置 Filled caret，两种选择页均为四行。公开 API 未变。

`cargo test --locked --lib calendar_view -- --nocapture` 七项通过，见 `target/scope3.log`。无窗口 `Core` 挂载测试在日期、月份和年份页分别注入 HOVERED 和清除状态，检查普通项与当前项的背景变化和透明边线。选中今天检查 2 DIP 内环，方向键后 Enter 检查 1 DIP 强调色选中线。回归测试曾捕获焦点色覆盖选中线，修正后焦点环独立绘制。跨页测试检查相同行坐标对应同一日期，包含 2026-12 和 2026-08 等不同周数的月份。

工作区格式、Clippy（所有目标，警告视为错误）、所有样张构建、Rust 1.98.0 官方 Cargo 文档生成及全量测试通过。348 项库测试、1 项样张测试、5 项文档测试通过，另有 5 项忽略。日志见 `target/scope-clippy.log`、`target/scope-build.log`、`target/scope-doc.log` 和 `target/scope-tests.log`。

`sample_driver` 每 10 ms 取样。12 月前后翻页位移从 ±160 DIP 经 10 ms 的 ±159.60、150 ms 的 ±35.91，到 300 ms 归零。月份网格向后翻年为 210 → 209.48 → 47.13 → 0 DIP；年代网格前一页为 −140 → −139.65 → −31.42 → 0 DIP，后一页为 210 DIP。减少动效检查零位移。系统滚动时间曲线采用近似，未实测桌面帧、快速中断、主题、DPI 和原生输入。测试未接管桌面或关闭已有样张。

## CalendarView（2026-12-27）

基线 `5a6178d` 加本次 CalendarView 变更，Windows x86_64、rustc 1.98.0、NSH 0.9.0。按用户要求不启动窗口、不注入桌面输入。用 `cargo test --locked --lib calendar_view -- --nocapture` 运行六项测试，通过。`Core` 和 `ApproxTextEngine` 在内存中挂载实际元素，按 ISO 标签定位 2026-12-26 并发送 Press，再向 284 DIP 高的键盘网格发送 ArrowRight、Enter，观察到两次提案分别为 26 日和 27 日。日期测试覆盖六周、跨年、闰年、边界、三级切换、佛历和离散多选。

工作区 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`、`cargo build --workspace --bins --locked` 通过。库测试 347 项、样张测试 1 项、文档测试 5 项通过，另有 5 项忽略。`cargo deny --locked check` 四类检查通过，保留重复依赖和未命中豁免等警告。日志见工作树 `target/final-clippy.log`、`target/final-tests.log`、`target/build.log`、`target/deny.log`。

默认 Cargo 的文档构建在并行和单任务模式下均等待同一文件锁，改用 `rustup run 1.98.0 cargo doc --workspace --no-deps --locked` 通过，见 `target/doc-stock.log`。

NSH `sample_driver` 每 10 ms 采样。翻页位移起点 ±40 DIP，10 ms 为 ±39.77，100 ms 为 ±8.98，200 ms 归零。上钻和返回从 1.29 / 0.84 开始，180 ms 为 1.060 / 0.967，350 ms 到 1。标题 90 ms 透明度 0.820，167 ms 到 1。网格 180 ms 透明度 0.793，350 ms 到 1。减少动效参数直接取终值。日志为工作树 `target/mount4.log`。仅验证驱动曲线及状态，未采集真实帧、快速中断、原生焦点、UIA、DPI 和主题截图，未做定向破坏。`scripts/windows/smoke_calendar_view.py` 仅检查 Python 语法，未启动桌面探针。


各节只记录当时版本和环境的验证结果，不代表当前工作区已复验。`target/` 下的证据为本地产物。

## 早期库验证（NSH 0.7.2）

Windows x64 10.0.26200、150% DPI。以下为历史集成环境中的观测，不等同于独立控件保证。

- TextInput：在 `c5b7aea` 上先激活微软拼音并用 Windows Forms 作对照，确认 `hanzi` 加空格提交「汉字」，预编辑有下划线，候选窗在光标旁。仅切换键盘布局不足以验证组字。
- Dialog 和 Carousel：`fd75385` 下复验真实系统减少动效和高对比黑色主题。`9d98eaa` 下观察到 Escape 后 UIA 焦点已归还，但讲述人未必自动重读触发器。
- 图标：`330207a` 加工作树修改，Fluent System Icons 快照归档 SHA-256 为 `64cd92577fd2a47a7dca08607d1450716b604624e3ee750c3a0bcd77cb256f4d`，生成器 `--check` 通过。
- 窗口：`5431413` 加工作树修改，临时独立调用方通过公开 API 在同一 HWND 验证 Solid → Mica → Solid 的 DWM 值和像素。

## 按钮边框

对照 WinUI 3 Gallery 的按钮截图核对官方源码：`Button_themeresources.xaml` 的 `ButtonBorderBrush` 指向 `ControlElevationBorderBrush`，`AccentButtonBorderBrush` 指向 `AccentControlElevationBorderBrush`，两者都定义在 `Common_themeresources_any.xaml`：

- 形状：`LinearGradientBrush`，`MappingMode="Absolute"`、`StartPoint="0,0"`、`EndPoint="0,3"`，因此只有控件顶部（或翻转后的底部）三个像素处于渐变里；`0.33` 处是 `ControlStrokeColorSecondary`，`1.0` 处是 `ControlStrokeColorDefault`。
- 翻转：**浅色字典**的 `ControlElevationBorderBrush`（第 382 行）带 `RelativeTransform` 的 `ScaleTransform ScaleY="-1" CenterY="0.5"`，深色字典的同一笔刷（第 186 行）**不带**。`AccentControlElevationBorderBrush` 两套字典都带翻转（第 198、397 行）。高对比度字典把两者都换成 `SystemColorWindowTextColor` 的纯色（第 506、508 行）。
- 于是：浅色默认按钮的强边在**底**（16.1% 黑），顶边与两侧是 6%；深色默认按钮的强边在**顶**（9.4% 白），底边与两侧是 7.1%；强调按钮两种主题的强边都在**底**（浅色 40% 黑、深色 13.7% 黑），其余三边 7.8% 白。
- 浅色 token：`#29000000`（16.1%）、`#0F000000`（5.9%）；强调 `#66000000`（40%）、`#14FFFFFF`（7.8%）。深色：`#18FFFFFF`（9.4%）、`#12FFFFFF`（7.1%）；强调 `#23000000`（13.7%）、`#14FFFFFF`（7.8%）。按下与禁用时普通按钮退成纯色柔端，强调按钮的边框为透明。

第一版实现把强边固定在顶部，相当于把深色字典的行为套到了浅色上——这是看图时被指出"加反了"的地方。现在按字典分开：[`Palette`](../src/theme.rs) 的内部颜色常量提供普通和强调描边的强弱两端，`src/controls.rs` 先用浅色字典的顺序铺顶底，再用 `dark(|style| ...)` 变体把两者对调；NSH 的边框只能逐边单色，所以强端独占一条边，三像素的过渡没有画。

150% DPI 历史取样：浅色 Standard button 顶边 `(240, 240, 240)` = 5.9% 黑叠在 `#FFFFFF` 上、底边 `(214, 214, 214)` = 16.1%；Primary 顶边 `(34, 120, 194)` = 7.8% 白、底边 `(9, 65, 113)` = 40% 黑。深色 Standard 顶边 `(61, 61, 61)` = 9.4% 白叠在 `(41, 41, 41)` 上、底边 `(56, 56, 56)` = 7.1%；Primary 底边 `(15, 81, 141)` = 13.7% 黑叠在 `(17, 94, 163)` 上。高对比度预览下边缘为白色墨色、与黑色填充相差 200 以上。

边界：我们只复刻"一条强边 + 三条柔边"，没有那三个像素的竖直渐变，所以 100% DPI 下强边是一行而不是三行由深到浅；Fluent 2 Web 的按钮本来就是四边同色（`colorNeutralStroke1`），改完后不再与 Web 一致，这是向 WinUI 靠拢的有意取舍。真实系统高对比度主题、其他 DPI 与 100% 缩放未复验。

### 2026-12-12 Accent 底边与填充贴合

基准 `3fa30f5` 加未提交工作树，Windows 11 x64 26300、150% DPI、NSH 0.9.0、rustc 1.98.0。常规主题的 Accent 改为先铺到外沿再叠绘描边，保留原有布局、命中区域和公开 API。只改变[按钮外壳](../src/controls/button.rs)的绘制，不改共享色值或 ToggleButton。

- **回归对照**。在[原生探针](../scripts/windows/smoke_button_specimen.py)中沿按钮宽度的 1/4、1/2、3/4 扫描底部，核对填充到强边的连续色值和末行合成色。旧版两种主题均失败：浅色底部两行灰度 194、146，深色 30、28。修复后浅色从 `(0,103,192)` 经 `(0,82,154)` 到 `(0,62,115)`，深色从 `(76,194,255)` 经 `(71,181,238)` 到 `(66,167,220)`。[浅色对照，左旧右新](../target/accent-edge/comparison.png) · [深色](../target/accent-edge/new-dark.png)。
- **通过**。`python scripts/windows/smoke_button_specimen.py --out target/accent-edge/full` 覆盖静止、悬停、按下、松开和 `--disable-accent`，另验高对比度预览配色、减少动效及原交互。工作区 fmt、Clippy、测试、二进制构建、离线 Rustdoc（独立目标目录 `target/a4/docs`）通过。`cargo deny --offline --locked check` 通过，有重复依赖和未命中忽略项警告；本地公告库 `9af89d8`（2026-12-11），两条未命中公告均未标撤回，未在线核对包撤回状态。日志在 `target/accent-edge/`。
- **共享外壳**。RepeatButton 独立探针和 DropDownButton 浅深色触发器的 `check_pixels`、`trigger_pixels` 通过。完整 DropDownButton 探针在 `check_menu_motion` 报 `menu did not reach its full height`，不能据此判定菜单动效。相同坐标的[宿主截图](../target/accent-edge/drop_down_button/host.png)只有背景（采样列 243），[桌面截图](../target/accent-edge/drop_down_button/screen.png)含独立菜单（248–249）；后续由菜单探针维护者处理跨窗口采样，本次不调整菜单或放宽断言。
- **未验证**。其他 DPI、真实系统对比度与动画开关、macOS 原生渲染。

## 按钮字重

WinUI 的 `Button_themeresources.xaml` 给 Button 样式设的是 `FontWeight="Normal"`、`FontSize="{ThemeResource ControlContentThemeFontSize}"`（14 DIP）与 `FontFamily="{ThemeResource ContentControlThemeFontFamily}"`，三套内置外观都不改字重。我们的文字入口原来用 `FontWeight::SEMIBOLD`（600），所以标签偏粗、按钮也随之略宽；图形与其他内容入口本来不吃这个字重，两个入口因此也不一致。

改为 `FontWeight::NORMAL`（400），字号仍是 14 DIP。150% DPI 下量 Standard button：半粗时按钮宽 214 物理像素（143 DIP）、内部 1071 个暗像素；改成常规后宽 205（137 DIP）、738 个暗像素。

## 内容区材质

对照 WinUI 3 的 `controls/dev/NavigationView/NavigationView_themeresources.xaml`：内容区不是一种独立材质，而是在窗口材质上叠一层半透明的层。

- 键：`NavigationViewContentBackground` = `LayerFillColorDefaultBrush`（浅色、深色字典第 8、74 行）；左栏是 `NavigationViewDefaultPaneBackground` = `AcrylicInAppFillColorDefaultBrush`（in-app 亚克力），展开时换成 `SolidBackgroundFillColorTransparent`（透明）；高对比度字典把内容区换成 `SystemColorWindowColor` 实色。
- 值：`LayerFillColorDefault` 浅色 `#80FFFFFF`（50% 白）、深色 `#4C3A3A3A`（30% 的 `#3A3A3A`）；描边 `CardStrokeColorDefault` 浅色 `#0F000000`（6%）、深色 `#19000000`（10%）。
- 几何：`NavigationViewContentGridBorderThickness` = `1,1,0,0`、`NavigationViewContentGridCornerRadius` = `8,0,0,0`，高对比度字典的描边是 `SystemControlTransparentBrush`。

调用方可通过 [`navigation_view_with_content_background`](../src/navigation_view.rs) 传入 [`Palette::content_layer()`](../src/theme.rs)。默认 `navigation_view` 继续使用不透明的 `Palette::canvas`。高对比度采用同一实色且分割线透明。

像素核对（1560 × 1035 客户区、150% DPI）：内容区 `(247, 250, 252)`，正好是 50% 白叠在 Mica 的 `(238, 244, 249)` 上（`0.5 × 238 + 127.5 = 246.5`、`0.5 × 249 + 127.5 = 252`）；内容区顶边第 72 行 `(232, 235, 237)` 是内容色的 0.94 倍（6% 黑），半覆盖的第 73 行 `(240, 243, 245)`；左边在 `x = 480` 物理像素（320 DIP × 1.5）出现同样的描边。截图 `target/layer-check.png`，左上加倍后的圆角 `target/layer-corner.png`。

边界：左栏仍是透明而非 in-app 亚克力（模糊窗口内容没有实现）；层只有在窗口材质不是 Solid 时才看得出来；深色 Mica 的蓝色偏移让像素断言只能给 6 个色阶的容差；100% DPI、真实系统高对比度与 macOS 未复验。

### 内容底色填充到描边内沿

基于 `8e0b189` 和工作树中的 Button 审核修复，在 Windows x64 10.0.26200、150% DPI、Rust 1.98.0 和 NSH 0.7.2 下验证。停靠和紧凑图标栏布局采用 [WinUI Grid 的 InnerBorderEdge](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.grid.backgroundsizing) 绘制方式。内容底色从 1 DIP 上边和左边的内沿开始，外圆角为 8 DIP，内圆角为 7 DIP。共用 [NavigationView](../src/navigation_view.rs) 绘制路径适用于默认实色和调用方传入的内容底色。

- 深色 Solid 左边取样从窗口底色 `(41, 41, 41)` 到描边 `(37, 37, 37)`，再到内容 `(46, 46, 46)`。修复前第一个描边像素和窗口底色相同。[圆角前后对照](../target/navigation-inner-edge/dark-solid-comparison.png)。
- 浅色、深色 Mica 和深色 Solid 取样按相邻窗口像素计算预期描边色。旧版在浅色顶边断言失败，实测 `(232, 235, 237)`，期望 `(225, 230, 234)`。高对比度预览检查内容区和透明描边对应的黑色。
- 工作区构建、格式检查、11 项 Rust 测试、Clippy、文档及离线依赖审计通过。RustSec 缓存为 `05e4504`（2026-11-29），本轮未联网核对更新或撤回。真实系统高对比度、其他 DPI 和 macOS 桌面本轮未复验。

### 浮动侧栏 Acrylic

以 `8e0b189` 加工作树改动为基准。Windows x64 10.0.26200、150% DPI、NSH 0.7.2。浮层跟随 [WinUI NavigationView 的 Acrylic 资源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/NavigationView/NavigationView_themeresources.xaml#L5)，模糊窗口内页面，再叠加主题着色和 2% 的本地细颗粒。模糊和阴影由 NSH 绘制，混合算法有别于 WinUI Composition。

上一版深色浮层在一块空白区全部为 `(44, 44, 44)`。修复后同一区域约六成相邻像素有 1–4 级亮度差。深色浮层上方空白区和页面标题后方分别平均约 46.3 和 47.2，浅色分别约 250.3 和 245.2。放大对照保留原亮度。[深色前后与 WinUI 对照](../target/navigation-acrylic-grain/dark-grain-comparison.png)

实测关闭 Windows 透明效果时，浅色 `#F9F9F9` 和深色 `#2C2C2C` 均无颗粒，之后恢复系统设置。高对比度预览为纯黑且无阴影。[浅色](../target/navigation-acrylic-grain/normal/overlay.png) · [深色](../target/navigation-acrylic-grain/normal/overlay-dark.png) · [对比度预览](../target/navigation-acrylic-grain/contrast/overlay.png) · [深色实色回退](../target/navigation-acrylic-grain/fallback/dark-fallback.png)

深色浮层分别衰减亮度对比和色度。Windows 原生探针比较同一轮播页面的紫色预览和蓝色卡片。旧版紫色区域平均为 (65.9, 64.9, 66.8)，新版为 (73.4, 59.7, 84.8)。新版蓝色区域平均为 (33.4, 55.5, 72.2)。浅色场景也保留两张浅色卡片的色相。旧版在新增色度断言失败。新版通过标题边缘、圆角、阴影、高对比度预览和关闭透明效果检查。[原生对照](../target/navigation-acrylic-color/carousel-color-comparison.png)

工作区构建、格式检查、Clippy、11 项 Rust 测试、文档生成、离线依赖审计、Apple Silicon 交叉 Clippy均通过。真实 macOS 桌面和真实 Windows 高对比度主题本轮未复验。

## Button 审核修复复验

以 `8e0b189` 加本轮未提交改动为基准。Windows x64 10.0.26200，150% DPI，Rust 1.98.0，NSH 0.7.2。

- 外部编译确认旧版 `Palette` 和 `NavigationViewOptions` 的完整结构体字面量仍可用。
- 工作区格式检查、Clippy、11 项 Rust 测试、文档生成、构建和离线依赖审计通过。RustSec 缓存版本 `05e4504`（2026-11-29），本轮未联网核对更新或撤回。macOS Apple Silicon 目标的跨平台 Clippy 通过（macOS 14.5 SDK）。真实高对比度主题、讲述人和 macOS 桌面未复验。探针输出在 `target/button-review-fix/`。

## WinUI 样式规范对齐

以 `d715790` 加本轮未提交改动为基准。Windows x64 10.0.26200，150% DPI，Rust 1.98.0，NSH 0.7.2。按 [WinUI 样式规范](../docs/winui-style-guide.md) 修正颜色、控件度量和对话框。

- 调色板改成"最底层实色加分层"：`canvas` 取 `SolidBackgroundFillColorBase`（`#F3F3F3` / `#202020`），`ink`、`muted`、`section_border` 在给定背景上按 WinUI 的 alpha 合成，混合在线性空间完成。实测 50% 白叠在 Mica `(238, 244, 249)` 上得到 `(244, 247, 250)`，与线性混合相符，sRGB 直接插值会得到 246。卡片描边 `CardStrokeColorDefault` 浅色 6%、深色 10%。
- 按钮改为 WinUI 的 `11, 5, 11, 6` 内边距、32 DIP 高、宽度随内容（原先固定 96 DIP 最小宽），字重 400。实测 `Standard button` 134.67 × 32、`Primary style button` 160 × 32、`Subtle style button` 152 × 32 DIP。抬升描边浅色下沿 16%、深色上沿 9.4%、强调按钮两种主题都在下沿，像素实测 `(240, 240, 240)` 与 `(214, 214, 214)`，与 WinUI 的 6% / 16% 一致。
- 复选框 20 DIP 方框、4 DIP 圆角、120 DIP 最小宽；单选 20 DIP 圆点、10 DIP 内点、120 DIP 最小宽；开关轨道 40 × 20 DIP、滑块 12 DIP、行程 20 DIP。对话框按 `ContentDialogMinWidth` / `MaxWidth` 改为 320–548 DIP，底色取窗口底色、描边浅色 16%、深色卡片描边、高对比度用文字色；实测宽度 544 DIP、底色 `(243, 243, 243)`、描边 `(204, 204, 204)`。
- 侧栏补齐四态：静止透明、悬停 `SubtleFillColorSecondary`、按下 `SubtleFillColorTertiary`、选中 `Secondary` 加 3 DIP 指示条。标题栏按钮同样有按下态，高对比度沿用系统高亮色。
- 边界：强调色仍是固定蓝色而非系统强调色（NSH 无读取 API）；卡片表面保持不透明，规范表未列 `CardBackgroundFillColorDefault`；未实现文字缩放；浮动侧栏的模糊由 NSH 绘制，混合算法与 WinUI Composition 不同。100% DPI 与其他缩放、真实系统高对比度、讲述人与 macOS 桌面本轮未复验。

## Button 案例程序（showcase）

以当前未提交改动为基准，Windows x64 10.0.26200，150% DPI，NSH 0.7.2。新增 `showcase` 包，只渲染一个组件，用来逐项对照 WinUI Gallery 的 `ButtonPage.xaml`。

- 内容取自官方 `ButtonPage.xaml`（`6da9e3ab`）：`ButtonSimple`（文字按钮加 `Disable button` 与点击输出）、`ButtonWithImage`（50 × 50）、`ButtonBuiltInStyles`（WinUI 的三套内置样式 Default、Accent、Subtle）、`ButtonWrapping`（两条整宽长文本加两条 `MaxWidth=240` 换行按钮）。被官方注释掉的 `ButtonRevealStyle` 不实现。
- `specimen_theme` 支持 `--light`、`--dark`、`--high-contrast-preview`、`--reduced-motion`，探针据此产出三张渲染。
- [案例探针](../scripts/windows/smoke_button_specimen.py)通过：六个按钮与两条输出节点齐全；点文字按钮得到 `You clicked: Standard button`，第二次点击得到 `· 2 clicks`；勾选 `Disable button` 后按钮 `IsEnabled=False` 且点击不改变输出；取消勾选后再点得到 `· 3 clicks`；图形按钮点击与空格激活都生效；两个 240 DIP 上限的按钮宽度不超过 240 × 缩放且高度增长到三行，两条整宽按钮宽度不小于面板宽减 74 × 缩放；浅色、深色、高对比度三张截图的背景分别落在 `(243, 243, 243)`、`(32, 32, 32)`、`(0, 0, 0)`。
- 截图前把指针移出窗口并重发 `WM_MOUSEMOVE`，否则 `PrintWindow` 可能抓到悬停淡出的中间帧，第一条整宽按钮会显示成 `(245, 245, 245)`。
- 边界：案例程序只覆盖 Button；三套外观都是 WinUI 的内置样式，官方 Button 页同样只有这三项；真实系统高对比度、讲述人与 macOS 未在此程序上复验。

## 按钮下沿：与官方逐像素对照

用户反馈"白色为底的按钮下面那条灰色的线没有官方的深"。本轮直接打开本机安装的 WinUI 3 Gallery（`Microsoft.WinUI3ControlsGallery` 3.0.4，150% DPI）在 Button 页取像素，再与我们对齐。

- 官方实测（`Standard XAML` 按钮，UIA 屏幕坐标 `[681, 631, 248, 48]`，客户区原点 `(125, 186)`）：按钮填充 `(251, 251, 251)`，上沿与左右各两行 `(229, 229, 229)`，**下沿两行 `(204, 204, 204)`**，周围卡片 `(243, 243, 243)`。
- 差值来源：WinUI 的样式设 `BackgroundSizing="InnerBorderEdge"`，填充止于描边内沿，描边与**页面**做 alpha 合成——`ControlStrokeColorSecondary` 16.1% 黑叠在 243 上正好是 204。NSH 把描边画在填充**之上**，同样的 16.1% 白底合成得到 214，因此我们的线比官方浅 10 个色阶，正是用户看到的现象。
- 改法：`Palette::CONTROL_EDGE` / `CONTROL_EDGE_STRONG` 不再存原始 alpha，改存"WinUI 的描边色在页面底色上合成后的像素"，深色 `#303030`（48）与 `#353535`（53）。强调按钮的描边本来就叠在自己的强调色填充上，保持 alpha 不变。
- 浅色的两档按**墨量**而非像素值配平：1 DIP 在 150% 下是 1.5 设备像素，我们只能画一整行加一行半覆盖（例如 222 与 238），官方是两整行 229 / 204。按 `Σ(255−值)` 计墨量，官方上沿 52、下沿 102；取上沿 `#DEDEDE`（222/238，墨量 50，96%）与下沿 `#B6B6B6`（182/218，墨量 112，110%）最接近，深色下沿 48。
- 历史边框取样：浅色 222 / 182、深色 53 / 48；强调按钮浅色 `(34, 120, 194)` / `(9, 65, 113)`，深色 `(36, 107, 170)` / `(15, 81, 141)`。
- 新增单测 `the_elevation_edges_render_the_winui_pixels`（`src/theme.rs`）。
- 需要说明的是：本轮之后填充改为 WinUI 的 `ControlFillColorDefault`（`#B3FFFFFF` 叠在页面上即为 251），所以"我们是不透明 `#FFFFFF`"这条差异已经消失；剩下的差别只在描边内沿的合成顺序（见上一段）。

## 按钮配色与悬停：改按 WinUI 的令牌

用户看过官方 WinUI Gallery 的悬停效果后提出三条：用 WinUI 的命名（不要 Fluent Web 的 `primary/secondary/outline/subtle/transparent`）、按 WinUI 的 Button 颜色做（强调色不做系统读取，就用 WinUI 的蓝）、悬停也照 WinUI。

- 命名：`ButtonAppearance` 收成正交的三值 `Default`、`Accent`、`Subtle`，分别对应 `DefaultButtonStyle`、`AccentButtonStyle`、`SubtleButtonStyle`。原来的 `Primary/Secondary/Outline/Transparent` 全部移除，调用方同步改名。
- 填充：不再存不透明色号，改为存 WinUI 的不透明度图层——`ControlFillColorDefault #B3FFFFFF`、`…Secondary #80F9F9F9`、`…Tertiary #4DF9F9F9`、`…Disabled #4DF9F9F9`（深色 `#0FFFFFFF`／`#15FFFFFF`／`#08FFFFFF`／`#0BFFFFFF`），悬停与按压时与按钮背后的页面合成。强调色取 `SystemAccentColorDark1` 的默认值 `#0067C0`（深色取 `Light2` `#4CC2FF`），悬停／按压只把同一颜色降到 90%／80% 不透明度，文字用 `TextOnAccentFillColorPrimary`（浅色白、深色黑）。
- 实测（150% DPI，`showcase` 的 Button 案例程序，指针真实进入按钮）：浅色默认样式静止 `(251,251,251)` → 悬停 `(246,246,246)`；强调样式静止 `(0,103,192)` → 悬停 `(24,117,197)`；弱化样式静止页面 `(243,243,243)` → 悬停 `(234,234,234)`。深色分别为 `(45,45,45)` → `(50,50,50)`、`(76,194,255)` → `(72,178,233)`、`(32,32,32)` → `(45,45,45)`。与官方 WinUI Gallery 上量到的 251/246 和 `(0,103,192)`/`(25,117,197)` 一致（强调悬停差 1 个色阶，来自 90% 合成时的取整）。
- 探针：[`smoke_button_specimen.py`](../scripts/windows/smoke_button_specimen.py) 的 `check_styles` 现在同时断言静止与悬停六个数，`hover_fill` 会先把窗口抬到最前、再用 `SetCursorPos` 把指针放进按钮中心，量完移开。
- 排查记录：悬停一开始量不到，六种做法（`PostMessage`/`SendMessage` 的 `WM_MOUSEMOVE`、`SetCursorPos`、`SetForegroundWindow`、`mouse_event` 绝对移动、先移出再移入、每步等 1.5 秒）都只读到静止值。根因是坐标算错：UIA 的 `bounds` 已经是屏幕坐标，脚本又加了一次客户区原点，指针实际落在按钮外。改成直接使用 `bounds` 后一次通过。这条也写进了 `hover_fill` 的注释。
- 未验证：真实系统强调色（`HKCU\…\DWM\ColorizationColor` 变化后按钮不会跟着变，因为读不到系统色）、系统高对比度下的强调按钮、按下态与禁用态的像素（本轮只覆盖静止与悬停）、macOS 与 Linux。

## 界面字体

此前窗口内容默认继承平台字体。

- WinUI 3 的模板只写 `FontFamily="{ThemeResource ContentControlThemeFontFamily}"`，该资源是 `XamlAutoFontFamily`：Windows 11 上解析为 **Segoe UI Variable Text**，Windows 10 上回退 **Segoe UI**；两者度量相同（14 DIP 的 `Standard button` 在 150% 下都是 149 设备像素）。
- 不设族名时直接落到系统 UI 字体：本机（中文）是 **Microsoft YaHei UI**，同一串标签墨迹 163 × 17，比 Segoe UI 宽约 9%。
- 改法：新增 [`UI_FONT`](../src/theme.rs)，在 [`fluent_window`](../src/window.rs) 的内容根上按它设置族名，所有子元素继承；调用方仍可在自己的元素上覆盖。实验确认继承生效：把容器设成 `Segoe UI Variable Text` 或 `Segoe UI`，标签墨迹都是 149 × 16。
- 平台取值：`UI_FONT` 是 `Option<&str>`。Windows 是 `Some("Segoe UI")`；**macOS 与 Linux 是 `None`**，即不设族名、由 NSH 跟随平台 UI 字体（macOS 的 SF Pro、Linux 发行版自己的 UI 字体）。原因有两层：Segoe UI 只在 Windows 上安装（macOS/Linux 没有），且它是微软专有字体、不能随应用分发。若在 macOS 上强行写 `Segoe UI`，`nsh-platform-macos/src/text.rs` 的 `listed_fonts` 找不到族名，会打一条 `font family ... is not available; using the system font` 并回落到系统字体——功能不变，但每个窗口多一条无意义告警，所以改成不设。单测 `the_ui_font_follows_the_platform` 锁住这条平台差异。
- 探针加了字体证据：[案例程序探针](../scripts/windows/smoke_button_specimen.py) 的 `label_ink()` 断言 `Standard button` 的墨迹宽度等于 `round(149 × scale / 1.5) ± 5`。
- 差异与边界：只给一个族名，没有 Win11 Variable 字体的 optical size 轴；中文缺字仍由 DirectWrite 回退（与 WinUI 相同）；系统级"文字大小"缩放未验证；macOS/Linux 的字形与度量由各自系统字体决定，本仓库只有 Windows 的原生验证，macOS 仅 Apple Silicon 交叉 Clippy，因此"macOS 跟随 SF Pro"是读 NSH 源码得出的结论，未经真实窗口测量。

## 按钮填充过渡：WinUI 的 83 ms

用户要求把按钮的动画也按 WinUI 做。官方 `Button_themeresources.xaml` 里，模板的 `ContentPresenter` 带 `<BrushTransition Duration="0:0:0.083" />`；四个视觉状态用 `DiscreteObjectKeyFrame KeyTime="0"` 同时赋 Background、BorderBrush、Foreground，本身没有时长。也就是说：**只有填充在过渡，其余是瞬切**。

- 改动：`src/controls.rs` 新增 `FILL_TRANSITION_MS: f32 = 83.0`，在 `button_shell` 的 `.bg(resting)` 之后接入 `.transition_colors().duration(FILL_TRANSITION_MS)`。全仓只有这一处构造 `nsh_base::button()`，`fluent_button` 与 `fluent_button_with` 都会经过它。
- 行为：三套外观的填充改为 83 ms 淡到新值，终值不变（`check_styles` 的六个静止/悬停断言仍全部通过）。
- 现场采样（150% DPI，浅色，`PrintWindow` 逐帧取按钮左侧内 5 px）：默认 `251 → 250@58ms → 248@70ms → 246@88ms`；强调 `(0,103,192) → (8,108,194)@58ms → (16,112,195)@71ms → (23,116,197)@85ms → (24,117,197)@102ms`。
- 回归证据：探针新增 `check_transition()`，要求末帧等于悬停终值、且样本中出现严格处于两个端点之间的中间值，并打印全部样本。定向破坏（删掉 `.transition_colors()` 与 `.duration(...)` 两行、重建、只跑该检查）报
  `'Default style button' jumped from (251, 251, 251) to (246, 246, 246) with no frame between: [(0, (251, 251, 251)), (20, (246, 246, 246)), …]`，三组采样全部首帧即终值；还原后重新通过。
- 时长复核（临时实验，未入库）：把常量临时改成 `830.0` 重建，同样的采样间隔下 `251 → 250@240ms → 249@300ms → 248@360–421ms → 246@481ms`，而 83 ms 版本在 120 ms 已到位。说明淡变长度确实由该常量决定，而不是碰巧命中了别的默认值。
- 精度边界：`PrintWindow` 每帧约 15 ms，且 251→246 只有 5 个灰阶，淡变尾部在量化后与终值不可分。因此本记录只能证明"过渡存在、长度随常量变化"，不能反推 easing 曲线或 83 ms 的精确落点。
- 已知偏差：NSH 的颜色过渡是一个整体（`TransitionProps::COLORS` 覆盖背景、边框、描边、阴影、文字），而 WinUI 只过渡背景。后果是边框与焦点环也会淡 83 ms。要拆开需要在按钮上再叠一层只做填充的元素，约 20 行且会改变命中与绘制顺序，本次不做，写进[样式规范](winui-style-guide.md#动效)的偏差说明。
- 验证矩阵：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、库测试（12 passed）、`cargo doc --workspace --no-deps --locked` 全部通过；[案例程序探针](../scripts/windows/smoke_button_specimen.py) 的 light、dark、contrast 三组渲染全部通过。
- 未验证：深色与高对比度下的过渡采样（只采了浅色）、系统"关闭动画效果"时的实际表现（NSH 的 `reduce_motion` 分支决定瞬切，但探针没有切系统开关去断言）、边框与焦点环一起淡的观感是否可以接受、macOS 与 Linux。

### 按下时标签的变化

用户提出"按钮一直按住的时候字体透明度好像也变化了"，于是回头核对了官方模板。

- 官方：`ButtonForegroundPressed` 是 `TextFillColorSecondaryBrush`（浅色 `#9E000000`、深色 `#C5FFFFFF`），强调按钮是 `TextOnAccentFillColorSecondaryBrush`（浅色 `#B3FFFFFF`、深色 `#80000000`）；这些是 Pressed 状态里的 `DiscreteObjectKeyFrame KeyTime="0"`，**不参与** `BrushTransition`。也就是说：按住时文字一下子变淡、松手一下子回来，只有填充在过渡。
- 改前的实测（临时脚本逐帧取标签笔画的中心像素）：`fluent_button` 的标签在按住 280 ms 内一直是 `(26, 26, 26)`，完全不变——它的标签自己设了静止的 `ink`，把外壳 `.active` 里的按下色挡住了；而 `fluent_button_with` 的内容因为继承外壳颜色会变淡。同样是按钮，两条路径行为不一致，且前者与 WinUI 不符。
- 改法：`fluent_button` 的标签去掉自己的 `.text_color(...)`，改为继承外壳（外壳本来就有静止、禁用和 `.active` 的按下色），并删掉随之无用的 `ink` 绑定。
- 改后实测：默认 `(26, 26, 26)` → `(93, 93, 93)`（`#9E000000` 叠在 245 的按下填充上），强调 `(255, 255, 255)` → `(193, 218, 239)`（70% 白叠在按下填充上）；按住后的第一帧（38 ms）就已是终值，中间没有渐变帧——与"离散赋值"一致。
- 回归：[案例程序探针](../scripts/windows/smoke_button_specimen.py) 新增 `check_press_label()`，真实按下鼠标、连采 6 帧，要求每一帧都落在"静止"或"按下"两端（20% / 80% 分界），并打印两端值。定向破坏（把标签颜色钉回 `palette.ink`）报 `'Default style button' keeps its label at (26, 26, 26) while held: [(26, 26, 26), …]`；复原后探针重新通过。
- 未验证：深色下的按下标签、系统"关闭动画效果"时按下态的表现、键盘 Space 按住的像素。

### 弱化按钮的悬停动画：与官方逐帧对照

用户要求核对 WinUI 的 subtle button 悬停动画。官方模板里弱化按钮走的是同一个 `BrushTransition`（83 ms），起点 `SubtleFillColorTransparent`、终点 `SubtleFillColorSecondary`（浅色 `#09000000`，落在页面 `#F3F3F3` 上是 234）；文字在悬停时不换色。

两边都用"抬起窗口 + 真实绝对指针移动"逐帧采样按钮左侧内 5 px（150% DPI、浅色）：

| 时间 | 官方 WinUI Gallery | 本库 |
| --- | --- | --- |
| 静止 | 243 | 243 |
| ~50 ms | 240 | 240（58 ms） |
| ~72 ms | 238 | 237（70 ms） |
| 到位 | 234（91 ms） | 234（94 ms） |

结论：**终点值、淡变方向、时长与可见窗口都一致，不需要改代码**。两边的中间帧对齐在 1 个灰阶以内；`PrintWindow` 每帧约 15 ms、整段只有 9 个灰阶，无法据此区分 easing 曲线，只能说明"同样是 83 ms 的填充淡入"。

方法上的一个坑值得记下：只调 `SetCursorPos` 不会让 WinUI 的按钮进入悬停态，必须再发一次 `mouse_event(MOUSEEVENTF_MOVE|MOUSEEVENTF_ABSOLUTE)`（按虚拟屏幕尺寸归一化坐标）；本库的探针用 `SetCursorPos` 就够，两边机制不同。

回归方面：[案例程序探针](../scripts/windows/smoke_button_specimen.py) 的 `check_transition()` 现在覆盖三套外观（默认 251→246、强调 `(0,103,192)`→`(24,117,197)`、弱化 243→234），每一组都要求出现严格介于两端的中间帧且末帧等于终值；删掉 `.transition_colors()` 后三组同时失败。

### 反向淡出：官方有没有、我们要不要

用户问鼠标离开时是否也该有动画。官方仓库的答案是"有，但没有单独的离场动画"：`Button_themeresources.xaml` 把 `BrushTransition`（83 ms）挂在 `ContentPresenter.BackgroundTransition` 上，指针离开时进 `Normal` 状态，`Background` 被设回 `ControlFillColorDefaultBrush`——隐式过渡对两个方向一视同仁，于是同一段 83 ms 反向播一次。模板里没有 `PointerExited` 触发器、没有 `ExitThemeAnimation`，也没有缩放或位移。

我们的实现本来就是这条路（`src/controls.rs` 的 `.transition_colors().duration(83.0)` 挂在同一个元素上，状态变化时由 NSH 的 `transition::restyle` 驱动），实测也确实淡回去：

| 外观 | 悬停值 | 离开后逐帧 |
| --- | --- | --- |
| 默认 | 246 | `248@52ms → 249@73ms → 250@96ms → 251@120ms` |
| 强调 | (24,117,197) | `(19,114,196)@45ms → (5,106,193)@63ms → (2,104,192)@80ms → (0,103,192)@103ms` |
| 弱化 | 234 | `235@44ms → 237@59ms → 242@80ms → 243@102ms` |

所以不需要改产品代码；这一轮做的是把它写进回归，防止以后退化成瞬跳。

- `check_leave()`（[案例程序探针](../scripts/windows/smoke_button_specimen.py)）对三套外观各取离开后的 10 帧，要求末帧等于静止值、且样本里出现严格介于悬停值与静止值之间的中间帧；它排在进入检查之前，删掉 `.transition_colors()` 后先在这里失败：`'Default style button' jumped back from (246, 246, 246) to (251, 251, 251) with no frame between: [...]`。
- 探针自身修了一个坑：窗口刚出现时第一次把指针挪到按钮上可能被吞掉（读回静止值），现在 `hover_fill()` 会先把指针移开再移回、最多重试四次，直到读数变化为止。

### 2026-12-03 Button API 与状态样式

被测版本为 `8188dca` 加本轮未提交的 Button 差异。环境为 Windows x64 10.0.26200、150% 缩放、Segoe UI、rustc 1.98.0，使用 NSH 0.7.2 Windows 渲染器。

运行 `cargo build -p fluent-nsh-showcase --bin button --locked --offline` 后，执行 `python scripts/windows/smoke_button_specimen.py --out target/button-api-alignment/verified`。格式检查、12 项库测试、库与 showcase 的 Clippy 和文档生成均通过。

- 用键盘激活动态文字按钮后，绘制文字和 UI Automation 名称同时从 `Save` 变成 `Saved`，焦点仍在按钮上。图标按钮以传入的名称暴露为一个 Button。基础指针与键盘激活、禁用填充和换行检查通过。
- 浅色和深色的 Subtle 悬停探针在同一帧读到已经到达目标色的边框和仍在过渡的背景，并检查按下、松开和移出。浅色的三种外观均采到淡入与淡出的背景中间值。83 ms 和线性缓动来自实现配置，屏幕采样包含输入派发和绘制的延迟。`--reduced-motion` 下，Subtle 进入和离开都只采到起点及终点颜色。
- 高对比度预览下，Default 和 Subtle 的悬停、按下从原来的浅灰底配白字换为黑底配黄字。Accent 的静止、悬停和按下分别测得黄底黑字、白底黑字、黑底黄字。真实 Windows 对比度主题和系统动画开关保留为待复验项。macOS 也未做原生验收。

本机证据保存在 `target/button-api-alignment/verified/`，含浅色、深色、高对比度、减少动效及动态标签的截图和日志。


## DropDownButton

### 2026-12-12 独立弹窗的磨砂背板

`3fa30f5` 加未提交工作树。Windows 11 x64 26300、150% DPI、默认字体、NSH 0.9.0 Windows 后端、rustc 1.98.0、Python 3.14.7、Pillow 13，系统透明效果开启。基准为 [WinUI MenuFlyout 模板与材质字典](controls/drop-down-button.md#落地方式)。

- **问题与范围**。`7475d1b` 将 NSH 从 0.7.2 升至 0.9.0。当前桌面锚定菜单在独立弹窗绘制，原滤镜采不到下层页面，浅色可读到 `No action yet`，深色可看到齿轮。现在[宿主覆盖层](../src/controls/menu.rs)绘制窗口内磨砂和阴影，独立弹窗保留前景、命中与实色回退。DropDownButton、SplitButton、ToggleSplitButton 共用；ComboBox 和 AutoSuggestBox 本来就用实色，浮动导航已在宿主绘制，均未改变。公开 API 无变化。
- **回归对照**。用修改前保存的样张执行 `check_menu_border`，首行左侧留白亮度范围浅色 226–249、深色 42–94，均触发 `page text visible through the menu`。修复后分别为 247–248、42–43。[左旧右新](../target/menu-fix/comparison.png) · [彩色底图对照](../target/menu-fix/material-comparison.png)。蓝紫细分采样仍保留色相且过渡平滑；缩短窗口时整列跨窗口边界均为浅色 249、深色 44。
- **原生通过**。依次执行 `python scripts/windows/smoke_<name>.py --out target/menu-fix/final/<name>`：[drop_down_button](../target/menu-fix/final/drop_down_button.log)、[split_button](../target/menu-fix/final/split_button.log)、[toggle_split_button](../target/menu-fix/final/toggle_split_button.log)。覆盖浅深色、对比度预览、菜单选择、键盘、回焦和 UIA；下拉样张另验受控拒绝、同窗换色、减少动效、阴影和开合动效。解决上次仅截宿主造成的动效超时：按屏幕合成画面采样；等待所有菜单行边界稳定，重读缺失角色的 UIA 快照；同名菜单项先于触发器出现时，Collapse 按模式定位，静止色检查前移开鼠标。
- **工程通过**。按[验证矩阵](code-standards.md#验证矩阵)执行 fmt、Clippy、工作区测试（77 项库测试）、工作区样张构建、Rustdoc（独立目录 `target/a4/docs`）、`python -m unittest discover -s scripts/windows -p 'test_*.py'`（9 项）。Cargo 使用锁文件和离线模式；`cargo deny --offline --locked check` 通过，重复依赖与未命中忽略项警告仍在，本地公告库 `9af89d8`（2026-12-11），未在线核对包撤回。日志在 `target/menu-fix/final/`。
- **阻塞与未验证**。`cargo check --workspace --all-targets --target aarch64-apple-darwin --locked --offline` 在 Apple 依赖的 C 构建阶段失败：本机 cc 不识别 `-arch`，改用 [Clang](../target/menu-fix/final/mac-clang.log) 后缺少 Apple SDK 的 `os/log.h`。由 macOS 维护者在有 SDK 的环境复核编译与原生效果。其他 DPI、系统级关闭透明效果、真实对比度主题、触摸及向上翻转未实测。窗口内磨砂不等同于系统 Desktop Acrylic，无法模糊其他应用。

用户要求按 WinUI 的 DropDownButton 做首个实现，规格先落在 [参数与状态](controls/drop-down-button.md)。

- 官方源码（`winui3/release/1.5-stable`，提交 `4c6485c`）：模板是两列 Grid，`ContentPresenter` 与 12×12 的 `AnimatedIcon`；`Grid.BackgroundTransition` 为 83 ms `BrushTransition`，四个视觉状态全是 `DiscreteObjectKeyFrame KeyTime="0"`；chevron 静止取 `TextFillColorSecondary`、悬停与按下取 `Tertiary`、禁用取 `Disabled`，方向与文字相反；展开期间没有独立视觉状态。
- 官方 WinUI Gallery 3.0.4.0（150% 缩放）实测：文字触发器 117×48 物理像素即 78×32 DIP；菜单左沿与触发器对齐、顶部距触发器底部 6 物理像素即 4 DIP；指针、Space、Enter 都能展开并聚焦首项；Escape、空白点击与 Expand／Collapse 都通过。
- 本库实现：触发器是按钮形状的视图，接进 NSH `Menu` 的触发器槽；菜单表面画在 `Menu` 的子视图上；`fluent_menu_item` 负责行。`palette.ink_tertiary` 是这一轮新加的令牌（`TextFillColorTertiary`，浅色 `#72000000`、深色 `#87FFFFFF`）。
- 实测（150% DPI）：触发器 188×48 物理像素即 125×32 DIP；菜单 168×162 即 112×108 DIP；间距 6 物理像素即 4 DIP，左沿对齐；三行各 45 物理像素即 30 DIP；UIA 里触发器是单个 `Button` 节点，带 `expanded: Expanded|Collapsed` 与 `has_popup`，`Menu` 节点本身不可聚焦。
- 探针 `scripts/windows/smoke_drop_down_button.py` 覆盖：关闭态、指针打开的位置与尺寸、选择命令后的输出与回焦、Escape 回焦、Space 打开、图标触发器、禁用开关、浅色与深色的触发器填充（251/246 与 45/50）和深色菜单表面（41）。light 与 dark 两轮均通过，并保存了 `light.png`、`light-open.png`、`dark.png`、`dark-open.png`。
- 定向破坏（`target/breakage_drop_down.py`，逐个删一行、重建、跑整份探针、`finally` 还原并重建）三条全部按预期失败：删 `.offset(px(4.0))` 报 `the flyout sits 0.0 DIP below its trigger, not 4.0`；删触发器上的 `.disabled(disabled)` 报 `the switch did not disable the trigger`；删项的 `.on_select(select)` 报 `choosing a command did not report it`。
- 已知偏差：①NSH 弹层按自身边界裁剪，`shadow_lg()` 会被切成硬边灰框，所以菜单只有 1 DIP 发丝线、没有投影与亚克力底；②chevron 是静态 12 DIP SVG，不播 `AnimatedIcon` 的图形动画；③行内边距固定取窄版 11/4/11/5；④指针聚焦时也画焦点环，WinUI 只在键盘聚焦时画；⑤菜单入场没有动画。
- 未验证：贴边翻转与滚动跟随、系统返回键、展开态下指针悬停在触发器上的颜色、真实高对比度主题、macOS。

### 验证矩阵

- `cargo fmt --all --check`：通过。
- `cargo clippy --workspace --all-targets --locked -- -D warnings`：通过（只有既有的 unused dependency 警告）。
- 库测试：12 passed。
- `cargo doc --workspace --no-deps --locked`：通过。
- `scripts/windows/smoke_drop_down_button.py`：light 与 dark 全部通过。

### 2026-12-03 DropDownButton 复用 Button 外壳

被测版本为 `8071ad4` 加本轮未提交的 DropDownButton 工作树，在 Windows x64 10.0.26200、150% 缩放、Segoe UI、NSH 0.7.2 Windows 渲染器下验收。文字、图标触发器复用 Default Button 外壳。菜单开合、定位和 UI Automation 状态由 NSH Menu 的触发器槽处理。

- 旧实现的文字触发器静止态上下描边同色，浅色都是 222，深色都是 48。按压文字浅色保持 26，深色保持 255。复用后，静止描边的上／下缘分别为浅色 222／182、深色 53／48。浅色按压文字从 26 切到 93，深色从 255 切到 206。Chevron 继续独立按状态着色。取样位置为控件水平中心的最外像素与文字实心笔画。
- [DropDownButton 探针](../scripts/windows/smoke_drop_down_button.py)通过浅色、深色、高对比度预览和应用减少动效四种模式。检查 32 DIP 触发器、4 DIP 菜单定位间距、单一有名称的 Button、Collapsed／Expanded、命令选择、禁用和 Escape 回焦。高对比度探针在同一帧检查文字、chevron 和边框。减少动效探针只采到背景起点与终点。[原 Button 探针](../scripts/windows/smoke_button_specimen.py)也通过。
- 格式检查、工作区 Clippy、12 项库测试、库与独立案例的文档构建均通过。仅构建 Button 与 DropDownButton 独立案例。真实系统高对比度、系统动画开关、macOS 原生表现及菜单边界场景仍待复验。

旧版截图位于 `baseline/`，重构后截图和日志位于 `verified/`，Button 回归位于 `button-regression/`，均在本机 `target/drop-down-button-shared/` 下。

同一工作树后续单独加深了浅色静止态箭头。Windows 150% 原始像素对照中，箭头最深像素从 `#666666` 变为 `#565656`，按钮截图的差异只落在箭头内。本机对照图为 `target/drop-down-chevron-preview/comparison.png`。独立案例的浅色、深色、高对比度预览和应用减少动效探针均通过，格式检查、工作区 Clippy 与 12 项库测试通过。

### 2026-12-03 DropDownButton 菜单进出场

同一基准 `8071ad4` 加未提交的 DropDownButton 改动；Windows x64 10.0.26200、150% DPI、NSH 0.7.2。根据 [WinUI MenuPopupThemeTransition](controls/drop-down-button.md#菜单动效)接入 Menu popup presence 的 250 ms 裁剪揭示与 83 ms 线性淡出。NSH Windows 弹层根节点位移尝试未改变画面中的内容位置，故入场改为锚点一侧裁剪揭示；独立边框缩放及内容滑动未复现，chevron 仍为静态 SVG。

- 实际画面以原始物理像素采集，在菜单右侧内部 144 像素纵向条带上取样。旧实现的展开只采到 0／144 个白色像素，关闭只采到灰度 255／243。新实现从 71 个白色像素逐步到 106、122、131、137、142、144；关闭采到 254、252 等中间值。应用减少动效时只采到两个端点。取样时刻包含平台消息、绘制与截图延迟，不等同于配置的动画时长。
- [独立探针](../scripts/windows/smoke_drop_down_button.py)在四种模式通过，新增浅色展开方向、退场透明度及减少动效断言。最终证据位于本机 `target/drop-down-motion/final/`（两个 `*-menu-motion.json`），旧实现采样位于 `baseline/`。格式、workspace Clippy、12 项库测试、独立案例测试及 Rustdoc 均通过；无依赖和公开 API 签名变化。
- 尚未验证贴边翻转的第一帧、快速反向、实际 Windows 系统设置、macOS 原生表现和官方窗口动效逐帧比对。

### 2026-12-03 DropDownButton 滑入与官方真实窗口对照

WinUI Gallery 3.0.4.0 在 Windows 150% DPI 实录：文字随面板下滑，菜单顶部固定裁剪，收起只有淡出。官方录制源为本机 `target/drop-down-motion/official-live/`（屏幕合成截帧，约 50–60 ms 采样间隔）。纯裁剪实现未移动文字；改用 NSH 原生 animated value 平移弹层内部面板，保留外部弹层定位和裁剪、Menu 退场与回焦。实际弹层 162 物理像素高，末项字形的最终原位匹配分数为 1.0，完整匹配的位移依次为 -81、-48、-32、-25、-19、-13、-9、-6、-3、-2、-1、0 像素（省略重复值）。退场截到 252／249／246 灰度后回到背景 243；应用减少动效时匹配字形的位移均为 0，背景也只取两个端点。

- 最终被测：`8071ad4` 加当前未提交 DropDownButton 工作树；Windows x64 10.0.26200、150% DPI、Segoe UI、NSH 0.7.2。`cargo build -p fluent-nsh-showcase --bin drop_down_button --locked --offline`、四模式独立探针、`cargo fmt --all --check`、workspace Clippy、12 项库测试与 showcase 测试、库和 showcase Rustdoc 均通过。锁文件未改。
- 新 [字形移动断言](../scripts/windows/smoke_drop_down_button.py)在旧纯裁剪可执行文件上失败（`menu text stayed in its final position during entry`），于最终实现通过。证据目录 `target/drop-down-motion/slide-final/`、`slide-final-frames/`、`reveal-regression/`；双栏慢放图 `official-vs-slide.gif`。采样间隔不同，非逐帧同步。
- 仍未单独复现 WinUI 的边框缩放或 Chevron AnimatedIcon；贴边翻转首帧、连续快速反向、真实系统偏好运行中切换和 macOS 原生尚未复验。

### 2026-12-03 DropDownButton 最小宽度对齐

同一基准 `8071ad4` 加未提交工作树，Windows x64 10.0.26200、150% DPI、NSH 0.7.2。按 WinUI `FlyoutThemeMinWidth` 96 DIP 内容宽度加两侧 1 DIP 描边，面板外宽最小 98 DIP；只保留官方的上下 2 DIP 面板内边距。实际三行短内容菜单从 168 px（112 DIP）变为 147 px（98 DIP），官方录制为 148 px（约 98.7 DIP，包含 DPI 舍入）。新定向断言在旧版可执行文件上失败（112.0 DIP wide, not 98.0），新实现通过。截图对比位于本机 `target/drop-down-width/final/width-comparison.png`。

首次回归的行选择探针在入场中读取 UIA 坐标、延迟后点击已移动的旧坐标失败；实测 Reply 行从 y=586 到 607，待行中心到达面板中心后点击选择成功。探针现在等待实际行位置到达，不再将过渡中的坐标用于最终态点击。四模式独立探针、fmt、workspace Clippy、12 项库测试及 showcase 测试、库和 showcase Rustdoc 均通过。触屏/手柄 240 DIP 最小内容宽度规则仍未实现。

### 2026-12-03 DropDownButton 官方 Flyout 描边

同一基准 `8071ad4` 加未提交工作树，Windows x64 10.0.26200、150% DPI、NSH 0.7.2。菜单改用 `SurfaceStrokeColorFlyout`（浅色 #0F000000、深色 #33000000，1 DIP；高对比度系统 WindowText、2 DIP），实色填充独立画在描边内缘；未改 Card 或 Dialog 描边。三行菜单常规外宽 98 DIP，高对比度 100 DIP，内容最小宽保持 96 DIP。

- 真实窗口四边取样：浅色最外层像素由 240 变为 229（内层仍 255），深色由 37 变为 26（内层仍 41）；高对比度由 1.5 物理像素覆盖变为 3 个完整白色物理像素。截图对比位于本机 `target/drop-down-border/border-comparison.png`。官方浅色实际截图的边缘因 Acrylic 和阴影合成呈约 219–231 灰度；本库仍无 Acrylic 和投影，不能声称像素完全一致。
- 新原生四边断言在旧版失败（`menu border is not the WinUI stroke`），修改后浅色、深色、高对比度预览及应用减少动效的独立探针通过（`target/drop-down-border/verified/`）。fmt、workspace Clippy、13 项库测试、showcase 测试、库与 showcase Rustdoc 通过；真实系统对比度主题、其他 DPI 与 macOS 原生效果未验证。公开 API 签名与依赖不变。

### 2026-12-03 DropDownButton 窗口内 Acrylic

同一基准 `8071ad4` 加未提交工作树，Windows x64 10.0.26200、150% DPI、NSH 0.7.2。系统 UISettings.AdvancedEffectsEnabled 返回 True；没有修改系统设置。菜单内层复用导航的 30 DIP 背景滤镜、浅深色着色及缓存噪点，提取到 `src/material.rs`；描边、宽度、滑入及退场不变。新案例 `--material-preview` 在蓝／紫色硬边上观察实际窗口像素，浅深色背景色保留但过渡平滑，高对比度预览全部回退纯黑。默认页面浅色菜单内部取样约 247–249，深色约 43–48。外沿仍为浅色 229、深色 26，高对比度为系统前景色 3 物理像素。

- 原生交互、描边、字形滑动、淡出、减少动效、三种材质预览全部通过，日志及取样 `target/drop-down-acrylic/final/`，原始截图对照 `material-comparison.png`。旧实色可执行文件被新的表面像素区间断言拒绝（255，而新浅色期望 244–252）。首次高对比度边框取样在亚像素滑动尚未停止时失败（第三像素 233），探针改为等待连续稳定原始帧，最终回归通过。fmt、workspace Clippy、13 项库测试、showcase 测试 和 Rustdoc 通过。
- 仅运行独立菜单案例。侧栏重构保留原有滤镜参数、噪点与判断路径，但未复验侧栏。实际关闭系统透明效果的回退、macOS 原生表现及不同 DPI 未实测；无系统 Desktop Acrylic 窗外模糊与独立投影。

### 2026-12-03 DropDownButton 独立案例主题切换

同一基准 `8071ad4` 加未提交工作树，Windows x64 10.0.26200、150% DPI、NSH 0.7.2。独立案例普通模式和 `--material-preview` 均提供 Dark theme 开关，复用 `FluentTheme::bind_appearance` 的响应式参数；高对比度时开关禁用，命令状态不重置。原生探针分别在同一个窗口内执行浅→深→浅，检查 UIA Toggle 状态、窗口底色、菜单描边与材质，并验证普通模式此前选择的 Reply 命令结果保持不变。全部通过，截图与日志位于 `target/drop-down-theme/verified/`，预览对照为 `target/drop-down-theme/theme-comparison.png`。fmt、workspace Clippy、13 项库测试、showcase 测试和 Rustdoc 均通过；macOS 原生未验证。

### 2026-12-03 DropDownButton 开合与焦点回归

基准 `49c8f31`，含工作树内的 DropDownButton 修复与菜单 ThemeShadow。Windows x64 10.0.26200、150% DPI、NSH 0.7.2。独立案例验证指针、Space、Enter、方向键与 UI Automation 展开后聚焦首项，展开后方向键移动、Escape 和选择后的回焦，以及重复 Expand／Collapse。触发器禁用且菜单受控时，Escape、命令选择与外部点击各请求一次关闭。调用方拒绝时维持展开，接受后菜单关闭。外部点击关闭时，背景复选框的状态保持不变。

旧提交二进制被新增的指针首项断言和轻关闭断言拒绝。受控回归复现夹具在旧提交上确认 Escape 与命令选择均未发送关闭请求。审核时的淡出帧灰度为 245–247，新的探针以同一次运行的全开和全关取样为参考，接受该过渡而仍拒绝无中间帧的阶跃。应用减少动效的探针确认即时开合。macOS 原生与触屏长按路径未验证。关闭态按 ↑ 的入口焦点由末项改为首项。

同一构建验证 ThemeShadow。面板完全展开后，在底边中央外侧 1、12 和 25 个物理像素取样，浅色由背景灰度 243 降至 214、227、238，深色由 32 降至 25、28、31。高对比度预览同一取样点与菜单关闭时一致。截图保存在 `target/drop-down-fix-verified/`，文件名以 `-shadow-settled.png` 结尾。

格式检查、workspace Clippy、14 项库测试、showcase 测试及 Windows 独立 DropDownButton、Button 探针均通过。

### 2026-12-03 DropDownButton 阴影随动与衰减

基准为 `49c8f31` 加工作树里的 DropDownButton 与 ThemeShadow 修改。对照官方 WinUI Gallery 3.0.4.0 与独立 `fluent-nsh-showcase` 菜单。环境为 Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。

- **入场和退场**。官方录像中阴影贴着向下移动的菜单底边。旧版在点击后约 102 ms 的一帧，最后一行字形仍高 33 px，实际底边附近无阴影，预定底边已暗 16 级。新版约 116 ms 的一帧，字形仍高 36 px，菜单当前底边外暗 30 级，预定底边外还是关闭态灰度。关闭取到阴影淡出的中间帧，应用减少动效时随面板即时切换。
- **浅色阴影**。在稳定底边中央向外 1／5／12／20／25 个物理像素，取相对关闭帧的灰度下降。官方为 28／24／14／4／1，旧版为 29／24／16／9／5，新版为 30／24／14／5／1。右边中央向外 1／5／12 px，官方 11／6／1，旧版 15／11／5，新版 10／6／1。
- **深色及高对比度**。新版深色在灰度 32 的案例背景上，底边下降 7／6／3／1／0，右边下降 3／1／0。官方深色菜单落在浅色样例背景上，底边前两点下降 53／46（背景灰度 249）。相对背景约为 21%／18%，新版约 22%／19%。高对比度预览的底边和右边取样都为零。
- **回归**。旧实现的原生帧重放无法通过随动及衰减断言。最终独立探针通过交互、三种主题、减少动效、材质及原地主题切换。格式检查、workspace Clippy 和 14 项库测试通过。原生帧与日志在 `target/drop-down-shadow-audit/`，最终取样位于 `final/`。
- **边界**。ThemeShadow 的现有调用者只有 DropDownButton。本轮抽样覆盖默认朝下的菜单。贴边翻转、其它 DPI、真实系统高对比度／减少动效开关及 macOS 原生效果未复验。改动在工作树中。

### 2026-12-03 DropDownButton 左缘漏色

基准为 `49c8f31` 加工作树里的 DropDownButton 与 ThemeShadow 修改。Windows x64 10.0.26200、150% DPI、NSH 0.7.2。对照官方 WinUI Gallery 3.0.4.0 的独立菜单背板，将窗口内 Acrylic 和实色回退都延伸到 8 DIP 外圆角，保留 1 DIP 半透明 Flyout 描边及 2 DIP 高对比度系统描边。

- 深色窗口同坐标，菜单关闭时页面文字的 ClearType 边缘为 RGB (71, 146, 182)。打开旧菜单后，左缘第二个物理像素仍透出文字，最明显的像素为 (29, 29, 118)。打开新版后该位置为 (41, 41, 41)，左侧直线描边的两个物理像素均无可见蓝线。[修复前后原生截图](../target/drop-down-border-backdrop/comparison.png)
- 用相邻材质色与 WinUI 描边透明度核对四边。新版浅色最外像素灰度 232–233，官方对照的浅色直边代表样本为 225–231，二者背板不同。新版深色取样灰度 35–39，高对比度保持 3 个白色物理像素。原生探针沿左边缘扫描完整及部分覆盖的描边像素，旧版在 RGB (29, 29, 118) 失败，新版通过。
- 独立 Windows 探针通过交互、三种主题、减少动效、菜单阴影、材质和同窗主题切换。格式检查、workspace Clippy 和 14 项库测试通过。实际关闭系统透明效果、其它 DPI 和 macOS 原生效果未复验。

### 2026-12-03 DropDownButton 桌面菜单行距

基准为 `49c8f31` 加工作树里的 DropDownButton 与 ThemeShadow 修改。Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。菜单项使用 WinUI 桌面窄版内边距（左／上／右／下 11／4／11／5 DIP）和外边距（左右 4 DIP、上下 2 DIP）。NSH 使用 18 DIP 正文行盒，单行合计 27 DIP，相邻行留 4 DIP。[官方模板](https://github.com/microsoft/microsoft-ui-xaml/blob/4c6485cd706a43ede492deb3a544ae6c39f74b5a/controls/dev/CommonStyles/MenuFlyout_themeresources.xaml#L252-L307)

- 稳定展开后用 UI Automation 读取三条命令的矩形。官方 WinUI Gallery 3.0.4.0 的行高为 40／41／41 px，节距 47／47 px，面板高 151 px。修正前分别为 45／45／45、51／51、162 px。修正后为 39／41／40、47／46、149 px。两个间隙共 13 px，与官方相同。旧二进制在新版探针的首行 45 px 断言处失败。[修正前尺寸](../target/drop-down-item-spacing/before-layout.json) · [修正后尺寸](../target/drop-down-item-spacing/final-layout.json)
- 独立 Windows 探针通过浅色、深色、高对比度预览、减少动效、交互、材质和原地主题切换。格式检查、workspace Clippy、14 项库测试、showcase 测试、Rustdoc 及离线依赖审计通过。RustSec 缓存为 `05e4504`（2026-11-29），未在线刷新。此次对照覆盖 Windows 150% DPI 的单行桌面命令。其它 DPI、触控／手柄版及 macOS 原生效果未复验。

### 2026-12-03 DropDownButton 菜单项图标

基准为 `49c8f31` 加工作树里的 DropDownButton 与 ThemeShadow 修改。Windows x64 10.0.26200、150% DPI、NSH 0.7.2。独立案例仅给图标触发器的 Send、Reply、Reply all 命令加入装饰图标；文字触发器仍为纯文字。对照 [WinUI 模板](https://github.com/microsoft/microsoft-ui-xaml/blob/4c6485cd706a43ede492deb3a544ae6c39f74b5a/controls/dev/CommonStyles/MenuFlyout_themeresources.xaml#L336-L386)，使用 16 DIP 图标槽与 12 DIP 间距，文字列右移 28 DIP。

- 原生探针在浅色、深色和高对比度预览核对三种不同的图标轮廓、文字偏移、行尺寸及原有 UI Automation 名称；点击图标区域可选择命令，Escape 可收起并回焦。旧二进制在文字偏移断言失败；新二进制通过完整探针，包括减少动效、材质和原地主题切换。[浅色纯文字菜单](../target/drop-down-menu-icons/verified/light-text-trigger-flyout.png) · [浅色图标菜单](../target/drop-down-menu-icons/verified/light-icon-trigger-flyout.png) · [深色图标菜单](../target/drop-down-menu-icons/verified/dark-icon-trigger-flyout.png) · [高对比度预览](../target/drop-down-menu-icons/verified/contrast-icon-trigger-flyout.png)
- 格式检查、workspace Clippy、14 项库测试、showcase 测试、Rustdoc 通过。未复验真实系统高对比度、其他 DPI 或 macOS。

### 2026-12-03 DropDownButton chevron 按压动效

基准为 `49c8f31` 加工作树里的 DropDownButton、ThemeShadow 与 chevron 修改，未提交。Windows x64 10.0.26200、150% DPI、NSH 0.7.2。对照 WinUI Gallery 3.0.4.0 原生窗口及[官方 AnimatedIcon 关键帧](https://github.com/microsoft/microsoft-ui-xaml/blob/4c6485cd706a43ede492deb3a544ae6c39f74b5a/controls/dev/AnimatedIcon/AnimatedVisuals/AnimatedChevronDownSmallVisualSource.cpp)。文字和图标两个触发器共用 12 DIP 固定盒；只移动内部箭头，未改 NavigationView 的静态 chevron，也未改公开 API。

- `python scripts/windows/smoke_drop_down_button.py --out target/drop-down-chevron-verified`：完整 Windows 原生探针通过。以同一槽内背景和箭头像素的对比度计算纵向重心：悬停位移不超过 0.003 DIP，按住约下移 1.89／1.91 DIP，松开两者均回弹至约 −0.75 DIP 后归位。快速点击先到达按下位置再回弹；Enter、Space 有相同反馈，↓ 可打开菜单但不移动箭头。应用减少动效预览只有按下／静止端点，无中间位移。仍通过三种主题、菜单开合、焦点、UIA、材质与原地主题切换检查。[文字轨迹](../target/drop-down-chevron-verified/email-actions-chevron-motion.json) · [图标轨迹](../target/drop-down-chevron-verified/more-actions-chevron-motion.json) · [减少动效轨迹](../target/drop-down-chevron-verified/reduced-email-actions-chevron-motion.json)
- [旧二进制](../target/drop-down-chevron-before/email-actions-chevron-motion.json) 按住仍没有位移，在新版探针的 1.875 DIP 断言处失败。中间版本的快速松开也被检出：NSH 响应式 effect 重跑会清除它拥有的续播任务，改由组件作用域持有后通过。
- `cargo fmt --all --check`、workspace Clippy（`--all-targets -- -D warnings`）、16 项库测试、showcase 测试、库与 showcase 的 Rustdoc 通过；重建了独立 `drop_down_button` 二进制。未复验其他 DPI、真实系统减少动效切换和 macOS。

### 2026-12-05 HyperlinkButton

基准为 `a58e0b4` 加工作树里的 HyperlinkButton，未提交。Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。对照官方[主题资源](https://github.com/microsoft/microsoft-ui-xaml/blob/winui3/release/1.5-stable/controls/dev/CommonStyles/HyperlinkButton_themeresources.xaml)与[控件实现](https://github.com/microsoft/microsoft-ui-xaml/blob/winui3/release/1.5-stable/dxaml/xcp/dxaml/lib/HyperLinkButton_Partial.cpp)。

- **角色与盒**。四个用例在 UI Automation 里都是 `ControlType.Hyperlink`，盒高 32 DIP（±1）。浅色静止 (0, 62, 146)、悬停 (0, 20, 100)、按下 (0, 99, 190)、禁用 (155, 155, 155)；悬停填充 (234, 234, 234)。深色静止与悬停同为 (147, 225, 244)、按下 (76, 195, 255)。高对比度预览取系统高亮色，禁用取系统灰。[浅色](../target/windows-hyperlink/light.png) · [深色](../target/windows-hyperlink/dark.png) · [高对比度预览](../target/windows-hyperlink/contrast.png) · [按下（浅色）](../target/windows-hyperlink/press-light.png) · [按下（深色）](../target/windows-hyperlink/press-dark.png)
- **静止取官方 `Dark2`**。浅色 `#003E92`、深色 `#93E1F4`；悬停把浅色文字加深到 `#001464`、同时换背景（深色前景不变），按下浅色 `#0063BE`、深色 `#4CC3FF`。官方浅色是 `Dark2`→`Dark3`→`Dark1`，本库是 `#003E92`→`#001464`→`#0063BE`；按住时文字对填充约 5.0:1（浅色）、7.3:1（深色）。理由与偏差记在[控件文档](controls/hyperlink-button.md)。
- **过渡**。悬停后在链接左内边距内按 8 ms 间隔取样：243 → 242 @44 ms → 239 @65 ms → 237 @92 ms → 235 @104 ms → 234 @117 ms（含输入到首帧的延迟），与模板的 `BrushTransition Duration="0:0:0.083"` 对齐；减少动效轮没有任何中间样本，首个可见帧即 234。
- **交互**。点击计数链接 `Clicks: 0` → `1` → `2`，Enter 再 → `3`；勾选禁用后两个触发器 `enabled == false` 且点击不增；悬停 0.9 s 后 UIA 树里没有含目标域名的节点，确认没有 WinUI 之外的提示气泡。
- **破坏证据**。删悬停色 → `hovering draws the text (0, 62, 146), not (0, 20, 100)`；删按下色 → `pressing draws the text (0, 62, 146), not (0, 99, 190)`；深色悬停改成 `#4CC3FF` → `hovering draws the text (76, 195, 255), not (147, 225, 244)`；悬停填充改成 `CLEAR` → `hovering paints (243, 243, 243), not SubtleFillColorSecondary (234, 234, 234)`；删禁用样式 → `(0, 62, 146), not (155, 155, 155)`；去掉禁用态的填充覆盖 → `a disabled link paints a hover fill (234, 234, 234)`。删掉悬停文字色这一条在浅色下重新成立（悬停 `#001464` 与静止 `#003E92` 不同）。
- **一条无法构造的破坏**。"把 `duration` 改成恒定 83 ms"在减少动效下仍看不到渐变：定向实验（恒定 83 ms，分别以 `--light --reduced-motion` 与 `--light` 启动并采样）显示减少动效轮从页面色直接落到悬停色、没有中间样本，普通轮才有 `(242, 242, 242)`、`(238, 238, 238)` 等中间值，说明压制来自平台而不是本库那条分支，删掉它不改变可观察行为。教训：破坏必须打到能改变可观察行为的位置。
- **回归**。`cargo fmt --all --check`、workspace Clippy（`--all-targets -- -D warnings`）、16 项库测试、Rustdoc 通过；独立 `hyperlink_button` 探针四轮（浅色、深色、高对比度预览、减少动效）通过。
- **边界**。未加像素基线；未复验 macOS、其它 DPI、真实系统高对比度与减少动效开关；静止色用库内固定的强调蓝，未跟系统 `AccentPalette` 联动；macOS 与 Linux 上该控件尚未实现。`ButtonPadding`、`ControlCornerRadius` 的字面值与 `UnderlineVisibleResourceDirective` 的默认值仍未在源码里找到。

### 2026-12-05 HyperlinkButton 审核修复

基准为 `8c6bbd1` 加工作树修复。Windows x64 10.0.26200、150% DPI、NSH 0.7.2。

- 独立案例的浅色、深色、高对比度预览与减少动效四轮均通过。Tab 跳过禁用链接并显示焦点环。Enter 和 Space 的首次按下和重复按下均不计数，每次匹配的松键只计数一次。按住时失焦，或禁用后恢复并重新聚焦，均不补触发。指针按住后禁用再松开时计数保持不变。启用的链接通过 UI Automation Invoke 计数一次，禁用态没有 Invoke 模式。
- 使用同一探针单独运行旧版的鼠标和键盘用例。按住后禁用再松开时旧版计数由 1 加到 2。Enter 首次按下时旧版计数由 2 加到 3，两个新增断言均检出回归。
- 高对比度预览在独立 `#202020` 底色上确认静止青色、悬停白色、按下黄色、禁用灰色，四态均透出底色。[高对比度预览](../target/windows-hyperlink-review-fix/contrast.png) · [浅色](../target/windows-hyperlink-review-fix/light.png) · [深色](../target/windows-hyperlink-review-fix/dark.png)
- 格式检查、workspace Clippy（`--all-targets -- -D warnings`）、16 项库测试、showcase 测试、Rustdoc 通过。真实 Windows 高对比度主题、其他 DPI、macOS 和浏览器实际启动未复验。

### 2026-12-05 RepeatButton

基准为 `6448fd9` 加工作树里的 RepeatButton，未提交。Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。对照官方 [RepeatButton](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.primitives.repeatbutton?view=windows-app-sdk-2.0)、[Delay](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.primitives.repeatbutton.delay?view=windows-app-sdk-2.0) 与 [Interval](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.primitives.repeatbutton.interval?view=windows-app-sdk-2.0) 的默认值 250 毫秒。

- **角色与盒**。四个按钮在 UI Automation 里都是 `Button`，盒高 32 DIP（±1），与 `fluent_button` 的 Default 外观一致。[浅色](../target/windows-repeat-button/light.png) · [深色](../target/windows-repeat-button/dark.png)
- **默认节奏**。按下帧即计数 1，此后采样序列 `(0.05, 1) … (0.25, 1) (0.31, 2) … (0.79, 4) … (1.06, 5) (1.21, 5)`：第二次激活出现在按下后约 0.31 s，间隔稳定在约 0.25 s，1.2 s 内共 5 次。官网示例的 500／100 节奏在 1.2 s 内 8 次。
- **一处按测量修正的实现**。首轮实现把 `Interval` 直接在 `Delay` 回调里起表，实测第二次激活落在 0.53 s，比 `Delay` 晚一整拍——因为 `set_interval` 的第一次触发在一个间隔之后。改成到点先激活一次再切 `Interval` 后，第二次激活回到 0.31 s，间隔仍为 0.25 s。
- **停止**。松开后计数冻结；按住 0.6 s 后把指针移出按钮，计数同样冻结；勾选禁用后按住不计数。
- **键盘**。点击按钮后焦点在按钮上，按住 Space 的计数由 1 升到 4（第一次立即触发，随后约每 250 ms 一次），松开停止；系统按键自动重复不重启计时器。基类 `ButtonElement` 本身不提供键盘方法，监听挂在外层包装视图上，靠键事件冒泡生效。
- **破坏证据**。删 `on_press_down` 的 `start()` → `holding the button 80 ms reported 0 presses, not 1`；删 `on_press_up` 的 `stop()` → `the second press arrived at 0.05 s`（泄漏的计时器污染了下一个按住用例的基线，探针在更早的断言处就报错）；`REPEAT_INTERVAL_MS` 改 1000 → `holding 1.2 s reported 2 presses, fewer than 4`；删键盘的 `key_start()` → `holding Space reported 1 presses, the same 1 as before it`；去掉 `Delay` 节拍上的那次激活 → `the second press arrived at 0.59 s`。五条全部在旧行为上失败。
- **回归**。独立 `repeat_button` 探针浅色三轮、深色一轮全部通过。
- **边界**。探针用 `WM_LBUTTONDOWN`／`WM_MOUSEMOVE` 注入，未用真实指点设备或触控；"移出后移回不恢复重复"未覆盖；macOS 与 Linux 未实测；高对比度沿用 Button 规则，没有单独取样。

### 2026-12-05 RepeatButton 审核修复

基准为 `9bb809b` 加工作树修复。Windows x64 10.0.26200、150% DPI、NSH 0.7.2。用 `cargo build --locked --offline -p fluent-nsh-showcase` 分别构建 `--bin repeat_button` 和 `--bin button`。

- [RepeatButton 探针](../scripts/windows/smoke_repeat_button.py)浅色、深色和高对比度预览全部通过。默认节奏保持按下即报，之后约每 250 ms 重复；500／100 毫秒的实例在 1.2 s 内报告 8–9 次。真实桌面指针从边界内侧约 2 DIP 移到外侧约 2 DIP 后停止、移回不续播；按钮内移动 12 DIP 不打断。
- Windows 键盘消息覆盖 Space／Enter 的按住与松开、系统按键自动重复、Tab 失焦与重新聚焦，以及两个激活键交替按下时的归属。用 UIA Toggle 在不点击、不主动移焦的情况下禁用；指针、键盘原长按均停止，且重新启用或收到自动重复消息不补触发。UIA Invoke 在启用时仅回调一次，在禁用时不触发。
- 浅色和深色以填充取样确认指针与 Space 按下反馈；高对比度预览以黑底上的黄字取样确认。针对普通 Button 的[独立探针](../scripts/windows/smoke_button_specimen.py)也通过，覆盖 Default／Accent／Subtle、配色、交互、过渡和响应式名称。
- 用同一探针对旧版 `9bb809b` 单独运行六项负对照。旧版在越界、运行中禁用、Tab 失焦时继续计数，Invoke 不计数，第二个键抢占后另计一次，Space 长按时不显示按下反馈。[负对照输出](../target/repeat-button-fix/old-results.txt)
- 格式检查、workspace Clippy（`--all-targets -- -D warnings`）、16 项库测试、库 Rustdoc（`-D warnings`）与差异空白检查通过。未使用真实系统高对比度主题，未实测其他 DPI、macOS、Linux、物理触控／笔设备。

### 2026-12-05 ToggleButton

基准为 `6448fd9` 加工作树里的 ToggleButton，未提交。Windows x64 10.0.26200、150% DPI、NSH 0.7.2。对照官方[主题资源](https://github.com/microsoft/microsoft-ui-xaml/blob/winui3/release/1.5-stable/controls/dev/CommonStyles/ToggleButton_themeresources.xaml)与[控件实现](https://github.com/microsoft/microsoft-ui-xaml/blob/winui3/release/1.5-stable/dxaml/xcp/dxaml/lib/ToggleButton_Partial.cpp)。新增 `fluent_toggle_button`、`fluent_toggle_button_with`、`fluent_toggle_icon_button`，建立在 NSH 的 `Toggle` 之上。

- **角色与盒**。六个用例在 UI Automation 里都是 `ControlType.Button` 且各自唯一；`Bold`、`Italic`、`Underline`、`Pin to top` 的 `ToggleState` 为 Off/On，两个禁用项为 Off/On 且 `enabled == false`；盒高 32 DIP（±1）。
- **取值**。浅色未选中静止 251、悬停 246、按下 245，选中 (0,103,192)、(24,117,197)、(49,131,203)；按下字色 (93,93,93)（未选中）与 (193,218,239)（选中）。深色未选中 45／50／39，选中 (76,194,255)、(72,178,233)、(67,162,210)，按下字色 (33,81,105)。高对比度预览未选中黑底白字、选中 `Highlight` 黄底黑字、悬停的选中项反转为白底黑字。[浅色](../target/windows-toggle-button/light.png) · [深色](../target/windows-toggle-button/dark.png) · [高对比度预览](../target/windows-toggle-button/contrast.png) · [减少动效](../target/windows-toggle-button/reduced-motion.png)
- **初版动效**。探针检查了悬停时的填充中间帧与减少动效时的瞬切，未采集实际切换的中间帧。初版描边随填充过渡的问题已在下方修复。
- **交互**。`Bold` 点击后读回 `Bold: on`、再点回 `off`；`Pin to top` 走 on → off → on；按下后把指针移出到客户区左上再松开，状态不变；Tab 到 `Underline` 后 `Space` 切换为 on、`Enter` 切回 off；点击两个禁用项状态不变；勾选 `Disable Pin to top` 后该开关 `enabled == false` 且已选状态保留，取消勾选后恢复可切；对 `Italic` 调用 UI Automation `Toggle()` 后读回 `Italic: on`，再切回 `Italic: off`。
- **回归**。`cargo fmt --all`、workspace Clippy（`--all-targets`，0 条警告）、20 项库测试、Rustdoc（`-D warnings`）、`cargo build -p fluent-nsh-showcase --bin toggle_button` 与独立 `toggle_button` 探针四轮（浅色、深色、高对比度预览、减少动效）通过。

#### ToggleButton 双向切换动画复验

基准 `6448fd9` 加未提交的 ToggleButton 实现与动效修改。Windows x64 10.0.26200、150% DPI、Segoe UI、NSH 0.7.2，rustc 1.98.0。用已安装的官方 WinUI Gallery 3.0.4.0 比对浅色文本 ToggleButton，按住鼠标至按下色稳定后在按钮内松开。源码对照 [ToggleButton 模板](https://github.com/microsoft/microsoft-ui-xaml/blob/6218d50ca186b6bbdd84c483be0845f7f4f11bfc/controls/dev/CommonStyles/ToggleButton_themeresources.xaml#L180-L304)及[合成过渡实现](https://github.com/microsoft/microsoft-ui-xaml/blob/6218d50ca186b6bbdd84c483be0845f7f4f11bfc/dxaml/xcp/components/comptree/SharedTransitionAnimations.cpp#L100-L139)：只过渡背景颜色；描边与填充范围随状态即时更新。鼠标仍在按钮内时，释放的目标色是新状态的悬停色。

取消选中时，官方采到内部 `(49,131,202)` 保持蓝色、描边已回到浅灰 `(229,229,229)`；之后内部经过中间色，描边不动。[官方逐帧取样](../target/toggle-official.json)。旧本地程序在同帧采到内部 `(144,186,223)`、描边 `(157,190,219)`，新探针报 `border cross-faded`。修复后，浅色内部从 `(49,131,203)` 经 `(143,186,223)` 到 `(246,246,246)` 时，描边已经稳定为 `(222,222,222)`。这是同一窗口内的采样对照；两端描边值差异来自描边实现及取样位置，输入到采集的时间不能直接用来测量过渡时长。

`cargo test -p fluent-nsh --lib`（20 项）、`cargo build -p fluent-nsh-showcase --bin toggle_button`、目标 Clippy（`-D warnings`）、`cargo fmt --all --check`、`git diff --check`，以及 [Windows 独立探针](../scripts/windows/smoke_toggle_button_specimen.py)均通过。探针在浅色和深色下捕获两个切换方向的中间帧并检查取消选中的描边瞬切；减少动效轮两个方向都只有起、终颜色，高对比度轮验证静止颜色。[浅色](../target/windows-toggle-button-motion/light.png) · [深色](../target/windows-toggle-button-motion/dark.png)。无公开 API 变更；macOS 未复验，未断言和 WinUI 每帧的颜色完全相同。
- **边界**。未加像素基线；未复验真实系统高对比度与减少动效开关、其它 DPI 和 macOS；强调色固定为 Windows 默认值，未跟系统 `AccentPalette` 联动；不支持 WinUI 的第三态 indeterminate。

#### ToggleButton 审核回归

基准为 `2f0adf4` 加本次修复，Windows x64、150% DPI、NSH 0.7.2、rustc 1.98.0。独立探针分别向聚焦的图标按钮发送 Space、Enter 的按下、重复按下和松键，核对 `ToggleState` 与应用回调计数：前两阶段不变，每次松键只产生一次切换；按住 Space 离开并重新进入焦点后再释放不切换。给原生 `ToggleGroup` 动态禁用时，已选子钮保留 On 且忽略点击，填充与直接禁用的已选按钮一致，外缘不再绘制填充或描边；恢复后可再次切换。

高对比度预览采到选中悬停填充和侧边同为 `(255,255,255)`，按下同为 `(0,0,0)`。预览下 ButtonFace 和 HighlightText 都是黑色，库测试使用不同的值单独锁定这两个令牌，以确认按下确实取 HighlightText。`cargo test -p fluent-nsh --lib --locked`（20 项）、独立示例构建、目标 Clippy（`-D warnings`）和 [Windows 独立探针](../scripts/windows/smoke_toggle_button_specimen.py)四轮（浅色、深色、高对比度预览、减少动效）通过。未验证 macOS。

### 2026-12-05 SplitButton

基准为 `6448fd9` 加工作树里的 SplitButton 与独立案例，未提交。Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。对照官方[控件实现](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitButton/SplitButton.cpp)、[默认模板](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitButton/SplitButton.xaml)与[主题资源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitButton/SplitButton_themeresources.xaml)。

- **盒与缝**。主半文字为「Green」时整体 97.33 × 32 DIP，次半 34.67 DIP，分隔线 1 物理像素宽、取 `#dedede`；左、右外描边同为 `#dedede`。浅色静止填充 251、悬停 246、按下 245，与按钮同一套 `ControlFillColor` 合成结果。[浅色](../target/windows-split-button/light.png) · [菜单展开](../target/windows-split-button/menu.png) · [深色](../target/windows-split-button/dark.png) · [高对比度预览](../target/windows-split-button/contrast.png)
- **两半独立**。悬停主半只点亮主半，悬停次半只点亮次半；按住次半期间主半保持 251，松开后菜单展开且两半同时为 245。展开态点外部只收起菜单，主半计数不变。
- **主半与菜单**。点击主半后计数 0 → 1、句子颜色不变、菜单保持关闭；菜单选 Orange 后标签、句子与「Applied」同步更新、菜单关闭。菜单 8 行、左沿与触发器对齐、首行距触发器 8.67 DIP（4 DIP 偏移加 5 DIP 行内缩）、行高约 27 DIP。
- **键盘**。Space 执行主半（计数 → 1）；F4 展开 8 行并报 `Expanded`，Escape 收起并回焦；Alt+Down 同样展开。Alt 组合必须用真实按键注入，post 的 `WM_KEYDOWN` 不带 ALT 上下文。
- **缺陷与修复**。首版把可聚焦的 wrapper 直接当作菜单锚点，菜单打开后同一帧被取消（`OpenChange(false, Cancel)`），探针在等待行数时超时。改成由无焦点的外层视图作锚点、`anchored_menu` 单独接收 `focus: ElementRef` 后恢复；`drop_down` 同步走这条路径，原探针仍通过。另一种变体（wrapper 不可聚焦）也能打开菜单，说明问题在锚点可聚焦，与动画或布局无关。
- **禁用**。禁用副本报 `enabled=false`、Tab 跳过、两次点击都不计数；平台的 `IsKeyboardFocusable` 仍为 true，与 NSH 其他按钮一致。
- **破坏证据**。把高度改成 36 DIP → `the control is 36.0 DIP tall`；删掉 wrapper 的 `.disabled(disabled)` → `the disabled split button reports enabled`。两条都实测。
- **回归**。`cargo fmt --all --check`、库与 showcase 的 `cargo clippy --all-targets -- -D warnings`、16 项库测试、`cargo build -p fluent-nsh-showcase --bin split_button` 与三轮探针（浅色、深色、高对比度预览）通过。未加控件单测，交互由探针断言。
- **边界**。未复验 macOS、其它 DPI、真实系统高对比度主题与减少动效开关。触屏的跨列按下态与 `ToggleSplitButton` 未实现。

#### SplitButton 审核修复复验

基准 `72d3cb1` 加工作树中的修复。Windows x64、150% DPI、NSH 0.7.2。构建独立案例后运行 `python scripts/windows/smoke_split_button.py --touch --out target/split-button-fix/final`。

- **UIA 与键盘**。旧版的 Invoke 报 `Unsupported Pattern`，Expand 失败，Enter 和 Space 按下即计数。修复后 Invoke 只增加一次主操作计数，Expand／Collapse 只开关菜单；禁用副本拒绝这些操作、Tab 跳过。Enter 和 Space 按住或重复均不计数，松键各执行一次；Space 中途失焦再回焦后松开不执行。菜单关闭后焦点返回触发器。
- **指针与触摸**。平级锚点把触发器移出 NSH ContextMenu 的长按监听路径。Windows 触摸注入在两半分别按住至少 750 ms；按住时只有当前半边变色，既不执行主操作也不展开。松手后主半执行一次、次半仅展开；关闭后控件回到静止状态。未用实体触屏复验。
- **颜色与共享控件**。在句子的实际文字区域检查浅色及深色绘制像素；选 Orange 后，计数不变，标签和句子均更新，高对比度预览检查描边。[展开菜单](../target/split-button-fix/final/menu.png) · [实际应用橙色](../target/split-button-fix/final/applied.png)。[DropDownButton 探针](../scripts/windows/smoke_drop_down_button.py)和 [HyperlinkButton 探针](../scripts/windows/smoke_hyperlink.py)均通过：前者覆盖共享弹层、受控禁用、材质与减少动效，后者覆盖共用键盘匹配规则。
- **工程检查**。格式、库与 showcase 的 Clippy、16 项库测试、独立 showcase 构建与库 Rustdoc 通过。Showcase Rustdoc 未完成：单独重跑等待另一 Cargo 任务持有的锁，随后取消。
- **边界**。未复验 macOS、真实系统高对比度、其它 DPI、SplitButton 受控拒绝开关和按住时动态禁用。
- **分隔线预览**。上述探针在 1 DIP 时运行；最终宽度调为 1.5 DIP，颜色和高度不变。只重新构建独立案例并拍摄[浅色预览](../target/split-button-1.5dip-preview.png)，未重跑测试。

### 2026-12-06 ToggleSplitButton

初版为 `27b312c`（基于 `7a374b0`），下文包含该版本和未提交的复审核修。Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。对照官方 [ToggleSplitButton 实现](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitButton/ToggleSplitButton.cpp)、[自动化 peer](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitButton/ToggleSplitButtonAutomationPeer.cpp)、[默认模板](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/SplitButton/SplitButton.xaml) 与 [WinUI Gallery 的 ToggleSplitButton 页](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/ToggleSplitButton/ToggleSplitButtonPage.xaml)。

- **盒与勾选外观**。整体 32 DIP 高，主半按内容、次半 35 DIP；勾选时两半同取强调色。浅色静止 `(0, 103, 192)`、悬停 `(24, 117, 197)`、按下 `(49, 131, 202)`，与库内 Accent Button 同源；勾选按下保留强调描边，菜单展开时两半按下且描边透明；分隔线在强调色上取 `#37000000`。[浅色已应用](../target/windows-toggle-split-button/applied.png) · [菜单展开](../target/windows-toggle-split-button/open.png) · [深色](../target/windows-toggle-split-button/dark.png) · [高对比度预览](../target/windows-toggle-split-button/contrast.png)
- **切换**。点击主半一次切到 Off，说明文字变为「ToggleSplitButton: unchecked, no list.」；再点一次回到 On。首次点击后指针仍悬停，填充回到未选的 246，而不是 251；探针先移开指针再断言静止色。点次半只展开菜单，勾选不变。
- **菜单与文本**。选择「Roman numerals list」后，说明变为「checked, Roman-numeral list.」，菜单关闭、焦点回到按钮。由于 NSH 的编辑框是纯文本，原文与列表预览分离；关闭／开启格式和更换样式后，用 UIA 验证原文（包括 `mix. `、`• ` 和末尾换行）未被改写。WinUI Gallery 的 Flyout 是两个并排按钮，本库复用共享锚定菜单，因此呈现为两行菜单项。
- **键盘**。Space／Enter 按住不切换，松键切换一次；按住期间注入三次自动重复，`ToggleState` 不变；F4 只展开菜单、不切换勾选；Escape 关闭并把焦点送回按钮。恢复重构时遗漏的展开快捷键修饰符过滤；普通 SplitButton 探针核对 Ctrl+F4、Shift+F4 不展开，F4、Alt+Down 仍可展开。
- **无障碍**。UIA 节点为 `Button`，名称「Bullets」，`ToggleState` 跟随勾选，`ExpandCollapse` 可用；设置 `pressed` 后平台不再提供 `InvokePattern`。`TogglePattern.Toggle` 只切换勾选，不调用 `press`，与 WinUI 的 `ToggleSplitButtonAutomationPeer` 一致。探针断言 Invoke 报 `Unsupported Pattern`、Toggle 前后点击计数不变，而 Space 松开计数恰好加一。
- **深色与高对比度**。深色强调色 `(76, 194, 255)`；高对比度预览静止为黄色填充、黑前景、白描边。勾选态悬停用系统 `ButtonText` 填充与 `ButtonFace` 前景，按下交换；键盘按住时两半都换前景，避免次半箭头与背景同色。探针在悬停和按住 Space 时分别取样两半背景与图标。
- **实现修正**。首轮探针把断言写进 `eventually` 的回调，`eventually` 不捕获 `AssertionError`，第一次读到的旧树直接终止用例。改为返回布尔的谓词后通过。另修正了两处断言：点击后指针仍在按钮上，应期望悬停色；键盘用例在菜单已选罗马数字后仍期望「bulleted list」。还修了一处实现缺陷：`group_hover`／`group_active` 把填充色按构建时的勾选态固化为值，勾选后再取消勾选，悬停仍残留强调色；改为动态闭包后，未勾选悬停回到 `246`，探针加入该断言。分隔线也有同类问题：它原本是两半之间的独立视图，`#37000000` 直接叠在页面上，勾选时呈现为灰色；官方模板的 `PrimaryBackgroundGrid` 横跨主半与分隔线列，因此改为先铺当前强调填充、再叠半透明令牌，主半悬停／按下／展开时底色跟随，探针按合成结果 `(0, 81, 151)`／`(60, 152, 200)` 断言。随后发现分隔线作为独立全高视图会越过两半上下 1 DIP 描边，在填充上方露出一小截；把它移到主半填充内部（绝对定位在右沿）后，分隔线随填充起止，不再穿出按钮轮廓。探针新增 `divider_within_fill`，比较分隔线与相邻填充的首末可见行。
- **取消勾选白闪**。分隔线颜色原先随勾选信号瞬时切换：取消勾选后的第一帧，`#DEDEDE` 已经压在仍在退场的强调填充上（120 fps 抓帧为 `(217, 230, 235)`，同帧填充 `(28, 120, 198)`），视觉上是一道白线闪一下。把分隔线颜色改为与填充相同的 83 ms 线性过渡后，同一阶段填充 `(27, 118, 199)` 时分隔线为 `(18, 90, 152)`，随后两者一起落到 `(222, 222, 222)`／`(246, 246, 246)`；A/B 抓帧保存在 `target/divider-flash/`（`flash_old.mp4`、`flash_fixed.mp4`）。减少动效时过渡时长为 0，直接切换。复审后探针在 Space 松开后采同一帧的填充与分隔线，要求实际看到过渡帧；仅移除分隔线的过渡会失败，实测报 `near-white divider flashed over blue: stroke=(222, 222, 222), background=(49, 131, 203)`。
- **回归**。复审执行 `cargo fmt --all --check`、`cargo test -p fluent-nsh --lib --locked`（32 项）、`cargo test -p fluent-nsh-showcase --bin toggle_split_button --locked`（1 项）、库和 showcase 的 `cargo clippy --all-targets --locked -- -D warnings`、两个 split button 案例的构建和 Windows 探针。两套完整 Windows 探针在控件修正后通过。最终补上列表预览的主题前景色后，重跑完整 ToggleSplitButton 探针时未能激活前台窗口；改用 UIA 聚焦和窗口抓帧，复验最终代码的分隔线过渡、深色与高对比度键盘按住画面通过。[罗马数字预览](../target/windows-review-toggle-split-fix/applied.png) · [高对比度按住 Space](../target/windows-review-toggle-split-fix/contrast-space-held.png)。库 Rustdoc 在初版通过，未在复审改动后重跑。
- **边界**。未复验 macOS、其它 DPI、真实系统高对比度主题、减少动效、触摸长按与受控 `open` 拒绝；勾选为布尔受控，不做 WinUI 之外的三态；WinUI Gallery 的 Flyout 内容按本库菜单模型改写。

### 2026-12-05 CheckBox

初版为 `a75d6cb`。Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。对照官方[主题资源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/CheckBox_themeresources.xaml)与[动画源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/AnimatedIcon/AnimatedVisuals/AnimatedAcceptVisualSource.cpp)。独立样张 `showcase/src/bin/checkbox.rs` 与探针 `scripts/windows/smoke_checkbox_specimen.py`。

- **几何**。UI Automation 里两态行盒 226×48 物理像素，即 150.7×32 DIP（`CheckBoxHeight`）；标记格 30 px，即 20 DIP（`CheckBoxSize`）。260 DIP 容器里的长标签行宽 390 px，即 260 DIP，高 90 px，即三行文字；标记在行内垂直居中，文字顶部对齐。此前 `.self_start()` 让行取 max-content、不按容器换行的问题，用 `min-width:120` + `max-width:100%` + `align-self:flex-start` 修正。
- **颜色**（浅色页 #F3F3F3 上取色）：未选静止 237（`ControlAltFillColorSecondary` 2.4% 黑）、悬停 229（`Tertiary`）、按下 220（`Quarternary`），探针断言三层严格递减；选中填充 (0, 103, 192)。悬停与按压只加深标记框，行本身没有背景。深色下禁用填充 67、勾 166，与按钮文档的合成公式一致。
- **动画**。点击未选框后连拍：第一帧还没有墨迹，随后出现部分勾，静置后白墨迹 28 像素；点击已选框，三帧内墨迹回落到 0。画入 19 帧 316.7 ms、抹除 4 帧 66.7 ms、缓动 `(0.55,0,0,1)` 与 `(0.167,0.167,0.833,0.833)` 来自 Lottie 标记表与实现配置；屏幕采样包含输入派发与 `PrintWindow` 的延迟，只用于证明“有中间帧”，不用于测时。`--reduced-motion` 轮点击后三帧都是 28，没有中间值。
- **交互**。两态点击在 `unchecked` 与 `checked` 之间切换并同步状态文字；两次 `Cycle value` 之后进入 `Indeterminate` 且文字变 `Mixed`，再点击复选框请求 `Checked`；三个禁用标记在 UI Automation 里 `enabled == false`，点击后状态不变。混合态没有过渡（官方 Lottie 也没有从 `Indeterminate` 出发的段），探针按离散切换验收。
- **高对比度预览**。页面 #000000，未选描边取到 ButtonText（最亮 255），禁用选中填充 #C0C0C0（GrayText），勾取 WindowColor。此前禁用混合勾沿用 `AccentFillColorDisabled` 会与黑底同色，已改为 GrayText。
- **回归**。`cargo fmt --all --check`、workspace Clippy（`--all-targets -- -D warnings`）、21 项库测试、库的 Rustdoc 通过（`cargo doc -p fluent-nsh --no-deps`；showcase 各 bin 的 rustdoc 在本机未跑通，未计入）；独立 `checkbox` 样张的浅色、深色、高对比度预览与减少动效四轮探针通过。[浅色](../target/windows-checkbox-specimen/light.png) · [深色](../target/windows-checkbox-specimen/dark.png) · [高对比度预览](../target/windows-checkbox-specimen/contrast.png) · [减少动效](../target/windows-checkbox-specimen/reduced-motion.png)
- **边界**。未复验真实系统高对比度与系统动画开关、其他 DPI、macOS；勾是按官方容器变换折算出的直线段近似（圆头、1.225 DIP），不是逐帧贝塞尔路径。

#### CheckBox 审核修复复验

审核修复 `2e2aaf5` 与主线 `0277a00` 合并后，重新构建独立样张：`cargo build -p fluent-nsh-showcase --bin checkbox --locked`；运行 [Windows 探针](../scripts/windows/smoke_checkbox_specimen.py)：`python scripts/windows/smoke_checkbox_specimen.py --out target/windows-checkbox-review`。

浅色、深色、高对比度预览与减少动效四轮均通过。探针在勾刚开始画入时切到混合态，核对早期与稳定后的标记像素相同；画入与抹除都采到部分勾，减少动效轮直接落位。深色静止未选框核对黑色 `#19000000` 叠层；高对比度的悬停混合框核对 Highlight 描边与横线、HighlightText 填充。UIA 确认 Space 取消选中、`Toggle()` 重新选中，三个禁用标记提示禁用且点击不改变状态。

格式、workspace Clippy（`--all-targets -- -D warnings`）、28 项库测试、库 Rustdoc（`-D warnings`）和 Git 差异检查通过。截图见[浅色](../target/windows-checkbox-review/light.png)、[深色](../target/windows-checkbox-review/dark.png)、[高对比度预览](../target/windows-checkbox-review/contrast.png)与[减少动效](../target/windows-checkbox-review/reduced-motion.png)。

### 2026-12-06 ComboBox

对照官方 [ComboBox 主题资源](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/ComboBox/ComboBox_themeresources.xaml)与本机 Windows App SDK 1.8 的 `Themes/generic.xaml`（`DefaultComboBoxStyle` 34551、`DefaultComboBoxItemStyle` 34849）。独立样张 `showcase/src/bin/combo_box.rs`（720 × 900，150% DPI），探针 [smoke_combo_box_specimen.py](../scripts/windows/smoke_combo_box_specimen.py)，截图在 `target/windows-combo-box-specimen/`。

- **几何**。UIA 里字段 300 × 48 物理像素，即 200 × 32 DIP（`ComboBoxMinHeight`）；右侧箭头列 38 DIP、箭头 12 DIP，行高 32 DIP、行外边距 5/2、内边距 11/5/11/7，弹层圆角 8 DIP（`OverlayCornerRadius`）。
- **交互**。三个字段在 UIA 里都是 `ControlType.ComboBox`，名称取 `header`，字段内 Text 依次显示 `Blue`、`Calibri`、`11`。指针点开 Colors 后列表出现 Green/Yellow 等四项，点 Green 后字段与 100 × 30 色块同时变绿（取色与 `(0,128,0)` 相差 ≤ 6）；键盘从字段按 Down 打开、再按 Down 高亮 Red、Enter 取值，字段显示 Red；Font 选 Arial、Font Size 选 36 均回写；Esc 关闭列表且值保持 Red。UIA 未暴露 ValuePattern，探针以字段内 Text 作为读屏所见值。
- **颜色**。字段静止 `ControlFillColorDefault`、悬停 `Secondary`、按下 `Tertiary`，行选中与悬停 `SubtleFillColorSecondary`、按下 `Tertiary`，选中 Pill 用强调色，箭头 `TextFillColorSecondary`；这些令牌到像素的合成与按钮/复选框文档的公式一致。深色下字段 #2C2C2C 附近、弹层略亮 1 级，Pill 与文字保持对比；高对比度预览里字段四边与箭头为 ButtonText 白、Pill 取高亮色。修复记录：高对比度初版只有一条灰底边，改为 `p.ink` 后四边闭合。
- **动画**。参考 [WinUI SplitOpenThemeAnimation](https://github.com/microsoft/microsoft-ui-xaml/blob/main/dxaml/xcp/dxaml/lib/ThemeAnimations.cpp#L653-L683)，从所选行周围已有高度、不透明的可见带开始，250 ms 内让上下裁剪边同速外移；桌面收起不播动画，减少动效时跳过入场裁剪。行按下 Pill 167 ms 缩到 0.625；颜色切换即时。
- **回归**。`cargo fmt --all --check`、workspace Clippy（`--all-targets -- -D warnings`）、`cargo test --workspace`、`cargo doc -p fluent-nsh --no-deps`（`RUSTDOCFLAGS=-D warnings`）、`cargo build --workspace --bins` 均通过；`cargo deny --offline check` 报 advisories/bans/licenses/sources 全 ok。在线 `cargo deny check` 因本机无法连接 github.com 取 advisory-db 而失败，与代码无关。
- **边界**。未实现可编辑（`IsEditable`）变体，WinUI Gallery 第三例在样张里改为选择式并在文档记录；弹层不按窗口剩余空间收缩，窗口过矮时会伸出窗外；展开位置在选中行靠近窗口顶边时被 NSH 夹到窗口顶（WinUI 会滚动列表内容保持选中行对齐）；未复验真实系统高对比度与动画开关、其它 DPI、macOS。
- **展开位置**。按 WinUI `ComboBox::ArrangePopup`/`GetNonPannablePopupLayout` 实现：弹层位置 = 字段顶 − 6 DIP − 36 DIP × 选中行号，选中行压在字段上。150% DPI 实测（临时 UIA 探针）：Colors 字段顶 551 px，Blue 行顶 552；选 Yellow 后列表顶 381、Yellow 行顶 552；Font 选 Calibri 时字段顶 733、Calibri 行顶 735。Font Size 的 14 项列表：11 行推出索引 2.98、24 行 8.98，48 与 72 被窗口顶边夹住（推出索引同为 9.96）——NSH 把弹层夹在窗口内，WinUI 则滚动列表内容保持选中行对齐，已记入组件文档与下方边界。
- **动效复验**（基线 `7a374b0`，未提交改动）。以生产时长录取 Font 样例的 [展开中间帧](../target/windows-combo-box-specimen/animation-open-frames.png)：按 Calibri 行中心取样，早期帧的上下边界各距中心约 84 物理像素，之后上边先到达弹层边缘，行位置不动。`Esc` 后首张有效采样从约 30 ms 开始，已无弹层像素，后续帧无残留。Rust 几何测试覆盖居中/偏心初始高度、上下等距与滚动视口估算。
- **本轮检查范围**。最终格式、工作区 Clippy、ComboBox 定向单测、独立样张构建及 Windows 原生探针均通过。工作区测试在增加空列表/分组保护前通过，最终复跑等待共享 Cargo 产物锁后取消；工作区 rustdoc ，已取消；未完成全量二进制构建。在线 `cargo deny` 无法连接 GitHub，离线复验通过（RustSec 缓存 `7720381`，2026-12-05；未在线复核撤回状态）。
- **截图**。[浅色静止](../target/windows-combo-box-specimen/light.png) · [浅色展开](../target/windows-combo-box-specimen/light-open.png) · [深色展开](../target/windows-combo-box-specimen/dark.png) · [高对比度预览](../target/windows-combo-box-specimen/high-contrast.png) · [减少动效](../target/windows-combo-box-specimen/reduced-motion.png)

#### 展开时长与阴影复验

同一基线 `7a374b0` 加未提交 ComboBox 改动，Windows 150% DPI。按 [WinUI 源码时长](https://github.com/microsoft/microsoft-ui-xaml/blob/main/dxaml/xcp/dxaml/lib/SplitOpenThemeAnimation_Partial.h#L16-L17)保留 250 ms，移除阴影留白对裁剪终点的影响；展开完成帧才应用阴影。Rust 定向测试覆盖居中和偏心选项在 249 ms 仍未到真实边界、250 ms 解除裁剪。

[Font 展开取帧](../target/windows-combo-box-specimen/animation-shadow-frames.png)使用未放慢的独立样张：拍摄区间 26–53 ms、195–218 ms 分别匹配 124/246、245/246 个展开后的列表像素，两个区间都没有采到阴影（0/352）；301–319 ms 列表和阴影采样点全部匹配稳定帧。入场中途按 Esc 无残留，立即重开重新裁剪、无阴影闪现；开启样张的减少动效后直接显示完整弹层和阴影。拍摄区间是 `PrintWindow` 调用的开始与结束，不等同于精确的显示帧时间。

本次格式、工作区 Clippy（`--all-targets -- -D warnings`）、工作区测试、库 Rustdoc、独立 `combo_box` 二进制构建、Git 差异检查与 Windows 独立探针通过。工作区 Rustdoc 、已取消；依赖审核使用离线 RustSec 快照 `7720381`（2026-12-05）并通过，未在线核对撤回状态。

#### 阴影淡入复验

展开仍为 250 ms，阴影改为展开后单独淡入 160 ms。[独立样张取帧](../target/windows-combo-box-specimen/animation-shadow-fade-frames.png)在 195–225 ms 仍未采到阴影；325–351 ms 与 365–392 ms 时列表采样点已全部与稳定帧相同，阴影区域相对于稳定帧分别达到 17.9% 与 67.8% 的变暗幅度；470–487 ms 达到完整阴影。淡入中按 Esc 仍立即移除弹层，重开时没有残留阴影；减少动效直接显示完整阴影。独立 Windows 探针四种外观及工作区测试、Clippy 通过。

#### Font Size 多余滚动条复验

Windows 150% DPI，720 × 900 DIP 独立样张。原先十四行已经占满 504 DIP 行视口，上下留白仍被计为可滚动内容；滚轮让首行移位并显示滚动条，[修复前截图](../target/windows-combo-box-specimen/size-scrollbar-wheel-baseline.png)。将留白移到弹层外框上之后，字号列表的首尾行位置不因滚轮移动，选中行仍与字段对齐，[修复后截图](../target/windows-combo-box-specimen/size-after-wheel.png)。新增原生回归断言在旧二进制上失败、在新二进制上通过。长列表仍受相同行视口高度限制，保留 NSH 滚动。[阴影淡入复验](../target/windows-combo-box-specimen/animation-shadow-fade-after-scroll-fix.png)仍能采到展开无阴影、渐入与完整阴影。格式、工作区 Clippy、工作区测试、库 Rustdoc、独立样张构建和探针通过；依赖审核使用同一离线 RustSec 快照。

#### 2026-12-07 审核问题复验

基于 `81c3bd2`，Windows 150% DPI。[独立样张探针](../scripts/windows/smoke_combo_box_specimen.py)通过浅色、深色、高对比度预览和减少动效四轮。正常高度的字号列表可完整显示十四项，缩短窗口后可滚到 `72`、选中并重开，选中行仍在客户区内。[短窗口截图](../target/windows-combo-box-specimen/size-short-window.png)

真实 `Alt+Down` 可开合列表。高对比度预览中，方向键将高亮移到目标项，像素变化与 Enter 提交结果一致。临时原生样张复验了展开中禁用后立即收起、零次选值回调及原值保留，也核对了分组标题后的选中行对齐、四十项列表的 `Home` / `End` 导航，以及未设初始值时先高亮再确认的行为。选中行滚出虚拟渲染范围后，NSH 会暂时把弹层放回字段一侧。

按生产时长取帧，展开裁剪期间未采到阴影，完全展开后采到由弱到强的阴影；淡入中按 Esc 立即关闭，重开从起始状态播放，启动时启用减少动效则直接落位。另在 NSH Core 向已挂载组件注入减少动效环境变化，确认入场中停止请求动画帧，随后重开也跳过动画，恢复偏好后再次打开会播放入场。桌面选项在指针按下时提交并关闭，组件规范据此修正了旧记录中的选中标记缩放说明。

格式、Git 差异检查、工作区 Clippy、32 项库测试、库 Rustdoc、独立样张构建与 Windows 探针均通过。依赖审核沿用离线 RustSec 快照 `7720381`（2026-12-05）。

#### 2026-12-07 展开边框复验

基于 `7b6c8f9`，Windows 150% DPI。核对 WinUI `ComboBoxDropdownBorderThickness=1` 与 `BackgroundSizing="InnerBorderEdge"`，将描边改为在默认窗口底色上的合成色。浅色四边从 `#F0F0F0` 改为 `#E5E5E5`，深色从 `#212121` 改为 `#1A1A1A`。四边像素断言在旧二进制上失败，在新二进制的浅色、深色、高对比度预览和减少动效场景均通过。[浅色截图](../target/windows-combo-box-specimen/light-open.png) · [深色截图](../target/windows-combo-box-specimen/dark.png)

格式、Git 差异检查、工作区 Clippy、库测试、库 Rustdoc、离线依赖审核与独立样张构建通过。

#### 2026-12-07 选项悬停复验

Windows 150% DPI。用真实鼠标在旧二进制复现 Green 底色残留。浅色独立样张的回归探针通过 Windows 鼠标移动消息移入 Green，再移出弹层。修正后 Green 回到普通底色，Blue 保留选中底色，列表保持展开。方向键可以重新显示当前行的高亮，从键盘切回鼠标后，鼠标移出也能清除 Red 的悬停底色。[悬停截图](../target/windows-combo-box-specimen/light-hover.png) · [移出截图](../target/windows-combo-box-specimen/light-hover-leave.png)

Windows 独立样张、高对比度方向键与 Alt+Down、短窗口滚动、格式、Git 差异检查、工作区 Clippy 与库测试通过。

#### 2026-12-07 选中条按压动效复验

Windows 150% DPI。WinUI 的 `SelectedPressed` 用 167 ms 和 `cubic-bezier(0,0,0,1)` 将选中条的高度从 16 DIP 缩到 10 DIP。[官方模板](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/ComboBox/ComboBox_themeresources.xaml#L721-L727)

独立样张的蓝色像素从 24 行缩至 14 行（两端的抗锯齿像素未计入），并采到 16 行的中间帧。减少动效轮从初始高度直接落到按压高度。探针也检查拖出行时恢复、在行内松手后收起列表、选值保留以及重开时的初始高度；旧二进制在按住后高度断言失败。[展开](../target/windows-combo-box-specimen/light-open.png) · [按住](../target/windows-combo-box-specimen/light-selected-pressed.png) · [减少动效](../target/windows-combo-box-specimen/reduced-motion-selected-pressed.png)

独立样张构建、格式、Git 差异检查、工作区 Clippy 和 32 项库测试通过。

### 2026-12-06 RadioButton

#### 问题与结果

被测版本为 `1a2c947` 加本次未提交的修复。对照官方 [RadioButton 模板](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/RadioButton_themeresources.xaml#L194)、[RadioButtons 组资源](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/RadioButtons/RadioButtons_themeresources.xaml)、[WinUI Gallery 示例 XAML](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/RadioButton/RadioButtonPage.xaml#L21-L74)和[颜色处理](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/RadioButton/RadioButtonPage.xaml.cs)。[独立样张](../showcase/src/bin/radio_button.rs)初始无选中项，Background / Border 只更新同一块色板的对应属性。

`fluent_radio` 现在返回可直接组成数组的 `RadioOption`（仍可直接作为子元素）；[内置单列／单行组](../src/controls/radio/group_layout.rs)避免竖组响应左右键或方向键首尾循环。自定义 `fluent_radio_group` 和独立选项仍走 NSH 原入口。修复不改变 RadioButton 的绘制状态矩阵，也不改动 CheckBox / ToggleButton 的实现；复验由库测试覆盖。中英文 README、[子系统索引](subsystems/README.md)和 [RadioButton API](controls/radio-button.md)已同步。

#### 验证记录

Windows x64 10.0.26200，NSH 0.7.2，rustc 1.98.0，NSH 原生 Windows 窗口、Segoe UI、150% DPI。

- **通过：原生样张**。`cargo build -p fluent-nsh-showcase --bins --locked`；`python scripts/windows/smoke_radio_button_specimen.py --out target/windows-radio-review`。核对初始提示、同组单一 Tab 停点、Space、纵横组方向键、跳过禁用项、点击与 UIA `Select`、260 DIP 长标签换行。两种禁用用例的 UIA `Select` 都报 `element-not-enabled`，禁用回调计数始终为零。共享预览为 50 DIP 高、10 DIP 边框，两组各三项的色值和互不干扰均通过。
- **通过：样式与动效**。浅色已选内点静止／悬停／按下实测为 14／16／12 px；本轮悬停转按下按帧采到 16 → 14 → 12 px，没有回弹。减少动效首个可采帧已在目标尺寸（悬停约 62 ms、按下约 55 ms；不推断这之前的实际画面）。未选按住的白点只缩放、不淡入。深色核对未选叠层与强调色；高对比度预览核对 Highlight 描边与内点、HighlightText 选中填充。截图：[浅色](../target/windows-radio-review/light.png) · [深色](../target/windows-radio-review/dark.png) · [高对比度预览](../target/windows-radio-review/contrast.png) · [减少动效](../target/windows-radio-review/reduced-motion.png)。
- **通过：静态验证**。`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test -p fluent-nsh --lib --locked`（39 项）、库 Rustdoc（`cargo doc -p fluent-nsh --no-deps --locked`，`RUSTDOCFLAGS=-D warnings`）和离线 `cargo deny --offline --locked check`。RustSec 数据库为本地缓存 `7720381`（2026-12-05），未在线复核撤回状态；只有重复版本警告。
- **回归失败证据**。用 NSH 原组按修复后的「未选中时进出组」流程运行同一探针，曾在第二个 Tab 失败（仍未离开 Options）；改为每组一个原生焦点停点后通过。探针只在验证按住像素时注入真实按下，且失败也会释放鼠标。
- **未验证**。未复验系统高对比度、系统动画开关、其他 DPI、中文长标签、窄窗口、macOS、Ctrl 加方向键的原生按键路径。渐变描边近似和多行网格限制见 [RadioButton](controls/radio-button.md#已知偏差)。

### 2026-12-06 ToggleSwitch

基准为工作树分支 `ToggleSwitch` 的 `7a374b0`（合并审核后的 CheckBox）加未提交改动。Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。对照本机 WinUI 3 `generic.xaml`（`microsoft.windowsappsdk.winui/1.8.260224000`，`DefaultToggleSwitchStyle` 26122–26553 行）与 [WinUI Gallery 的 ToggleSwitch 页](https://github.com/microsoft/WinUI-Gallery/blob/main/WinUIGallery/Samples/ToggleSwitch/ToggleSwitchPage.xaml)。新增 [`fluent_toggle_switch` / `fluent_toggle_switch_with_content`](../src/controls/toggle_switch.rs)，文档落在 [ToggleSwitch](controls/toggle-switch.md)，独立样张 `showcase/src/bin/toggle_switch.rs`，探针 `scripts/windows/smoke_toggle_switch_specimen.py`。

- **几何**。无标题开关的 UIA 盒为 231×60 物理像素，即 154×40 DIP（`ToggleSwitchThemeMinWidth`）。轨道从盒左沿起恰好 40×20 DIP，行内上下各留 10 DIP；1 DIP 描边落在盒左沿；12 DIP 圆点距轨道内沿 4 DIP；内容文字距轨道 12 DIP。标题在轨道上方 4 DIP。滑块容器 20 DIP，开态位移 20 DIP。
- **配色**（浅色页 #F3F3F3 上取色）：关态填充 237、悬停 229、按下 220；关态描边 134；关态圆点 90。开态填充 (0, 103, 192)，圆点白。深色关态 29／42／48、描边 154、圆点 204，开态 (76, 194, 255)。高对比度预览下关态为黑底白描边、开态为 Highlight 填充与 HighlightText 圆点，禁用描边与文字为 GrayText。
- **交互**。UI Automation 里两个开关都是唯一的 `Button` 节点并暴露 Toggle 状态（`Off`／`On`）；On/Off 内容文字对 UIA 隐藏。真实指针按下时只进入按下像素、不提交，松开才切换并同步 `IsOn` 与 `Toggle work` 读数；Space 按下不提交、松开提交一次。禁用开关 `enabled == false`，点击与键盘都不改变状态。
- **动效**。按下后连拍：轨道在约 83 ms 内出现严格介于两端的中间色（浅色与深色各采到中间帧），圆点尺寸由 12 变 14（悬停）与 17×14 的胶囊（按下，外缘距轨道边框 3 DIP、另一端贴住滑块内侧边缘，实测 3.3 DIP，按下胶囊实测约 16 × 13.3 DIP）；滑块位移在同一段采样里从 0 走到 20 DIP。`--reduced-motion` 轮首个可见帧即终态，没有任何中间样本。高对比度轮因为截图延迟可能采不到 83 ms 的中段，只断言终态。
- **独立样张的配套指示环**。开关开启时右侧 32 DIP 的强调色圆弧出现并持续旋转（两帧间隔 180 ms 的裁剪区域不同），关闭时消失；减少动效下不旋转。这是 WinUI Gallery 里 `ProgressRing IsActive="{x:Bind ToggleSwitch2.IsOn}"` 的本地替身，不是新的 ProgressRing 控件。
- **回归**。`cargo fmt --all --check`、workspace Clippy（`--all-targets -- -D warnings`）、34 项库测试（含 6 项 ToggleSwitch 几何／配色／高对比度测试）、库与 showcase 的测试目标通过；独立 `toggle_switch` 样张的浅色、深色、高对比度预览与减少动效四轮探针全部通过。[浅色](../target/probe/toggle-switch/light.png) · [深色](../target/probe/toggle-switch/dark.png) · [高对比度预览](../target/probe/toggle-switch/contrast.png) · [减少动效](../target/probe/toggle-switch/light-reduced.png)
- **边界**。未复验真实系统高对比度与系统动画开关、其它 DPI、macOS 与 Linux；滑块滑动时长是对 `RepositionThemeAnimation` 的等价近似（167 ms）；按压圆点是 17×14 的胶囊，外缘固定留 3 DIP、内缘贴住滑块边缘（开态靠右、关态靠左）；点击标题也会切换（整个控件是一个按钮）；未实现 `OnContentTemplate`。拖动切换见下方追加记录。

**按压动效复验（同一基准，追加未提交改动）**。用 [Windows 探针](../scripts/windows/smoke_toggle_switch_specimen.py)对真实指针按下采集桌面合成器的轨道中心行。150% DPI 下，关态圆点的左右边界（相对轨道左缘，物理像素，右端不含）从 `[5,25)` 到先内移的 `[6,28)`，再扩至 `[5,30)`、`[5,31)`；减少动效只采到 `[5,25)` → `[5,31)`。旧二进制只有悬停与胶囊终态，无法满足内移过渡帧断言。新增几何单测直接核对开、关两种方向的起始圆形、中间宽度和 17×14 DIP 终态。最终探针的浅色、深色、高对比度预览、减少动效四轮通过；`cargo fmt --all --check`、workspace Clippy、workspace 测试（库 35 项）与全部二进制构建通过。workspace Rustdoc 停滞后终止，`cargo deny --locked check` 无法连到 GitHub 更新 RustSec 公告库，均不计为通过。未复验 macOS 或实际系统高对比度配置。

**拖动复验（同一基准，追加未提交改动）**。对照 [WinUI `MoveCompleted`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/dxaml/xcp/dxaml/lib/ToggleSwitch_Partial.cpp#L442-L475)。[Windows 探针](../scripts/windows/smoke_toggle_switch_specimen.py)在 150% DPI 下，用实际指针按住验收：2 DIP 短拖仍移动且松手不误作点击；越过端点后折返仍正确限位；拖回原点不中途提交；两方向恰到 10 DIP 均在松手时切换；移出控件后松手仍完成；注入失捕获消息后取消；事后 UIA Toggle 保持可用。浅色、深色、高对比度预览及减少动效四轮通过，旧二进制则失败于 `Off: capsule must follow X to 2 DIP`。格式、工作区 Clippy、测试（库 37 项）及全部二进制构建通过；工作区 Rustdoc 再次停滞后终止，未重跑前述受网络阻断的依赖审计。未用实物触屏、RTL 或 macOS 复验。

**拖动端点间距复验（同一基准，追加未提交改动）**。旧样张在关态将胶囊拖到右端时，中心行像素断言失败于 `Off: capsule must follow X to 20 DIP`。修正后，几何测试核对两态共用的三个胶囊区间：左端 `[3,20]`、中点 `[11.5,28.5]`、右端 `[20,37]`，单位均为 DIP；松手阈值仍使用原始指针位移。150% DPI 的 [Windows 探针](../scripts/windows/smoke_toggle_switch_specimen.py)在浅色常规与减少动效下验证双向端点、反向拖动和松手；完整四轮探针通过。工作区格式、Clippy、测试（库 38 项）及样张构建通过。

**控件审核修复复验（`a8a08a4` 加未提交改动）**。只验证 ToggleSwitch 本体与独立样张。Windows 11 x64 26200、150% DPI、NSH 0.7.2。构建 `cargo build -p fluent-nsh-showcase --bin toggle_switch --locked` 后，运行 [独立探针](../scripts/windows/smoke_toggle_switch_specimen.py)，浅色、深色、高对比度预览及减少动效四轮通过：开启后禁用仍暴露 UIA `On` 且不可用；轨道中心浅色为 191、深色为 67，高对比度为窗口底色并保留 `GrayText` 描边。增加 `--touch` 的独立验收通过：从开关起手注入原生纵向触摸可滚动父容器，开关状态不变；横向拖动仍在松手后提交。滑动检查按帧测量圆点边缘，浅色轮约 38 ms 实测边界 `23..40 px`，介于端点 `7..23 px` 与 `37..53 px`；31 组仅轨道淡入且圆点瞬移的合成帧均无法通过位移断言。未在 Windows 实物触屏或 macOS 复验；本轮未重跑之前受阻的 Rustdoc 与在线依赖审计。

### 2026-12-07 Slider

#### 问题与结果

被测版本为 `bb9f33f` 加本次未提交的改动。对照官方 [Slider 主题资源](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/CommonStyles/Slider_themeresources.xaml)、[`Slider_Partial.cpp` 的取值与拖动换算](https://github.com/microsoft/microsoft-ui-xaml/blob/main/dxaml/xcp/dxaml/lib/Slider_Partial.cpp)、[WinUI Gallery Slider 页](https://github.com/microsoft/WinUI-Gallery/tree/main/WinUIGallery/Samples/Slider)与[颜色令牌](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/CommonStyles/Common_themeresources_any.xaml)。此前库内没有 Slider；NSH 自带的滑块无法承载 WinUI 的模板（滑块是单个元素，放不下随指针态缩放的 12 DIP 内点；滑块中心走满整条轨道，而 WinUI 是 `fraction × (轨长 − 18)`，两端滑块完整落在轨内），因此新增[自绘实现](../src/controls/slider.rs)，公开 [`fluent_slider` / `fluent_slider_with_commit`](../src/controls/slider.rs) 与 `SliderSettings`，文档落在 [Slider](controls/slider.md)，独立样张 `showcase/src/bin/slider.rs`，探针 `scripts/windows/smoke_slider_specimen.py`。

#### 验证记录

Windows x64 10.0.26200，NSH 0.7.2，rustc 1.98.0，NSH 原生 Windows 窗口、Segoe UI、150% DPI。

- **通过：原生样张**。`cargo build -p fluent-nsh-showcase --bins --locked`；`python scripts/windows/smoke_slider_specimen.py`，浅色、深色与高对比度预览三轮全部通过（`slider specimen: ok`），产物在 `target/probe/slider/`。UIA 中九个滑块都是唯一的 `ControlType.Slider`，`enabled` 与设置一致（`Slider5` 为 false，其余 true），都没有可命名的子节点。
- **几何**。200 DIP 宽的滑块 UIA 盒为 300×48 物理像素，即 200×32 DIP（`SliderHorizontalHeight`）；290 DIP 宽为 435×48；120 DIP 宽为 180×48；早期垂直样张用 32×150 DIP；最终 WinUI Gallery 对照样例为 100×100 DIP，32 DIP 是内部轨道带宽，不是样例宽度。滑块中心行程等于轨长 − 18：在 25% 与 75% 处点击分别落到 25 与 75，两端点击落到 0 与 100；18 DIP 滑块盒不出轨道，22 DIP 圆盘允许 2 DIP 外伸（`Border Margin="-2"`）。
- **配色**（浅色页 #F3F3F3 上取色）：轨道 134（`ControlStrongFillColorDefault` 的 `#72000000` 合成值）、禁用轨道 166（`#51000000`）、强调填充 (0, 103, 192)（`AccentFillColorDefault`）、滑块圆盘白、1 DIP 描边 15% 黑、内点强调色。深色轨道 154（`#8BFFFFFF`）、禁用 87（`#3FFFFFFF`）、强调填充 (76, 194, 255)、圆盘 69（`ControlSolidFillColorDefault` 的 `#454545`）。高对比度预览下轨道与刻度为窗口白、强调填充为 Highlight 黄，圆盘为 ButtonFace 黑并配窗口文字色描边，内点为黄，禁用轨道为 GrayText。
- **交互**。按轨道任意位置直接跳值并立即回调一次 `Change`；按住滑块拖动时每步回调 `Change`、松手回调一次 `ChangeEnd`（样张读数 `Slider1 value=… changes=… commits=…` 中 changes 远多于 commits）；`Slider2`（500～1000、步长 10）在 0%、1/3、100% 处分别读到 500、670、1000，最大值可达；`Slider3`（每 20 一格、`SnapsTo=StepValues`）在 50% 处落到 50；垂直 `Slider4`（−50～50）在底部、中部、顶部依次读到 −50、0、50，即最小值在底部。禁用滑块点击后保持 40。键盘焦点停在滑块上后，Right → 26、Left → 25（步长 1）、PageUp → 35（范围十分之一）、Home → 0、End → 100，UIA `focused` 同时成立。
- **刻度与指针态**。外侧刻度上下两排、每 20 一格，`TickPlacement` 为 TopLeft 时只有上排（下排为画布色）、BottomRight 时只有下排、Inline 时刻度落在轨道行并使用 `ControlFillColorInputActive` 的浅色白、None 时两侧都没有刻度。悬停时内点由 12 DIP 放大到 14 DIP（测得直径 14），离开后回到 12。
- **数值气泡**。对照 `SetDefaultThumbToolTip`、`DefaultDisambiguationUIConverter` 与 `UpdateThumbToolTipVisibility`：按住水平滑块时，滑块正上方 20 DIP（`DEFAULT_MOUSE_OFFSET`）出现白底圆角气泡并显示当前值，拖动到新值后气泡跟随滑块并换成 `75`，松手后淡出消失；垂直探针当时只在行程中点检查左侧 20 DIP 处的数字，未检测到中点两侧的位置反向；修复后的复验见下文。键盘调整后同样显示，焦点移到下一个滑块时收起。气泡按 `StepFrequency` 的小数位格式化，样式取 `ControlSolidFillColorDefault` + `ControlElevationBorderBrush` 与 15 DIP 文本，阴影按 `ElevationHelper.cpp` 的 `s_elevationBaseDepth` = 32 交给 `theme_shadow`（Y 9 / 模糊 12 / 扩散 −2 / 14% 黑）；键盘调整后气泡与滑块的距离改为 12 DIP（`DEFAULT_KEYBOARD_OFFSET`）。截图：[水平气泡](../target/probe/slider/tooltip.png) · [拖动中](../target/probe/slider/tooltip-drag.png) · [垂直气泡](../target/probe/slider/tooltip-vertical.png)。
- **WinUI Gallery 示例的对照**。按用户要求展示 WinUI Gallery 的四例，本轮放在[独立样张](../showcase/src/bin/slider.rs)里：样张复刻 “A simple Slider.”、“A Slider with a range and steps.”、“A Slider with tick marks.”（带 Snaps to: StepValues／Ticks 单选）与 “A vertical Slider.”，每例下方是官方样式的 `Output SliderN.Value = …`；宽度 200／200／290／100 DIP 按官方声明，通过外层定宽容器实现（组件本身横向填满父容器，等价 WinUI 的 `HorizontalAlignment="Stretch"`）。截图：[四个示例](../target/probe/slider/light.png) · [刻度与垂直示例](../target/probe/slider/light-bottom.png)。
- **静态验证**。`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`（零警告）、`cargo test --workspace --locked`（库 68 项）、`RUSTDOCFLAGS=-D warnings cargo doc -p fluent-nsh --no-deps --locked` 与 `cargo build --workspace --bins --locked` 通过。workspace 版 `cargo doc` 本轮在本机会停在 `fluent-nsh-showcase` 的 rustdoc（无子进程输出、超过十分钟），库 crate 的文档在 `-D warnings` 下是干净的。本轮未重跑离线依赖审核。
- **未验证与已知偏差**。数值气泡画在控件内部而非 WinUI 的独立 `ToolTip` 弹窗，靠近窗口边缘时可能被裁剪，也不进无障碍树（数值仍由 `Adjustable` 的 value 暴露）；未实现 `IsDirectionReversed` 与对数刻度；垂直滑块的轨道在容器内水平居中，而 WinUI 模板是固定列 `14 / Auto / 14` 靠左；未用实物触屏、RTL、macOS 或真实系统高对比度复验。

**审核修复复验（`8b8d0fa` 加未提交改动）**。Windows 11 x64 26200、NSH 0.7.2、150% DPI。重新构建独立样张 `cargo build -p fluent-nsh-showcase --bin slider --locked`，运行 [原生探针](../scripts/windows/smoke_slider_specimen.py) `--out target/probe/slider-fix`，浅色、深色、高对比度预览与独立生命周期用例均通过。前三轮分别从轨道本身取样，而非从同色圆点取样，并检查外侧刻度的端点与滑块中心行程对齐。浅色轮实时修改四个数值选项并反转端点，核对指针使用 `StepFrequency`、键盘使用独立步进、`Ticks` 模式按刻度前进；松手没有末次 Move 或末次 Move 坐标过期时，最终值仍来自释放位置。回归覆盖拖动中禁用后无后续变更或提交、提交回调卸载后进程无 panic。垂直气泡分别在 −30 和 30 取样，验证与滑块同向移动。[独立样张](../target/probe/slider-fix/light.png) · [垂直气泡 −30](../target/probe/slider-fix/tooltip-vertical.png) · [垂直气泡 30](../target/probe/slider-fix/tooltip-vertical-drag.png)。

`cargo fmt --all --check`、`cargo test -p fluent-nsh --lib --locked`（71 通过，其中 Slider 13 项）及 `cargo clippy -p fluent-nsh -p fluent-nsh-showcase --all-targets --locked -- -D warnings` 通过。未运行独立的减少动效或其它 DPI 探针。此处的四轮是三种外观加生命周期，不是四种外观。

### 2026-12-07 AutoSuggestBox

基准 `0f6f71b` 加未提交改动，Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。对照 [WinUI AutoSuggestBox 主题](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/AutoSuggestBox/AutoSuggestBox_themeresources.xaml) 与 [WinUI Gallery 的 AutoSuggestBox 页](https://github.com/microsoft/WinUI-Gallery/blob/main/WinUIGallery/Samples/AutoSuggestBox/AutoSuggestBoxPage.xaml)。新增 [`fluent_auto_suggest_box`](../src/controls/auto_suggest_box.rs)，文档落在 [AutoSuggestBox](controls/auto-suggest-box.md)，独立样张 `showcase/src/bin/auto_suggest_box.rs`（720 × 900），探针 [smoke_auto_suggest_box_specimen.py](../scripts/windows/smoke_auto_suggest_box_specimen.py)。

- **几何**。字段为 300 × 32 DIP（`TextControlThemeMinHeight`），圆角 4 DIP，默认四边 1 DIP 描边、底边取深色；聚焦时底边改为 2 DIP 强调色，其余三边与圆角不变，不画外圈。左右内缩 10 DIP；右侧查询与清除按钮各占 32 DIP 列，查询按钮 32 × 28、距右 4 DIP。弹层与字段同宽、紧贴字段下方（0 DIP），打开时字段底角与弹层顶角切平形成连体，底部圆角 8 DIP、1 DIP 描边、纵向内边距 2 DIP，列表最大高 374 DIP；行为 32 DIP（带说明 44 DIP），左右内边距 12 DIP，选中条 3 × 16 DIP。
- **交互**。UIA 里两个输入框是 `ControlType.Edit`，名称取无障碍标签（`Type a cat breed` / `Type a control name`）；查询按钮名称 `Submit query`，有文字时出现 `Clear text`。在基础框输入 `bri`，弹层出现 `British Longhair`、`British Shorthair` 两个 `ControlType.MenuItem`；按 Down 后字段写入 `British Longhair`、该行显示强调色选中条，右侧输出文字同步；按 Enter 关闭弹层并保留该值。搜索框输入 `butt` 只剩 `Button`，按 Esc 关闭弹层且文本保留，再按 Enter 提交查询，详情面板显示 `Button` 与 `A control that responds to user input.`；独立一轮里输入 `chec` 后调用查询按钮的 UIA `Invoke`，同样提交并显示 `CheckBox` 详情。
- **键盘**。原生单行编辑框会吞掉 Up/Down 用于移动插入符，因此导航通过窗口级 `on_key_with("down"/"up")` 绑定实现（与 NSH ComboBox 相同做法），只在控件聚焦或弹层打开时注册；`Enter`/`Escape` 仍由输入框的按键回调处理。Down 首次选中第一项，Up 从末尾回绕；禁用的“No results found”行不参与高亮和选择。
- **颜色**。浅色默认字段用 `ControlFillColorDefault`（`control_fill`），顶／左右 `ControlStrokeColorDefault`（`CONTROL_EDGE`），底边 `ControlStrongStrokeColorDefault`（`CONTROL_EDGE_STRONG`）；聚焦填充改为 `surface`，仅底边换成 `focus` 的 2 DIP 下划线，三边保持默认色。弹层 `AutoSuggestBoxSuggestionsListBackground`（此处用 `surface` 近似 Acrylic）与 `AutoSuggestBoxSuggestionsListBorderBrush`；行悬停/高亮 `SubtleFillColorSecondary`，选中条取强调色；说明文字 `TextFillColorSecondary`。深色与高对比度走同一 `Palette`，但本轮未做像素对照。
- **样式修正（2026-12-07 追加）**。初版把聚焦画成四边强调色加外圈焦点环，和 WinUI 不符。核对本机 `Microsoft.WindowsAppSDK.WinUI 1.8.260224000` 的 `Themes/generic.xaml`：`TextControlBorderThemeThickness=1`、`TextControlBorderThemeThicknessFocused=1,1,1,2`（高对比度 `2`）、`TextControlThemePadding=10,5,6,6`，聚焦只抬高底边并把描边换成 `TextControlBorderBrushFocused`，没有外圈。已改为默认四边 1 DIP（底边 `CONTROL_EDGE_STRONG`）、聚焦底边 2 DIP `focus`，删除焦点环，左内缩改为 10 DIP。
- **连体修正（2026-12-07 追加）**。WinUI 的 `DefaultAutoSuggestBoxStyle` 给控件设 `primitives:AutoSuggestBoxHelper.KeepInteriorCornersSquare="true"`；`AutoSuggestBox_Partial.cpp` 的 `UpdateSuggestionListPosition` 把 `Popup` 对齐到 TextBox 的 `ContentElement` 底边，列表因此紧贴字段、没有间距。已把弹层锚点从输入框内容改为字段外框、偏移 4 DIP 改为 0，并在打开时把字段底角与列表顶角切成直角；关闭后恢复 4/8 DIP。更新后的 [展开截图](../target/probe/auto-suggest/basic-open.png) 中字段下划线直接接列表，不再有 4 DIP 空隙。
- **滚动跟随（2026-12-07 追加）**。连续按 Down 越过可视区域后，旧实现只移动高亮、不滚动列表。现在每行持有 `ElementRef`，导航时调用 `reveal(RevealOptions::vertical(Nearest))`，当前项保持可见；使用 `Nearest` 而不是 `start`，避免每次按键都把列表跳回顶部。输入 `e` 产生 24 条建议后连按 15 次 Down，`Cornish Rex` 高亮停在列表底边且可见（[截图](../target/probe/auto-suggest/scrolled.png)）。
- **选中条动画（2026-12-07 追加）**。WinUI 的左选中条由 `ListViewItemPresenter` 在合成层做 grow/shrink，`Themes/generic.xaml` 只给出 `ListViewItemSelectionIndicatorCornerRadius=1.5` 与 `AccentFillColorDefaultBrush`，时长/缓动不公开。本实现让选中条常驻并以 `scale` 0/1 切换，配 `transition_transform().duration(167ms).ease_bezier(0,0,0,1)`（`ControlFastAnimationDuration` + `ControlFastOutSlowInKeySpline`）；旧条缩回、新条长出，按住 Down/Up 时每一步都会看到收缩。减少动效时时长为 0。按下后 40 ms 的截图（[mid.png](../target/probe/auto-suggest-anim/mid.png)）里选中条约为半高，400 ms 后恢复 16 DIP。
- **按住行的收缩（2026-12-07 追加）**。对齐 ComboBox 的按压参数：`ComboBoxItemPillMinScale=0.625`、`ComboBoxItemScaleAnimationDuration=167ms`，只做 `scale_y`，宽度仍为 3 DIP。行的 `on_press_down` 把 `pressed_row` 置为该行文本，已高亮行的 Pill 在 167 ms 内缩到 0.625（16 DIP → 10 DIP）；`on_press_up` 清空，弹层随选择关闭。探针按在已高亮的 “British Longhair” 行上 360 ms 时，Pill 的蓝色像素高度为 13 px，未按时为 21 px（两者比值 0.62）。临时脚本 `target/probe/auto-suggest/presshold.py`。
- **通过：Windows 探针**。`cargo build -p fluent-nsh-showcase --bin auto_suggest_box --locked` 后运行 `python scripts/windows/smoke_auto_suggest_box_specimen.py --out target/probe/auto-suggest`，两轮分别断言基础过滤/Down/Enter/Esc 与查询按钮提交，并保存 `light.png`、`focused.png`、`basic-open.png`、`basic-active.png`、`basic-chosen.png`、`search-details.png`、`query-button.png`；两轮 stderr 均为空。
- **通过：静态验证**。`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test -p fluent-nsh --lib --locked`（60 项）、`cargo test --workspace --locked`、`cargo build --workspace --bins --locked` 与 `cargo doc --workspace --no-deps --locked`。工作区 Rustdoc 与二进制构建在键盘改动前通过，键盘改动后复跑格式、Clippy 与库测试。
- **未验证 / 边界**。未复验深色、高对比度、减少动效、其它 DPI、实物触屏与 macOS。弹层为固定宽度并跟随字段，不按窗口剩余空间收缩；未实现 Alt+Down、Home/End/PageUp/PageDown、`MaxSuggestions` 等 WinUI 属性；筛选与“无结果”行由调用方提供；输入法组合期间的按键行为未单独验收。

#### AutoSuggestBox 审核修复

基准 `c272720` 加工作区未提交改动，Windows x64 10.0.26200、150% DPI、NSH 0.7.2、rustc 1.98.0。基准在输入 `butt` 后点击 `Button` 只回写文本，焦点切到第二个字段后第一个列表仍留在屏幕上。

- 通过扩展后的 [Windows 探针](../scripts/windows/smoke_auto_suggest_box_specimen.py)，四组均完成且 stderr 为空。用 `cargo build -p fluent-nsh-showcase --bin auto_suggest_box --locked` 构建，再运行 `python scripts/windows/smoke_auto_suggest_box_specimen.py --out target/probe/auto-suggest-fixed`。
- 点击 `Button` 后回写文本、收起列表并显示详情（[点击截图](../target/probe/auto-suggest-fixed/search-click.png)）。用 UI Automation 把焦点从基础框移到搜索框后，旧列表收起，Down 保留基础框的 `bri`。
- 用样张的 `--verify-suggestion-updates` 模式在焦点保持期间修改建议。`Alpha` 重排后仍以 `chosen` 提交，移除后则以当前文字提交。同名 `Beta` 能随数据更新说明、图标和启用状态（[更新截图](../target/probe/auto-suggest-fixed/suggestion-updated.png)）。禁用控件时列表收起，输入框和查询按钮均暴露禁用状态。
- Windows 原生输入框先收到失焦，再派发建议行的按下事件。修复后保留进行中的按压，松手才提交。复测已高亮行的选中条，蓝色像素高度由 21 px 缩到 15 px（约 60 ms）和 13 px（约 360 ms），松开后列表关闭。连续按 15 次 Down 后，列表滚动并保持 `Cornish Rex` 高亮可见（[滚动截图](../target/probe/auto-suggest-fixed/scroll-follow.png)）。
- `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked` 和 `cargo build --workspace --bins --locked` 通过。工作区 Rustdoc 未通过。本机 Cargo 的文档命令卡住，改用 Rust 1.98.0 工具链和独立目标目录后，Rustdoc 报 `E0514`，无法读取依赖元数据。
- `cargo deny --locked check` 的 bans、licenses 和 sources 通过。advisories 因基准锁定的 `serde_json 1.0.154` 未通过，见 [RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649) 和 [RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650)。

#### AutoSuggestBox 内嵌按钮的悬停留白

基准 `c272720` 加此前的审核修复，Windows x64 10.0.26200、150% DPI、浅色主题。基准通过新探针复现清空按钮的悬停底色伸出预期内沿。WinUI 在清空按钮的 `ButtonLayoutGrid` 上用 `AutoSuggestBoxDeleteButtonMargin=0,4`，在查询按钮的 `ContentPresenter` 上用 `AutoSuggestBoxInnerButtonMargin=1,3`。本实现将悬停和按压底色画在相应的内层圆角区域。参见 [WinUI AutoSuggestBox 模板](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/AutoSuggestBox/AutoSuggestBox_themeresources.xaml)。

- 同一 [Windows 探针](../scripts/windows/smoke_auto_suggest_box_specimen.py) 使用 `--out target/probe/auto-suggest-hover` 通过。探针对照悬停前后的截图，确认两种输入框的清空按钮与搜索框的查询按钮均有四边留白，并复验清空点击和查询提交。[基础清空按钮](../target/probe/auto-suggest-hover/clear-hover.png)、[搜索清空按钮](../target/probe/auto-suggest-hover/search-clear-hover.png)、[查询按钮](../target/probe/auto-suggest-hover/query-hover.png)。
- 工作区格式、Clippy、测试和二进制构建通过。Rustdoc 此次仍超时。依赖审计仍报上述基准告警。

<a id="A1"></a>

## 2026-12-12 · Windows 探针通信和进程清理

基准 `3fa30f5bd0b85eee8c04bb7f4b3b660c30f0eed9` 加未提交的 Python 探针、测试、Windows CI 和文档修改。Windows 11 x64 10.0.26300，150% DPI，Python 3.14.7，Pillow 13.0.0，rustc 1.98.0，NSH 0.9.0，默认字体和 Windows 渲染器。证据目录为本地 `target/a1-1212/`。未改 Rust 组件或公开 API。

基准助手替身只输出半行，50 ms 的外层预算未能结束读取。独立计时器在约 808 ms 后杀掉助手，旧客户端误报 JSON 解析失败。新[通信实现](../scripts/windows/smoke_session.py)限制读写等待，嵌套检查共享截止时间。对相同预算的半行测试，三次均报 `TimeoutError`，含调度和回收分别用时 66.0、67.8 和 62.8 ms，见 `deadline.log`。超时后不再复用管道。同步的窗口截图和自定义检查本身仍可能阻塞，不能将命令超时当作整套脚本的硬时限。

| 命令或场景 | 结果与证据 |
| --- | --- |
| `python -W error -m unittest discover -s scripts/windows -p test_smoke_session.py -v` | 当时的 10 项通过，见 `unit-final.log`。含写满管道、迟到、半行、EOF、协议异常、线程启动失败、旧句柄。两个试点各用真实子进程覆盖正常、查窗失败、助手启动失败、探针构造失败、断言、关闭异常及同时失败。 |
| `cargo build --locked -p fluent-nsh-showcase --bins` | 通过，见 `build.log`。本次只使用工作区 `target/debug` 下的独立样张。 |
| 逐个使用 [specimen](../scripts/windows/smoke_windows.py) 启动 13 个独立样张，AutoSuggestBox 使用默认参数，其余传 `--light`，保存 UIA 与原尺寸截图并检查退出码 | 13 个均通过，见 `final-lifecycle.log` 和 `final/`。应用、助手全部正常退出。结束后未发现残留的 `read_uia.ps1` 助手。 |
| `python scripts/windows/smoke_<name>_specimen.py --out <目录>` | `button`、`auto_suggest_box`、`toggle_button`、`toggle_switch` 的默认场景和 `slider --case lifecycle` 通过，见 `recheck/`。`radio_button` 的默认场景通过，见 `radio-final.log` 和 `radio-final/`。 |

**失败对照。** 旧版和初版 AutoSuggestBox 探针仅投递悬停消息时均未看到填充。改用系统指针并在退出时恢复位置，保留三处填充和四边留白断言。中途桌面拒绝 `SetCursorPos` 或前台激活，`native/` 该轮失败，桌面恢复后复测。RadioButton 的 UIA 预览起点为 y=510，实际金色像素从 y=511 开始，上下边框各 15 px。旧扫描从一个背景像素得到 0 px，现分别断言外沿位置与连续厚度，二者容差均为 1 px。见 `final/radio_button.png` 和 `recheck/radio_button_specimen.log`。

**未验证。** 未跑其他样张的全套交互、触屏、其他缩放、macOS 或远端 CI。其余交互仍由各组件探针负责。

<a id="A2"></a>

## 2026-12-12 · 三个独立交互样张

基准 `3fa30f5bd0b85eee8c04bb7f4b3b660c30f0eed9` 加本地未提交变更，Windows 11 x64 26300，150% DPI，系统默认字体及 Windows 渲染器，rustc 1.98.0，Python 3.14.7、Pillow 13。A2 未改库 API。运行 `python scripts/windows/smoke_<name>_specimen.py --out target/a2/final/<name>`，三项均通过。默认由 [CLI](../scripts/windows/specimen_cli.py) 执行 `cargo build --locked -p fluent-nsh-showcase --bin <name> --message-format=json-render-diagnostics`，逐目录保存 `artifact.json` 和 UIA 快照。另用 `--exe target/debug/<name>.exe --reduced-motion` 验证弹窗和轮播，输出到 `<name>-reduced`。外部产物的工作区 HEAD 不证明构建来源。

- [dialog](../showcase/src/bin/dialog.rs)：确认 Edit draft 能操作、弹出后从 UIA 消失、关闭后恢复。库负责 Cancel 初焦、Tab 循环所在的模态容器、Esc、取消、确认和回焦请求；实测三种退出均回到触发器。调用方隐藏背景并提供 Polite 状态，托管 UIA 不支持读取 LiveSetting，只验证状态名称，不证明实际语音。过滤掉起始树中的 Edit draft 后按预期报 `Missing background button before opening`。未覆盖触发器卸载与禁用。
- [text_input](../showcase/src/bin/text_input.rs)：选中 A😀Z（UTF-16 范围 0..4），样张用 F2 切换，库恢复焦点与选区；遮罩下替换、UIA 不暴露值、提交一次并核对内容。提交可能失焦，重新点击后才用 F2。
- [carousel](../showcase/src/bin/carousel.rs)：点击轨道后组实际获得焦点，方向键循环、动画中途反向、减少动效、按钮与页码通过。`last.json` 显示 `focused=true` 但 `focusable=false`，UIA SetFocus 失败；这是仍待排查的无障碍限制。组名变化不等于主动播报。

`cargo fmt --all --check`、工作区全目标 Clippy（拒绝警告）、核心库 73 项单测通过。未验证其他缩放、实际讲述人、IME、macOS 或远端 CI。

<a id="A4"></a>

## 2026-12-12 · Slider 偏移刻度与端点

基准 `3fa30f5bd0b85eee8c04bb7f4b3b660c30f0eed9` 加本地未提交修改。环境同 A2：Windows 11 x64 26300、150% DPI、默认字体和 Windows 渲染器、rustc 1.98.0、NSH 0.9.0。改动涉及 [Slider 取值](../src/controls/slider.rs)、[独立样张](../showcase/src/bin/slider.rs)、[交互探针](../scripts/windows/smoke_slider_specimen.py) 和 [UIA 读数](../scripts/windows/read_uia.ps1)，未改公开签名。行为兼容性见 [Slider 规范](controls/slider.md#交互)。本地证据在 `target/a4/`。

- **失败对照**：新测试 `offset_ticks_round_trip_through_the_track` 先经薄封装调用旧的 `effective_step` 和 `closest_step`，实际 `[10.0, 10.0]`，预期 `[13.0, 7.0]`（`before.log`）。改用最小值基点后通过。另测反序、小数、无效频率、短尾端、页键和 `StepValues` 兼容。微软文档只规定模式与间隔；上游源码下载连接中断，未做 Windows App SDK 实例对拍。
- **原生验收**：`cargo build --workspace --bins --locked` 后运行 `python scripts/windows/smoke_slider_specimen.py --out target/a4/full`，浅色、深色、高对比度预览、生命周期、偏移刻度均通过。首次几何检查把标题行固定为 20 DIP，预期 84 px、实际 81 px。改按同字号输出行实测的 27 px 加 4 DIP 间距和 32 DIP 轨道验证，保留 2 px 容差。
- **刻度证据**：`full/Horizontal ticks-clicked.json` 和 `full/Vertical ticks-clicked.json` 的 RangeValue 分别为 `3..26 → 13` 和 `−3..17 → 7`，对应 PNG 校验滑块和外侧刻度。检查拖动中变更、松手一次提交、方向键、Home/End、翻页、`26 → 23`，以及调用方拒绝后恢复、WM_CAPTURECHANGED 取消不提交和中途禁用。`full/ticks-end.json` 中拒绝样张回到 3，三次提案两次提交。只读 UIA RangeValue，未直接调用辅助技术增减动作，未验证触屏、其他 DPI、macOS 或讲述人。
- **工程检查**：格式、全目标 Clippy、工作区测试（含核心库 77 项）、样张构建、Python 会话回归 9 项通过。文档包装进程未返回，直接复用本地目录又报 E0514；改用 `rustup which` 定位同版 Cargo、rustc 和 rustdoc，清空本进程 `RUSTC_WRAPPER`，`cargo doc --workspace --no-deps --locked --offline --target-dir target/a4/docs` 通过（`doc.log`）。`cargo deny --offline --locked check` 通过，公告库 `9af89d8`（2026-12-11），仍有重复版本、pin-project-lite 和 serde 系列撤回版本及两条未命中例外警告；未在线刷新。

<a id="B1"></a>
## B1 · 下拉入口与受控选择

Windows 11 x64，150% DPI，NSH 0.9.0。`cargo build --locked -p fluent-nsh-showcase --bin combo_box --bin auto_suggest_box` 后依次运行以下探针，测试期间保持窗口无遮挡，不操作键鼠。

- `python scripts/windows/smoke_combo_box_specimen.py --out target/b1/select-all2`：空列表、无值、分组、R 定位、拒绝 Green、动态禁用、选中行松手、短窗口滚动与重开、浅深色、高对比度预览和减少动效通过。PrintWindow 只抓到宿主，改采桌面合成后的客户区；150% 下上沿实测 y=193，UIA 推算 194，向上多查一个物理像素。独立弹层可超出宿主，短窗口按 UIA List 边界验证末行完整可见和实际可选。
- `python scripts/windows/smoke_auto_suggest_box_specimen.py --out target/b1/suggest-final`：既有建议、自由输入、指针及列表更新回归通过。期间搜索曾出现额外全角标点，建议框方向键等待也曾超时，独立复跑通过，未放宽断言。未验证真实 IME、粘贴、异步延迟结果、其他 DPI 或 macOS；不承诺异步请求排序。
- 格式、全目标 Clippy、77 项库测试、1 个文档示例及工作区 Rustdoc 断链检查通过。开关保留两种入口：`fluent_switch` 是静态行内标签，返回 `impl IntoElement`；`fluent_toggle_switch` 是响应式可选标题、状态文案与拖动预览，返回 `nsh_base::ToggleElement`，未替换旧调用。

<a id="B2"></a>

## 2026-12-19 · B2 轮播与弹窗的标准按钮、重开和回焦

基准 `3fa30f5bd0b85eee8c04bb7f4b3b660c30f0eed9` 加本地工作树变更，Windows 11 x64 26300、150% DPI、默认字体、NSH 0.9.0 Windows 渲染器、rustc 1.98.0、Python 3.14.7。公开签名不变。改动限于 [Carousel](../src/carousel.rs)、[Dialog](../src/dialog.rs) 的四个按钮及打开焦点，移除根模块私有按钮；不改导航标题栏、建议框辅助按钮或菜单。按钮状态与几何见 [Button](controls/button.md)。

`cargo build --locked --offline -p fluent-nsh-showcase --bin carousel --bin dialog` 后，在仓库根目录依次运行以下探针。每条分别使用默认浅色、`--dark`、`--high-contrast-preview`、`--reduced-motion`，将 `<mode>` 换成对应目录名。保留各样张的产物路径与摘要、UIA JSON、截图和进程日志。

```text
python scripts/windows/smoke_carousel_specimen.py --exe target/debug/carousel.exe --out target/b2/release/carousel/<mode>
python scripts/windows/smoke_dialog_specimen.py --exe target/debug/dialog.exe --out target/b2/release/dialog/<mode>
```

| 项目 | 结果与边界 |
| --- | --- |
| [轮播探针](../scripts/windows/smoke_carousel_specimen.py) | 4 种页数 × 4 模式通过。0、1 页无按钮和计数；2、3 页核对方向键首尾循环、点击、UIA Invoke、Enter 和 Space 每次切一页、焦点与预览隔离。浅色检查轨道像素、回绕和中途反向；减少动效检查直接跳转。组获得焦点仍可能报告 `IsKeyboardFocusable=false`。 |
| [弹窗探针](../scripts/windows/smoke_dialog_specimen.py) | 7 个场景 × 4 模式通过。Cancel 初焦、Tab 循环、Escape、取消、遮罩、UIA 确认、双击只提交一次、Enter 确认；调用方隐藏背景语义，点遮罩不触发背景操作。浅色完整动效截取主按钮退出灰态 `dialog/light/standard/exit.png`。 |
| 重开反例 | 在确认关闭后的下一次 `after_answer` 重开，旧实现未重新挂载，10 次 UIA 采样焦点均留在 Publish。改为每次打开都请求 Cancel 初焦后，`--case reopen` 通过，最终退出只触发一次回焦通知。 |
| 回焦与改焦 | `on_focus_return` 表示已尝试，不是成功信号。分别检查通知计数、触发器 `on_focus_in` 和 UIA 最终焦点。正常关闭回到触发器；隐藏、禁用、卸载均为 1 次请求、0 次返回。在 `on_confirm` 内请求 Edit draft，最终仍回触发器；改在回焦通知内请求则最终到 Edit draft，期间触发器可能短暂获焦。 |
| 视觉 | 从 14 DIP 半粗体改为标准 14 DIP 常规字重，键盘焦点改用外环。150% 下按钮高仍为 48 px；Previous / Next 宽 122 / 86 → 116 / 80 px，Cancel / Publish 宽 102 / 109 → 97 / 103 px。轮播和弹窗间距仍为 12、8 DIP。工作树对照图 `target/b2/buttons-matched.png`。 |

运行记录：旧探针只等焦点就读状态，曾读到上一帧的状态；现在一次轮询同时核对关闭通知和实际焦点。并行构建期间一次高对比度预览在首个 UIA `tree` 超时；隔离复验中还遇到一次重开前的第三次 Tab 等待超时，具体原因未确定。标准场景保留完整 Tab 循环，特殊场景在首次聚焦 Publish 后直接确认，失败时保存最近的控件树。双页反向前曾漏采中间帧，现按原尺寸连续取帧，保留双卡同屏断言及 2 秒上限。

最终串行复验工作树 44 个窗口通过。另导出本批暂存代码，独立构建两样张并用暂存探针复验浅色 11 个窗口通过。最终日志在 `target/b2/release-*.log`，产物元数据和截图在 `target/b2/release/<组件>/<模式>/`，其中 `isolated` 为隔离复验。上述失败日志分别为 `target/b2/dialog-high-contrast-preview.log`、`target/b2/selected-dialog.log`、`target/b2/checkpoint-carousel.log`。

工作树 `cargo fmt --all --check`、全目标 Clippy `-D warnings`、工作区测试（77 项库、1 项样张、1 项文档）、二进制构建、隔离目录 Rustdoc 断链检查和 9 项 Python 会话测试通过。`cargo deny --offline --locked check` 通过；本地公告库 `9af89d8`（2026-12-11），重复依赖、未命中例外和 `pin-project-lite`、`serde`、`serde_core`、`serde_derive` 撤回警告仍在，未联网复核。本批未验证 macOS、其他 DPI、真实系统高对比度切换或讲述人语音。

<a id="combo-popup-bounds"></a>

## 2026-12-19 · ComboBox 展开后闪动

基准 `92ebadd` 加当前未提交工作树，Windows 11 x64 26300、150% DPI、默认字体、NSH 0.9.0 Windows 渲染器、rustc 1.98.0、Python 3.14.7。使用独立样张，未构建或运行 Gallery。报告没有指定主题和缩放。

- **复现**：在 Blue 已选中时点击 Colors 展开。在一次桌面连拍中，275 ms 正常，294 ms 菜单向左、向上各错位 37 px，311 ms 恢复。时间为点击后的采样起点，不是精确呈现时间。旧程序在[新增检查](../scripts/windows/smoke_combo_box_specimen.py)中报 `Popup jumped during reveal`：同一 HWND 的屏幕矩形由 `(45, 290, 385, 561)` 变为 `(8, 253, 422, 599)`。最终行坐标正确，只检查静止画面无法发现这次跳动。
- **原因与修复**：[展开裁剪](../src/controls/combo_box.rs)阶段原本不设阴影，淡入时 NSH Windows 才把阴影算入绘制范围，导致重新定位和扩容。现从首帧使用[最终阴影几何](../src/theme.rs)，Windows 的 32 DIP 深度阴影保留最小非零 alpha，避免量化成零。高对比度仍无阴影。AutoSuggestBox、共享菜单与 Slider 提示使用固定阴影，不经过这次零透明度交接。公开 API、示例入口、动画时长未变，两个 README 无需修改。
- **复验**：`cargo build --locked -p fluent-nsh-showcase --bin combo_box`，`python scripts/windows/smoke_combo_box_specimen.py --out target/combo-flash/verified`。7 个窗口通过，含浅色弹窗边界与阴影出现、深色、高对比度预览、减少动效、短窗口滚动和受控边界。浅色 Colors 从首次可见即为 `(8, 253, 422, 599)`。另对浅色和深色的 Colors、Font、Font Size 分别点击与按 Down 各两次，每次采样 630 ms，24 次均未见边界变化。工作区证据：`target/combo-flash/comparison.png`、`target/combo-flash/repeat.log`、`target/combo-flash/verified/`。未验证 macOS、其他 DPI 或系统高对比度切换。
- **工作区检查**：格式、全目标 Clippy `-D warnings`、测试（库 78、样张 1、文档 1）、二进制构建通过。定制 Cargo 的文档任务无进展且忽略 `--target-dir`，已停止；单换 Cargo 遇到依赖元数据不兼容 `E0514`。统一使用 rustup 的 1.98.0 Cargo、rustc、rustdoc，在独立目录运行 `cargo doc --offline --locked --workspace --no-deps --target-dir target/combo-flash/official` 并拒绝断链，通过。离线 `cargo deny` 通过，公告库 `9af89d8`（2026-12-11），重复依赖、未命中例外和上述撤回警告仍在，未联网复核。日志位于 `target/combo-flash/`。

<a id="C1a"></a>

## 2026-12-20 · C1a 控件内部共享规则

基准 `1aacb79` 加既有工作树和本次未提交的控件、探针、文档差异。Windows 11 x64 26300、150% DPI、Segoe UI、NSH 0.9.0 Windows 渲染器、rustc 1.98.0、Python 3.14.7。测试对象为 `target/debug/` 的独立 Showcase，未构建或运行 Gallery。以下日志路径相对 `target/c1a/`。

- **兼容性**：[焦点和按键辅助函数](../src/controls/interaction.rs)与工作树拆分前的三个函数体逐字一致。Toggle 保留焦点作用域快捷键，链接与分裂按钮保留按键捕获、失焦取消和松键提交。两种列表改从[同一私有模块](../src/controls/selection_pill.rs)取值，不合并选中、高亮或关闭逻辑。对比前后 Rustdoc 的 `controls` 下 41 项声明（含 29 个函数）一致；重导出、资源路径和调用方不变，无需改中英文 README。
- **回归对照**：两项新单测通过。在隔离副本中把焦点环偏移从 2 改成 1 DIP，并移除带 Shift 的捕获组合，两项测试均按预期失败（`focused.log`、`mutation.log`）。
- **首次桌面检查**：13 组中 4 组失败（`windows.log`）。用拆分前源码构建对照样张，前后都复现了三项探针问题（`evidence.log`）：链接取色未声明 `GetPixel` 的指针宽度，改用 `HDC` 并拒绝无效像素；分裂按钮禁用时 Expand/Collapse 返回 `ElementNotEnabledException`（`0x80040200`），现在按异常类型标记，空错误不再算通过；复选框高对比度混合横线的中行是黄色，上一行是黑色，改采中行，未放宽色差。单选组松手后偶发未选中 Option 2，对照时两版均未再现；现在移开指针前等到 UIA 确认选中，移开后复查，保留按住不提交断言。
- **工程检查**：按[工作区矩阵](code-standards.md#验证矩阵)执行格式、全目标 Clippy、工作区测试（库 80、样张 1、文档 1）、二进制构建和依赖审计，另跑全目标 `cargo check`。均通过。Cargo 使用锁文件与离线模式；Rustdoc 用 rustup 同版工具、独立目录 `target/c1a/rustdoc` 和 `-D rustdoc::broken_intra_doc_links` 通过。离线公告库 `9af89d8`（2026-12-11），仍有重复依赖、未命中例外与 `pin-project-lite`、`serde`、`serde_core`、`serde_derive` 撤回警告，未联网复核。
- **最终复验**：`python -m unittest discover -s scripts/windows -p 'test_*.py'` 9 项通过。串行运行 `python scripts/windows/smoke_<名称>.py --out target/c1a/final/<名称>`，名称和退出码见 `final/windows.log`。Button、RepeatButton、ToggleButton、ToggleSwitch、Hyperlink、DropDownButton、SplitButton、ToggleSplitButton、CheckBox、RadioButton、Slider、ComboBox、AutoSuggestBox 共 13 组全部通过。按各探针覆盖浅色、深色、高对比度预览及减少动效，并非每组都跑了四种模式。
- **补充抽查**：单选组同窗连续 5 次从 Option 1 按住再松开 Option 2，移开指针前后均选中 Option 2（`release.log`）。浅色建议框输入 `bri`，按 Down 高亮 British Longhair，再按住该行；按 150% 缩放采样指示条中心列，连续四次稳定的强调色像素由 24 行缩到 14 行，中心保持在行内 25 px，符合 16 → 10 DIP 的目标（允许 1.5 px 光栅误差），松手后列表关闭并保留文字（`pill-stable.log`）。ComboBox 的常规探针另验拖出恢复、重新展开和弹窗边界。
- **边界**：未测 macOS、其他 DPI、真实系统高对比度切换、触屏、IME 或讲述人语音。未迁移控件入口或菜单状态；私有模块及其导入可与探针修正分开撤回。

<a id="C1b"></a>

## 2026-12-20 · C1b 链接、行内开关、复选框和单选组

基准 `5c890f7`。Windows 11 x64 26300、150% DPI、Segoe UI、NSH 0.9.0 Windows 渲染器、rustc 1.98.0、Python 3.14.7。工作树含此前未提交的独立样张、探针及其他组件改动，另导出仅含本次源码的暂存副本验证。日志路径相对 `target/c1b/`。未构建或启动 Gallery。

- **调用方**：[原入口](../src/controls.rs)重导出八个函数和 `RadioOption`，`CheckboxState` 沿用原路径。对照 C1a 和 C1b 的 Rustdoc，`controls` 下 41 项公开声明（含 29 个函数）完全相同。对工作树和暂存副本分别核对迁移前后函数体，除内部路径和可见性外一致。无资源路径或宏迁移；公开用法未变，无需修改双语 README。
- **单选组**：[内置布局](../src/controls/radio/group_layout.rs)连同方向键测试移入[单选模块](../src/controls/radio.rs)，选项字段保持私有。自定义组仍走 NSH；新增 `no_run` 示例从旧路径导入并将两个 `RadioOption` 作为子元素。隔离副本移除 `RadioOption` 重导出后，`cargo test -p fluent-nsh --doc fluent_radio_group` 如期以 `E0432` 失败（`mutation.log`）。该示例验证编译，不证明自定义组在桌面的漫游行为。
- **工程检查**：按[工作区矩阵](code-standards.md#验证矩阵)执行格式、Clippy、测试（库 80、样张 1、文档 2）、构建、文档和依赖审计，另跑全目标 `cargo check`，均通过。使用锁文件和离线模式，Rustdoc 用 rustup 同版工具、`-D rustdoc::broken_intra_doc_links` 和 `--target-dir target/c1b/rustdoc`。离线公告库 `9af89d8`（2026-12-11），重复依赖、未命中例外及 `pin-project-lite`、`serde`、`serde_core`、`serde_derive` 撤回警告仍在，未联网核对。暂存副本限定 `-p fluent-nsh -p fluent-nsh-showcase`，格式、全目标 Clippy 和测试（库 76、样张 1、文档 1）通过（`isolated-b.log`、`isolated-clippy.log`）。
- **原生验证**：串行执行 `python scripts/windows/smoke_<名称>.py --out target/c1b/<名称>`，9 组通过（`windows.log`）。Hyperlink 验证松键激活、指针与 UIA；CheckBox 验证三态、禁用、换行和动效；RadioButton 验证内置组键盘操作、禁用选择与标记几何。Hyperlink、RepeatButton、ToggleButton、SplitButton、ToggleSplitButton、DropDownButton 覆盖全部六个[行内开关](../src/controls/switch.rs)使用样张；另跑独立 ToggleSwitch，未合并两种开关。
- **截图对照与限制**：与 C1a 的同名浅色、深色、高对比度预览、减少动效截图按实际存在的组合比较，28 对中 22 对 RGB 完全相同，包括 Hyperlink、CheckBox、RadioButton 全部 12 对。其余 6 对差异均在 DropDownButton 的箭头、菜单背板或复选标记区域，以及 ToggleSwitch 的轨道和旋转指示器区域（`screens.log`）；两次未同步动画帧，不据此声称全图一致。未测 macOS、其他 DPI、真实系统高对比度切换、触控或讲述人语音。

<a id="C1c"></a>

## 2026-12-20 · C1c 按钮外壳、重复与切换

基准 `0f3b462`，仅含本次源码变更的 Git 树 `a4b2fbc5f0d2cde175eb96514b6993bc15a92214`。Windows 11 x64 26300、150% DPI、Segoe UI、NSH 0.9.0 Windows 渲染器、rustc 1.98.0、Python 3.14.7。日志相对 `target/c1c/`。桌面测的是工作树，包含已有的 Accent、菜单材质与探针改动；另导出暂存树作隔离检查。未构建或启动 Gallery。

- **接口与回归**：[原入口](../src/controls.rs)重导出八个函数、`ButtonAppearance` 和两个重复时间常量。分别对比工作树和干净基线拆分前后的 Rustdoc，`controls` 41 项公开声明（含 29 个函数）均相同。新增[链式样式示例](../src/controls/button.rs)从原路径导入，要求 `ButtonElement` 和 `ToggleElement`。在独立副本仅把 `fluent_toggle_button` 返回类型改为 `impl IntoElement`，`cargo test -p fluent-nsh --doc fluent_button` 如期在 `.min_w()` 处报 `E0599`（`mutation.log`）。未迁移资源和宏，菜单逻辑未变，双语 README 的公开用法仍适用。
- **职责与时序**：普通按钮保留原生激活。[RepeatButton](../src/controls/button/repeat.rs)只共享按键捕获列表，仍按下即触发，独立处理重复、竞争按键、移出、失焦、动态禁用和单次 UIA Invoke；浅色、深色、高对比度预览下 500/100 ms 配置均在 1.2 秒内观测到 9 次。[ToggleButton](../src/controls/button/toggle.rs)复用文字内边距，四项外观测试随实现迁移。与 ToggleSwitch 共用[键盘监听](../src/controls/toggle_input.rs)：按钮实测 Space、Enter 按下和重复不切换，松开一次，失焦取消；开关实测 Space 松开切换。
- **原生验证**：`python scripts/windows/smoke_<名称>.py --out target/c1c/<名称>` 串行 13 次全部通过（`windows.log`）。除 Button、ToggleButton、RepeatButton（另加 `--dark`、`--high-contrast-preview`）和 ToggleSwitch 外，覆盖 Hyperlink、DropDownButton、SplitButton、ToggleSplitButton、CheckBox、Carousel、Dialog；后两项显式传 `--exe target/debug/<名称>.exe` 选择已构建的 `carousel`、`dialog`。与 C1a 的 Button 8 张、C1b 的 ToggleButton 4 张及 RepeatButton 浅色 1 张同名截图逐像素比较，13 对 RGB 完全相同（`compare.log`）。这不代表逐帧动画相同。未测 macOS、其他 DPI、真实系统高对比度切换、触控和讲述人语音。
- **工程检查**：按[验证矩阵](code-standards.md#验证矩阵)执行格式、Clippy、测试（库 80、样张 1、文档 3）、样张构建、文档及审计，另跑全目标 `cargo check`，全部通过。隔离树限定 `-p fluent-nsh -p fluent-nsh-showcase`，格式、全目标 Clippy 和测试（库 76、样张 1、文档 2）通过。Rustdoc 使用 rustup 同版工具和 `-D rustdoc::broken_intra_doc_links`，隔离树只生成库文档。使用锁文件及离线模式；`cargo deny --offline --locked check` 公告库 `9af89d8`（2026-12-11），重复依赖、未命中例外和 `pin-project-lite`、`serde`、`serde_core`、`serde_derive` 撤回警告仍在，未联网核对。

<a id="C1d"></a>

## 2026-12-20 · C1d 共享菜单与独立触发器

基准 `5bd584b`，仅含拆分源码的 Git 树 `22736e8756fa194b85b30af22b42d4e8076ae1d8`。Windows 11 x64 26300、150% DPI、Segoe UI、NSH 0.9.0 Windows 渲染器、rustc 1.98.0、Python 3.14.7。日志相对 `target/c1d/`。工作树含之前的菜单材质、Accent、ComboBox 文档和探针改动；另导出基准与暂存源码，分别编译独立样张。不构建或启动 Gallery。

- **职责与兼容性**：[控件入口](../src/controls.rs)保留原导入路径。[菜单](../src/controls/menu.rs)负责菜单行、表面、阴影、平级锚点、关闭和回焦；[下拉](../src/controls/drop_down_button.rs)持有 `FlyoutButtonSlot` 及其宏生成的构造函数，[分裂按钮](../src/controls/split_button.rs)仍独立处理两半的激活。两者各自处理开合请求。ComboBox 只改用[箭头模块](../src/controls/drop_down_chevron.rs)的同一份 SVG，不接入共享菜单。逐段核对两套基线的函数体和资源路径，Rustdoc 的 `controls` 41 项公开声明（含 29 个函数）均不变（`api.log`），双语 README 用法仍适用。
- **回归反例**：新编译示例要求菜单行保留 `MenuItemElement` 及链式样式。单独把 `fluent_menu_item` 返回值改为 `impl IntoElement`。首次共享缓存复用了较新的未破坏库，结果作废；刷新副本源文件时间并确认重编译，`cargo test -p fluent-nsh --doc fluent_menu_item` 在 `.min_w()` 报 `E0599`，重建正常版后通过（`mutation-rebuild.log`、`positive.log`）。
- **原生交互**：工作树串行运行 `python scripts/windows/smoke_<名称>.py --out target/c1d/<名称>`，`drop_down_button`、`split_button`、`toggle_split_button`、`combo_box_specimen` 全部通过（`windows.log`）。下拉菜单实测左对齐、间距、首项焦点、选择与 Escape 回焦、外部点击不穿透、UIA、入场与减少动效；禁用且受控时前三次关闭请求被拒绝，第四次接受。分裂按钮覆盖主次操作、键盘及 UIA；普通分裂按钮选 Orange 后主操作计数不增加。ComboBox 展开边界、选择与滚动通过。
- **视觉对照**：与 C1c 工作树同名截图 46/57 对 RGB 完全一致，差异涉及箭头、图标菜单和展开过程（`compare.log`）。另对基准与暂存版，等待合成画面连续 250 ms 不变，再比较触发器和菜单区域并按 Escape 验证回焦。浅色文字、浅色和深色图标、两种浅色分裂按钮共 12 对完全相同。高对比预览图标菜单开启动效时，逐像素检查不通过：双方各运行三次，**同一版本内**也各有三种画面；UIA 矩形始终为 `(54, 202, 171, 151)` 物理像素。改用 `--reduced-motion` 三对全部一致（`settled.log`、`repeat-settled.log`、`reduced.log`）。未证实动效下像素差异的具体原因，不承诺逐帧相同；后续由菜单维护者跟踪。未测向上翻转、触控、讲述人语音、真实系统高对比度、其他 DPI 和 macOS。
- **工程检查**：按[验证矩阵](code-standards.md#验证矩阵)执行格式、Clippy、测试（库 80、样张 1、文档 4）、样张构建、文档与审计，另跑全目标 `cargo check`，全部通过。隔离树限定 `-p fluent-nsh -p fluent-nsh-showcase`，格式、全目标 Clippy、测试（库 76、样张 1、文档 3）、库文档及三个菜单样张构建通过。Rustdoc 使用同版 rustup 工具链和 `-D rustdoc::broken_intra_doc_links`。使用锁文件及离线模式；`cargo deny --offline --locked check` 公告库 `9af89d8`（2026-12-11），重复依赖、未命中例外及 `pin-project-lite`、`serde`、`serde_core`、`serde_derive` 撤回警告仍在，未联网核对。

<a id="C2"></a>

## 2026-12-20 · C2 菜单开合与同步卸载

基准 `3ce828e`，仅代码、测试、样张和探针的 Git 树 `f8efc62adb0f17eeab6a9145edce2041acba3765`。Windows 11 x64 26300，150% DPI，Segoe UI，NSH 0.9.0 Windows 渲染器，rustc 1.98.0，Python 3.14.7。以下日志相对 `target/c2/`。工作树有先前的材质、Accent、探针等差异，另在隔离版上复验。不构建或运行 Gallery。

- **行为和反例**：将两个旧请求闭包原样放入 NSH `Runtime` 测试。禁用与去重、受控拒绝与重试、同步切换模式各通过两次；两个卸载用例都在回调后读属性时 panic：`a prop read or written after its owner was disposed`（`legacy.log`）。[共享开合规则](../src/controls/menu_state.rs)先通知，再按回调后的模式写回，卸载后不再读属性或写本地值。分裂按钮次半也不再对已卸载触发器启动箭头动效。加上通知早于本地写入，共五项通过。卸载是响应式作用域测试，未模拟整个窗口销毁。菜单表面与各触发器的键盘、勾选、主操作不合并；Dialog、ComboBox、建议框未接入。
- **回调与命中**：`python scripts/windows/smoke_menu_state.py --exe target/debug/menu_state.exe` 运行[单触发器样张](../showcase/src/bin/menu_state.rs)，隔离版改用该副本的探针和 `target/c2/bin/menu_state.exe`，另跑 `--reduced-motion`。三种入口均通过。普通主半和 UIA Invoke 各一次 `press`；切换主半 `on press`，随后 UIA Toggle 仅 `off`。先点击两个背景按钮证明有效，再验证外部点击只关闭、重叠菜单项只触发 `pick close`，快速开关两轮、Escape 和回焦均通过。初版日志换行使锚点移位 28 px，现固定日志区高度（`checked-work.log`、`checked-normal.log`、`checked-reduced.log`）。
- **定位与首帧**：探针将样张移近工作区底部，逐次检查首次可读菜单矩形及后续 4 DIP 间距、首项位移方向和焦点。另对隔离版做指针展开的原尺寸合成采样，浅色菜单 147×195 px，去掉上下各 12 px，距右边 15 px 处取红通道 ≥246 的像素。三种触发器向下和向上共六次，首个可见样本均为靠触发器一端 84/171 px，随后达到 171/171（`pixels.log`、`pixels/`）。这证明入场方向，不代表所有版本的半透明材质完全遮住背景文字。
- **快速切换边界**：UIA 调用返回成功不等于应用已经收到状态变化。对同一 ToggleSplitButton 样张，旧版和隔离版各做五轮不等待的连续展开、收起、展开、收起（20–47 ms），两版分别观察到相同的 1、4、2、2、2 次通知（`burst2.log`）。不保证未确认的 UIA 连发逐条送达，不归因于本次提取。正式探针在每次看到 `Expanded` 或 `Collapsed` 就反向操作，不等动画完成，断言完整回调序列。后续若要求命令级保证，由平台维护者跟踪投递路径。
- **原生与工程检查**：工作树串行运行 `python scripts/windows/smoke_<名称>.py --out target/c2/desktop/<名称>`，`drop_down_button`、`split_button`、`toggle_split_button` 全部通过（同名 `.log`）。此前曾有前台激活、F4、Alt+Down、按压取色超时；未改这些断言，单独串行复验通过，未确定间歇失败原因。覆盖浅色、深色、高对比度预览、指针、键盘和 UIA；未测真实系统高对比度、其他 DPI、触屏、讲述人语音及 macOS。
- 按[验证矩阵](code-standards.md#验证矩阵)运行格式、全目标 Clippy、测试（库 85、样张 1、文档 4）、文档、独立样张构建，另跑全目标 `cargo check` 与 Python 会话测试 9 项，通过。隔离版限定库和 Showcase，格式、全目标 Clippy、测试（81、1、3）、文档及四个相关样张构建通过。Rustdoc 使用同版 rustup 工具链及 `-D rustdoc::broken_intra_doc_links`，两套 `controls` 的 41 项声明（29 个函数）均与各自基线一致（`api.log`）。中英文 README、组件说明与导航已同步。`cargo deny --offline --locked check` 通过，仍有重复依赖、未命中例外和 `pin-project-lite`、`serde`、`serde_core`、`serde_derive` 撤回警告，未联网更新公告库。

<a id="number-box"></a>

## 2026-12-20 · NumberBox

基准 `121da0d`。新增 [NumberBox 控件](../src/controls/number_box.rs)、[控件说明](controls/number-box.md)、[独立样张](../showcase/src/bin/number_box.rs) 和 [Windows 探针](../scripts/windows/smoke_number_box.py)；[控件入口](../src/controls.rs)导出 `NumberBoxSpinButtonPlacement`、`NumberBoxValidationMode`、`NumberBoxSettings` 与 `fluent_number_box`。Windows 11 x64 26300、150% DPI、Segoe UI、NSH 0.9.0 Windows 渲染器、rustc 1.98.0、Python 3.14.7。以下日志相对 `target/final/`，探针截图和 UIA 树在 `target/probe/number-box/`。上游模板和逻辑按 [WinUI 3 `144a053`](https://github.com/microsoft/microsoft-ui-xaml/tree/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/NumberBox) 核对。

- **接口与职责**：[入口](../src/controls.rs)沿用 Slider 的受控值约定：`fluent_number_box(header, value, settings, change)` 中调用方持有 `Prop<f64>`，NaN 表示“无值”（空文本、按钮禁用、清空提交 NaN）。解析出的新值先作为未确认提案立即显示，调用方应答后的下一帧释放；Enter、失焦和步进前都走同一校验。默认 `NumberBoxValidationMode::InvalidInputOverwritten` 用最近的有效值覆盖非法文本并把越界值夹到最近边界；`Disabled` 保留文本并把解析结果（含越界值）交给调用方决定，按钮保持可用。`NumberBoxSpinButtonPlacement` 有 `Hidden`、`Compact`、`Inline` 三项；`NumberBoxSettings` 提供 `placeholder`、`min`、`max`、`range`、`small_change`、`large_change`、`spin_button_placement`、`inline_spin_buttons`、`compact_spin_buttons`、`wrap`、`accepts_expression`、`validation_mode`、`disabled` 构建方法。表达式由 [解析器](../src/controls/number_box.rs) 做中缀转后缀求值：数字、`+ - * / ^`、括号；`^` 优先级最高且左结合，前导负号属于数字字面量，除以零得到 NaN。步进使用 `SmallChange`/`LargeChange`，`wrap` 在边界跳转到另一端；未开启 wrap 且为默认校验模式时，到达边界的按钮禁用。Compact 的弹出按钮是按 `field_anchor` 定位在字段下方右缘、留 8 DIP 边距的窗口内 overlay；获得焦点打开，失焦或点击外部关闭，Escape 只把文本还原为当前值（与上游 `OnNumberBoxLostFocus` 和 `LostFocus` 行为一致，不关闭 flyout）。Inline 按钮绝对定位在字段内部右侧 4 DIP 处、32×24 DIP。禁用时输入框只读且拒绝聚焦，范围值、按钮和文本都保持原值。控件角色为 `Spinbutton`，暴露 RangeValue 以及映射到 `SmallChange` 的 `increment`/`decrement` 辅助操作；滚轮只在字段有焦点时步进。
- **动画**：上游 NumberBox 模板（`NumberBox.xaml`、`NumberBox_themeresources.xaml`）没有 Storyboard、ThemeTransition 或 BrushTransition；悬停/按下/聚焦/禁用、spin buttons 显隐和 Compact flyout 开合都是离散状态切换。本实现同样不插值：背景、底边框（聚焦时 1→2 DIP）与按钮底色当帧切换，flyout 无入场/退场动画，`--reduced-motion` 走的代码路径与普通模式相同。动效作为独立验收项的证据是：light、dark、contrast、reduced 四轮探针的 UIA 状态断言全部通过，且 `reduced-rest.png` 与 `light-rest.png` 的 MD5 相同（`063F326DAC41A01337D072A2AB0D562B`）。没有需要逐帧抽样的过渡，因此未用帧条带比较；也不声称交互中间帧逐像素一致。（**同日返工订正**：该结论只核对了 NumberBox 自身模板，遗漏了步进按钮继承的 `DefaultRepeatButtonStyle` 自带的 83 ms `BrushTransition`；后来查明后按上游在按钮的悬停 / 按下填充上实现该过渡（静止透明），见[返工修订](#number-box-rework)。）
- **原生验证**：`python scripts\windows\smoke_number_box.py`（57 秒）串行四轮 light、dark、contrast（高对比度预览）、reduced 全部 `number_box specimen: ok`（`probe.log`；产物为各外观的 `*-rest.png/.json`、`*-end.png/.json`、`compact-open.png/.json` 和空 `*.log`）。四轮外观都执行初始树检查（编辑文本、RangeValue、启用状态、每字段 400×32 DIP、Inline 按钮 32×24 DIP 及顶部 5 DIP 内缩和 4 DIP 的按钮间距/右缘内缩、Hidden 与 Compact 静止时无内联按钮）、焦点顺序 Inline→Expression→Validation→Compact→Wrap→（跳过 Disabled）→Empty→Rejected→StepSizes→Plain、Tab 进入 Compact 打开 flyout 与离开关闭，以及 `assert_core`；light 额外执行表达式、页面校验、wrap、Empty、StepSizes、Plain、Rejected、Disabled 用例。`assert_core` 与 light 用例的覆盖：Inline 上下按钮各步进 1、滚轮上下各 ±1 且未聚焦时无效；输入、Enter 和失焦提交一次并格式化文本；非法文本回填、Escape 还原草稿、越界夹取；表达式（`2 + 3 * 4`→14、`2 ^ 3 ^ 2`→64、`(1 + 2) * 3`→9、`200`→100、未完成的 `1 +` 不触发变更、`10 / 0`→NaN）；`ValidationMode::Disabled` 下 150 被页面拒绝、100 接受、之后 101 被拒绝时按钮保持可用；`wrap` 在 10/0 间循环；`Empty` 清空和重新输入时 NaN/按钮禁用；StepSizes 的 0.5/25 步长；`Rejected` 拒绝后回填；`Disabled` 点击不聚焦编辑框、输入无效；Compact 弹出按钮 54×54 px（36 DIP@150%），首个按钮位于字段下方且右缘对齐、每个步进 0.5、方向键同样生效、Escape 还原但保留弹出层、Tab 和外部点击关闭；UIA RangeValue 的 min/max/value 与控件状态一致。原生验证中发现并修正：NSH 的滚轮竖直增量对“向上”为负，现在取反后再步进；Enter 会按 NSH 默认 `BlurAndSubmit` 让输入框失焦，改用 `SubmitBehavior::Submit` 保持焦点；Escape 先被 overlay 的 `on_cancel` 消费，草稿还原移入其中；NSH 输入框默认仍可获得焦点，禁用态改为只读并在聚焦时拒绝；Inline 按钮绝对定位到字段内。同步把 [UIA 读取脚本](../scripts/windows/read_uia.ps1) 的 RangeValue 读取扩展到任意角色并补 `small_change`/`large_change`/`readonly`，Python 会话测试 9 项通过（`py-tests.log`）。深色与高对比度预览的静态截图另经人工查看；探针不对像素颜色作自动断言。
- **工程检查**：按[验证矩阵](code-standards.md#验证矩阵)运行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`、`cargo check --workspace --all-targets --locked`、`cargo build --workspace --bins --locked`、`cargo deny --offline --locked check` 均通过；测试为库 102 项（含 17 项 NumberBox 纯函数：格式化、越界夹取、步进、wrap、表达式优先级/括号/除零/溢出、解析失败、无障碍范围等）、样张 1 项、文档测试 4 项。默认的定制 Cargo 执行 `cargo doc --workspace --no-deps --locked` 再次停在工作区的 `fluent-nsh-showcase` rustdoc（与此前记录相同的环境问题）；按既有做法把 rustup 1.98.0 工具链放到 `PATH` 最前、清空 `RUSTC_WRAPPER`，在独立目录 `target/final/doc` 以 `--offline --locked --no-deps` 且 `RUSTDOCFLAGS=-D warnings` 运行，库和 Showcase 文档均通过（`doc.log`）。离线公告库 `9af89d8`（2026-12-11）；`deny` 结果为 advisories/bans/licenses/sources 全 ok，仍有重复依赖、未命中例外及 `pin-project-lite`、`serde`、`serde_core`、`serde_derive` 撤回警告，未联网核对。
- **限制与未验证项**：未测 macOS、150% 以外的 DPI、真实系统高对比度切换（仅 `--high-contrast-preview`）、触控、讲述人语音或手柄 A/B 键。未实现自定义 `NumberFormatter`，数字按 Rust `f64` 解析、按 10 位有效数字格式化（与上游默认 `DecimalFormatter` 的文化/舍入细节不同）；未提供 `Text` 属性；边界被改成不合法组合时的处理与上游 `CoerceMinimum`/`CoerceMaximum` 的自动纠正不同。UIA RangeValue 的 `small_change`/`large_change` 由 NSH 后端推导（0–100 上观测为 5/20，与控件的 `SmallChange=1`/`LargeChange=10` 无关），已写入[组件偏差](controls/number-box.md)。Compact 弹出层是窗口内 overlay，实色 `surface`、无阴影外材质，按 8 DIP 边距夹在字段下方右缘，不是 WinUI 的独立 `Popup` + Acrylic 与 `-21/-27` 偏移。截图：[浅色静止](../target/probe/number-box/light-rest.png)、[深色静止](../target/probe/number-box/dark-rest.png)、[高对比度预览静止](../target/probe/number-box/contrast-rest.png)、[减少动效静止](../target/probe/number-box/reduced-rest.png)、[Compact 展开](../target/probe/number-box/compact-open.png)。

<a id="number-box-rework"></a>

### NumberBox 返工修订：样张精简与步进按钮填充（同日，两轮反馈）

两轮评审反馈：第一轮“按钮没有背景，还有演示给我那么多文字干什么？”，据此精简样张并给按钮加了常驻底板；第二轮贴出本控件与官方截图并说“还是有背景，这个灰色的不要，第二张是官方的”，据此撤销常驻底板，回到上游的透明静止按钮与悬停 / 按下淡入填充。最终状态：样张保持两列精简网格，按钮只在悬停 / 按下时出现很浅的填充；公共 API、解析、键盘、步进、探针断言与控件几何不变。

- **控件（两轮合并后的最终态）**：[`number_box.rs`](../src/controls/number_box.rs) 的 `spin_button` 第一轮曾加常驻 `SPIN_FILL_*` 墨色叠层底板；按第二轮反馈已删除这三个常量与静止填充，恢复上游 `TextControlButtonBackground*` 的层次：静止与禁用透明（露出字段表面），`group_hover_named` 悬停叠 `subtle_fill_hover`，`group_active_named` 按下叠 `subtle_fill_pressed`，高对比度同样使用字段的 `subtle_fill_*` 令牌。保留 `.transition_colors().duration(if theme.reduced_motion() { 0.0 } else { 83.0 }).ease_linear()`，它现在淡变的是“透明 ↔ `subtle_fill_*`”这层填充。[状态矩阵](controls/number-box.md#状态矩阵)与[动画表](controls/number-box.md#动画)已按最终态重写，常驻底板那条“已知偏差”已删除；样张精简与第二轮无关，保留。
- **上游复核与订正**：此前的“无动画”结论只核对了 `NumberBox.xaml` / `NumberBox_themeresources.xaml`。这次沿按钮样式追到 [`RepeatButton_themeresources.xaml`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/RepeatButton_themeresources.xaml) 的 `DefaultRepeatButtonStyle`：`ContentPresenter.BackgroundTransition` 为 `BrushTransition Duration="0:0:0.083"`，`NumberBoxSpinButtonStyle` 以它为 `BasedOn`，所以按钮底色在上游本就带 83 ms 线性过渡，本实现沿用。内层 TextBox 删除按钮的 Storyboard 属于 TextBox 模板，本控件未复制。上一条动画记录的旧结论已加订正注记，组件说明的[动画表](controls/number-box.md#动画)已重写。
- **样张**：[`showcase/src/bin/number_box.rs`](../showcase/src/bin/number_box.rs) 去掉 `card` 的标题与说明文字，改为两列四行的静默网格：每个案例只有字段与实时输出（`Output Name.Value = …`；Validation 额外一行 `Output Accepted calls = …`）。八个字段的 header 与 `--probe` 页的十个字段没变；控件行为与无障碍没动。
- **验证（最终态重跑）**：`cargo fmt --all -- --check`、`cargo build --locked -p fluent-nsh-showcase --bin number_box` 通过；`python scripts\windows\smoke_number_box.py` 全量再跑 light / dark / contrast / reduced 四轮，全部 `number_box specimen: ok`（`target/final/number-box-rework.log`），UIA 几何断言无变化；静态截图确认静止时按钮无底板（[`light-rest.png`](../target/probe/number-box/light-rest.png)，字段内只有箭头与 1 DIP 外框）。`python scripts\windows\smoke_number_box_motion.py` 的采样点改在 Inline 上按钮内部、以静止读数（现在为字段面的 255）为中断判据（`target/final/number-box-motion.log`；原始数据 `target/probe/number-box/motion/motion-trace.txt`）：浅色 150 % 红通道 静止 255 → 悬停 243（首变化 5.7 ms，97.6 ms 稳定；依次经 252、251、250、249、248、247、246、245、244），悬停时字段同时进入 `control_fill_hover` 而按钮叠 `subtle_fill_hover`；离开 243 → 255（5.4 → 96.5 ms）；按下 243 → 244 → 245 → 246（30.9 → 92.5 ms；`subtle_fill_pressed` 比悬停更浅，符合上游 `SubtleFillColorTertiary` 比 Secondary 更淡的顺序）；松开 246 → 245 → 244 → 243（34.8 → 93.0 ms）；中途移开 252 →（在途一帧 251）→ 254 → 255（47.1 ms 回到 255），未到悬停终值 243；`--reduced-motion` 下悬停 255 → 243、离开 243 → 255 各只有一次采样跳变，无中间值。采样是 GDI `GetPixel` 循环，间隔约 1–12 ms，只取灰阶红通道；字段边框、文本、浮层开关仍为瞬切。
- **工程检查（最终态重跑）**：对最终工作树重新运行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`、`cargo check --workspace --all-targets --locked`、`cargo build --workspace --bins --locked`、`cargo deny --offline --locked check` 均通过；测试仍为库 102（含 17 项 NumberBox 纯函数）、样张 1、文档测试 4。`cargo doc --workspace --no-deps --locked --offline --target-dir target/final/doc` 在清空 `RUSTC_WRAPPER`、rustup 1.98.0 工具链置前并设 `RUSTDOCFLAGS=-D warnings` 后通过。`python -m unittest discover -s scripts\windows -p "test_*.py"` 9 项通过。相关日志已刷新在 `target/final/`（`fmt.log`、`clippy.log`、`test.log`、`unit-number-box.log`、`check.log`、`build.log`、`deny.log`、`doc.log`、`py-tests.log`）；`deny` 结果仍为 advisories/bans/licenses/sources 全 ok，撤回类警告与此前相同，未联网更新公告库。
- **限制**：动效轨迹只在浅色、150 % DPI、窗口前台且未遮挡时采样（`running_case` 置前后用屏幕像素读取）；深色与高对比度只核对了稳定终态截图，未采样其中间帧，也未测其它 DPI；单次采样毫秒值受 Python 调度影响，只把约 83 ms 的持续段、中间级别与折返行为作为判据，不声称与 WinUI 逐帧曲线完全一致。逐像素采样脚本是独立的取证脚本，不纳入 `smoke_number_box.py` 的固定断言清单。

<a id="number-box-rework-2"></a>

### NumberBox 返工修订二：去掉步进按钮描边（同日第三轮反馈）

第三轮评审又贴出本控件与官方截图并说“还是有黑边在边上”。这次不是上一轮的常驻底板，而是 `spin_button` 底板上的 `standard_border` 描边（高对比度用 `ink`）：上一轮删掉 `SPIN_FILL_*` 后仍保留了这条 1 DIP 边线。上游 `NumberBoxSpinButtonStyle` 的 `BorderThickness="0,1,1,1"` 把 `RepeatButtonBorderBrush` 重定向到 `TextControlButtonBorderBrush`，后者在浅色、深色、高对比度三套主题字典里都是 `SystemControlTransparentBrush`（`dxaml/xcp/dxaml/themes/generic.xaml`），所以步进按钮只有箭头和悬停 / 按下时的浅填充，没有外框。现在删除了整段描边，只保留透明底板与 `subtle_fill_*` 的 83 ms 过渡；组件说明的样式表补了“无描边”一行。验证时加的临时调试 `eprintln!` 已全部移除。

- **探针与桌面干扰**：这一轮验证中多次出现 `Compact: flyout buttons did not appear on focus`、`Compact: Escape should not close the flyout`、编辑框未清空、焦点不在预期控件等断言失败。逐次 UIA 诊断并记录 `GetForegroundWindow` 后确认，是前台被 `XamlExplorerHostIslandWindow`（“任务视图”，explorer.exe）以及 Chrome 窗口抢走——桌面上的用户操作，不是控件回归。`smoke_number_box.py` 因此加入 `regain()`：前台不是本窗口时 `lift` + Alt 轻敲 + `SetForegroundWindow`，并在每 0.5 秒的等待轮询里调用；`key()` / `type_text()` 与点击、滚轮、输入前也先恢复前台；`main` 在用例因前台被抢（`INTERRUPTED["count"] > 0`）而断言失败时最多重跑 3 次。最终重跑 light 用了 3 次（前两次都是前台被抢），之后 dark / contrast / reduced 一次通过，四轮全部 `number_box specimen: ok`（`target/final/number-box-borderless-full.log`）。
- **动效（去描边后的复测）**：`python scripts\windows\smoke_number_box_motion.py`（`target/final/number-box-motion.log`；原始点 `target/probe/number-box/motion/motion-trace.txt`）：浅色 150 % 下按钮内像素静止 255 → 悬停 243（首变 5.1 ms，103.0 ms 稳定，中间值 252、251、250、249、248、247、246、245、244）；离开 243 → 255（5.5 → 101.6 ms）；按下 243 → 244 → 245 → 246（31.6 → 92.6 ms）；松开 246 → 245 → 244 → 243（30.2 → 84.4 ms）；中途中断 252 → 255（4.6 ms）；`--reduced-motion` 悬停 255 → 243（12.2 ms 一次跳变）、离开 243 → 255（5.7 ms 一次跳变）。第一次复测只得到 255 → 252 → 255 的残缺轨迹（前台和指针被桌面活动打断），该次数据未采用；第二次在干净桌面复测得到上述轨迹。字段边框、文本、浮层开合仍是瞬切。
- **工程检查**：对最终工作树运行 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`（库 102，含 17 项 NumberBox 纯函数；样张 1；文档测试 4）、`cargo check --workspace --all-targets --locked`、`cargo build --workspace --bins --locked`、`cargo deny --offline --locked check` 全部通过；`python -m unittest discover -s scripts/windows -p "test_*.py"` 9 项通过；rustdoc（清空 `RUSTC_WRAPPER`、rustup 1.98.0 工具链置前、`RUSTDOCFLAGS=-D warnings`、`--offline --locked --no-deps`、`--target-dir target/final/doc`）通过。日志为 `target/final/number-box-check-{fmt,clippy,test,check,build,deny,doc}.log` 与汇总 `target/final/number-box-borderless-checks.log`。`deny` 仍为 advisories/bans/licenses/sources 全 ok，撤回类警告同前，未联网更新公告库。
- **限制**：与上一条动效记录相同——只在浅色、150 % DPI、窗口前台时读取屏幕像素；深色与高对比度只核对稳定终态截图。探针的 `regain()` 只是把测试窗口拉回前台让脚本能继续，不能阻止其他程序或用户再次切换窗口；一次用例若中途被切走仍可能因为失焦而语义性地改变结果（例如 Compact 失焦关闭浮层），此时按重跑处理，不把该次失败计为控件通过或失败。

<a id="number-box-rework-3"></a>

### NumberBox 返工修订三：步进字形换成 SymbolThemeFontFamily 字符（同日第四轮反馈）

第四轮评审贴出本控件的内联 `^` / `v` 与官方菱形指示截图并问“这两个按钮的大小与官方的大小不一致你去看看官方的大小是多少”。核对模板后确认：`UpSpinButton` / `DownSpinButton` 把 `FontSize` 局部设为 `{TemplateBinding FontSize}`（控件默认 14），覆盖了 `NumberBoxSpinButtonStyle` 的 12；内联与浮层的 `Content` 是 `E70E` / `E70D`，`PopupIndicator` 是 `EC8F`（不是 `E8EF`）；这些字符的字体是 `SymbolThemeFontFamily`。此前的实现用 12 DIP 的 Fluent System Icons `chevron_up` / `chevron_down` 绘制内联箭头（墨迹约 10 × 5 DIP），Compact 指示用 `arrow_bidirectional_up_down`，所以比官方的小、形状也不同。

- **官方基准（本机实测）**：在 Windows 11 26300、150% DPI 的同一桌面上启动已安装的 WinUI Gallery 3.0.4.0（`Microsoft.WinUI3ControlsGallery`）的 NumberBox 页，分别截取 Compact（默认）和切到 Inline 后的窗口。Inline 两枚箭头墨迹各 15 × 8 px，中心距字段右缘 85 / 31 px（字段外框 198 × 49 px）；Compact 指示是 `EC8F` 菱形双箭头。这证明本机 Win11 的 `SymbolThemeFontFamily` 解析到 Segoe Fluent Icons（`E70E` 14 DIP 的墨迹为 11 × 7 px@1x），而微软文档里的旧 Inline 截图（14 px 宽@1x）来自 Windows 10 的 Segoe MDL2 Assets；`Segoe Fluent Icons` 与 `Segoe MDL2 Assets` 的 PIL 字形度量（`%TEMP%\\font_metrics.py`）也吻合这一点。实现不按旧截图硬换 MDL2。
- **实现**：[`number_box.rs`](../src/controls/number_box.rs) 新增 `symbol_glyph(codepoint, fallback, size, color)`：Windows 上画 `text_label(codepoint).font_family("Segoe Fluent Icons").text_size(px(size))` 的字符，非 Windows 用图标包里同义的 Fluent System Icon 16 px 版缩到同尺寸（最后退回箭头字符）。`SpinSpec` 带 `codepoint`（`E70E` / `E70D`）与回退名，新常量 `INLINE_GLYPH_SIZE = 14.0`；内联 14 DIP、浮层 16 DIP、Compact 指示 12 DIP 的 `EC8F`（回退 `chevron_up_down`）。按钮的 32 × 24 / 36 × 36 DIP 几何、透明静止与 83 ms 悬停填充不变；[组件说明](controls/number-box.md#样式默认值)的样式表与首段已同步。
- **验证**：重编译后 `python scripts\\windows\\smoke_number_box.py --out target\\probe\\number-box` 四轮 light / dark / contrast / reduced 全部 `number_box specimen: ok`（`target/final/number-box-glyph-probe-full.log`）。`target/probe/number-box/light-rest.png` 在 150% 下量得内联箭头墨迹 15 × 8 px、中心距字段右缘 85 / 31 px，与官方 Gallery 同值；Compact 指示是 `EC8F` 的菱形双箭头，在 12 DIP 盒内垂直居中（盒右距 8 DIP；官方截图按阈值 150 量得 12 × 16 px，本实现按阈值 140 为 14 × 18 px，差别来自阈值，形状相同）。`python scripts\\windows\\smoke_number_box_motion.py` 重跑（`target/final/number-box-motion-glyph.log`；原始点 `target/probe/number-box/motion/motion-trace.txt`）：浅色静止 255 → 悬停 243（首变 10.9 ms，107.6 ms 稳定，经 252、251、250、249、247、246、245、244）、离开 243 → 255（5.5 → 96.9 ms）、按下 243 → 246（33.3 → 88.7 ms）、松开 246 → 243（36.8 → 86.3 ms）、中断 252 → 255（11.8 ms）；`--reduced-motion` 悬停 255 → 243（12.1 ms 一次跳变）、离开 243 → 255（11.9 ms）。换字形后的第一次探针在桌面把前台切给 ChatGPT / 任务视图时失败（见上一条的 `regain()` 与重跑逻辑），之后一次通过，不属于控件回归。
- **工程检查**：对最终工作树运行 fmt、全目标 clippy `-D warnings`、`cargo test --workspace --locked`（库 102，含 17 项 NumberBox 纯函数；样张 1；文档 4）、全目标 check、全 workspace bins build、`cargo deny --offline --locked check`、离线 rustdoc（清空 `RUSTC_WRAPPER`、1.98.0 工具链置前、`RUSTDOCFLAGS=-D warnings`）与 Python 会话测试 9 项，全部通过；日志 `target/final/number-box-glyph-*.log` 与汇总 `number-box-glyph-checks.log`。`deny` 仍为 advisories/bans/licenses/sources 全 ok，撤回类警告同前（未联网更新公告库）。
- **限制**：官方 Gallery 比对与墨迹量测只在本机 Windows 11 26300、150% DPI、浅色下做；未测真实系统高对比度、其他 DPI 或 macOS。Windows 上固定使用 Segoe Fluent Icons（Win11 自带），不在旧 Windows 上退回 MDL2；非 Windows 的 Fluent System Icons 回退只做了编译检查，未原生验证（沿用前条限制）。

### NumberBox 返工修订四：字形按 DirectWrite 可用性回退，用像素探针锁定字形（同日第五轮评审）

第五轮评审指出上一轮留下的两个问题：Windows 上无条件画 `Segoe Fluent Icons`，而 Windows 10 没有这个字族，`#[cfg(not(windows))]` 的 Fluent System Icons 回退在 Windows 上永远到不了、也未原生验证；同时探针只读 UIA 几何与文本，把内联箭头改回 12 DIP 或把 Compact 指示换成别的图形，它仍然全过。本轮修正这两点。

- **字体选择**：[`number_box.rs`](../src/controls/number_box.rs) 的 `symbol_glyph` 先问 `symbol_font_has_glyph(codepoint)`。Windows 用 DirectWrite：`DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)` → `GetSystemFontCollection` → `FindFamilyName("Segoe Fluent Icons")` → `GetFirstMatchingFont` → `HasCharacter`，为模板用到的三个字符（U+E70E / U+E70D / U+EC8F）各查一次，结果存进程级 `OnceLock<[bool; 3]>`；字族未安装、该字符缺字或任何 DirectWrite 调用失败，都走与其它平台相同的 Fluent System Icons SVG 路径（`chevron_up` / `chevron_down` / `chevron_up_down`，按模板 FontSize 14 / 16 / 12 缩放），仍取不到才退回文本箭头（`↑` / `↓` / `↕`）。模板的 `SymbolThemeFontFamily` 本来就是由系统解析字族，本实现照此语义问系统，不按 Windows 版本写死。[`Cargo.toml`](../Cargo.toml) 的 Windows `windows` crate 增加 `Win32_Graphics_DirectWrite` feature，`Cargo.lock` 不变。
- **字形像素断言**：[`smoke_number_box.py`](../scripts/windows/smoke_number_box.py) 新增 `ink_box` 等度量：对静止截图按 UIA 边界裁出的按钮 / 指示区域，以盒内中位亮度为底、亮度差 ≥ 45 的像素为墨迹，量出包围盒、逐行宽度、行跨度与中心。断言：
  - 每个 Inline 字段的两枚箭头（内联 14 DIP）：宽 9.4–12.2、高 4.6–6.8 DIP；逐行跨度证明上按钮尖朝上、下按钮尖朝下；上 / 下墨迹逐行镜像（±2 px）；中心在按钮内 ±2 px。
  - Compact 指示（12 DIP `EC8F`）：宽 8.3–10.4、高 11.0–13.0 DIP；中间至少 2 行空白把上下两个 V 形隔开；上半向下张宽、下半向下收窄；中心距字段右缘 14 DIP（±2 px）且垂直居中。
  - 浮层两枚 36 DIP 按钮（16 DIP）：从屏幕合成截图 `capture(composed=True)` 读取（浮层是独立 HWND，`PrintWindow` 的窗口截图不含它；首次绘制前每 50 ms 重试，最多 2 s）：宽 11.0–13.2、高 6.0–8.2 DIP，朝向、镜像、居中同样断言。
  - 探针按 `%WINDIR%\Fonts\SegoeIcons.ttf` 是否存在选用符号字体或内置回退的带宽（本机存在，用前者）；本机 150% 实测：内联 15 × 8 px（浅 / 减少动效）、17 × 9 px（深 / 高对比度）；指示 14 × 18 px；浮层 18 × 10 px（浅 / 深 / 减少动效）、18 × 11 px（高对比度）。四种外观全部通过，日志 `target/final/number-box-ink-full.log`（尾部 `number_box specimen: ok`）。
- **旧实现会失败（回归证明）**：把 `INLINE_GLYPH_SIZE` 临时改回 12 DIP，浅色探针报 `Disabled inline: Increase arrow ink is 14x7 px (9.3x4.7 DIP), not the 9.4-12.2 DIP wide chevron expected`；把 Compact 指示临时换回旧版 `arrow_bidirectional_up_down` 图形（非符号字体路径），报 `Compact indicator: ink is 7x14 px (4.7x9.3 DIP), not the 8.3-10.4 x 11.0-13.0 DIP glyph`。日志 `target/final/number-box-regression-inline-12dip.log`、`number-box-regression-indicator-old.log`（均为退出码 1）；恢复源码与 14 DIP 后重编译，浅色探针通过（`number-box-final-light.log`）。
- **回退实测**：把 `symbol_font_coverage` 临时改为返回 `[false; 3]` 重编译（DirectWrite 查询被短路到缺字分支），浅 / 深 / 高对比度 / 减少动效四种静止截图里：内联 13 × 8 px（浅色逐行跨度 1→3→5→7→9→11→13→13）、Compact 指示 9 × 14 px（高对比度 10 × 14 px）、浮层 14 × 8 px（深色量到；高对比度与减少动效的那次合成截图在首帧前取到空图，随后为此给探针加了重试）。SVG 回退确实绘制且占同一 DIP 盒。该强制版本只作本机测量，临时改动已撤回，未提交；没有在真实 Windows 10 或 macOS 上运行。
- **工程检查**：最终工作树（文档与 `cargo fmt` 之后）`cargo fmt --all --check` 0；`cargo clippy --workspace --all-targets --locked -- -D warnings` 0；`cargo test --workspace --locked` 0（库 102 项，含 17 项 NumberBox 纯函数；showcase 1；文档测试 4）；`cargo check --workspace --all-targets --locked` 0；`cargo build --workspace --bins --locked` 0；`cargo deny --offline --locked check` 0（advisories / bans / licenses / sources 全 ok，撤回类提示同前）；`RUSTDOCFLAGS=-D warnings cargo doc -p fluent-nsh --no-deps --locked` 0（生成 `target/doc/fluent_nsh/index.html`）；清空 `RUSTC_WRAPPER`、把 rustup 1.98.0 工具链放到 `PATH` 最前并在独立目录运行 `cargo doc --workspace --no-deps --locked --offline --target-dir target/final/doc` 也以 0 退出（0.82 s 复用缓存，`Generated …/target/final/doc/doc/fluent_nsh/index.html and 19 other files`，日志 `target/final/number-box-ink-workspace-doc.log`）；Python 探针会话单测 9 项 OK。最终二进制上重跑 `smoke_number_box.py` 四种外观全部通过（`target/final/number-box-ink-final-full.log`，尾部 `number_box specimen: ok`）。日志：`target/final/number-box-ink-{clippy,test,check,build,deny,py-tests}.log` 与汇总 `number-box-ink-checks.log`；前面的字形探针日志 `number-box-ink-full.log`、回退 / 回归日志同名。注：默认 `cargo doc --workspace --no-deps --locked` 曾两次停在 showcase 的 `menu_state` bin 的 rustdoc 调用上（`-v` 日志 `target/final/nb-doc-verbose.log`，未查清停住原因，`menu_state` 样张与本次改动无关），因此工作区文档改用上面“清空 `RUSTC_WRAPPER` + rustup 工具链 + 独立 `--target-dir`”的方式验证；`target/final/number-box-ink-doc.log` 是那次未返回尝试的日志。
- **限制**：DirectWrite 查询与字形墨迹只在 Windows 11 26300 / 150% DPI 的本机验证，没有 Windows 10、其他 DPI 或 macOS 实机；探针的墨迹带宽由 150% 实测留 1–2 px 容差，断言先换算为 DIP 再比较，但其他 DPI 未跑。系统高对比度仍未测（探针的高对比度是预览配色）。

<a id="number-box-rework-5"></a>

### NumberBox 返工修订五：静止字段描边改为 NSH 渐变（2026-12-21，同日第六轮反馈）

第六轮反馈：“还是不对，你怎么没有用WinUI的主题？现在这个渐变也不对，你要使用现有的NSH能力，在同一条圆角描边上应用垂直渐变”，随后补充“保持主题颜色与布局行为”。本轮只重做字段静止时的描边，控件 API、几何、文本、按钮、焦点、浮层与主题令牌不变。

- **上游依据**：`TextBox_themeresources.xaml`（快照 `144a053`）的 `TextControlElevationBorderBrush` 是 `MappingMode="Absolute"`、`StartPoint="0,0"`、`EndPoint="0,2"` 的竖向 `LinearGradientBrush`，经 `RelativeTransform` 的 `ScaleY=-1 CenterY=0.5` 翻到底缘；停靠点 0.5 为 `ControlStrongStrokeColorDefault`、1.0 为 `ControlStrokeColorDefault`。所以它是**同一条圆角描边**的垂直渐变：整圈软端，只有底部 2 DIP 由软端渐深到强端（最后 1 DIP 保持强端），不是两块纯色边。
- **NSH 约束与三次实现**：NSH 的边框每边一个颜色，圆角描边沿对角线拼成，直接给底边换色会在圆角断面出现色差；把整圈描边拆成四条纯色细条画在绝对定位视图里，则竖条被布局对齐到设备像素（150 % 下上 / 左抗锯齿 2 px、底 / 右只剩 1 px，且改动圆角也不改变取整）。最终按“NSH 同一条圆角描边 + 渐变补量”实现：`chrome` 用 NSH 的 `.border_color` / `.border_b_color` 整圈画 1 DIP 的 `TEXT_FIELD_EDGE`；其上叠 `elevation_stroke`，只补足底部 2 DIP 缺失的 alpha——底缘带状视图与两枚 `mask_radial` 角弧保留整条圆角连续性。浅色端点改为页面基准预合成值，静止截图约为 229 → 134。聚焦状态不使用 NSH per-side `border_b=2`，改由 `focus_stroke` 用两 DIP 底带与两个 `mask_radial` 四分之一圆角按同一弧线收尾，避免官方截图中不存在的方形延伸；叠加层均 `pointer_events(None)` 且 `accessibility_elements_hidden(true)`。主题测试保留软端与补量合成等式。
- **像素实测（150 % DPI，`target/probe/number-box-d/`）**：重新运行 `python scripts\windows\smoke_number_box.py --out target\probe\number-box-d`，light / dark / contrast / reduced 四轮全部 `number_box specimen: ok`。当前截图中浅色静止端点约为 229 → 134，聚焦底边为 3 px `focus`，右下角按圆角逐行收短。深色、对比度、减少动效及现有交互断言均通过。
- **保留的行为与限制**：步进按钮仍是透明静止、无描边，悬停 / 按下才出现 `subtle_fill_*` 并沿用 83 ms 线性 `BrushTransition`；状态矩阵里聚焦 / 禁用 / 高对比度仍为纯色描边。WinUI 的 `BackgroundSizing="InnerBorderEdge"` 让描边与页面底色合成，本实现对浅色渐变端点预合成到官方基准像素（上缘约 229、底缘约 134），深色沿用原始白色 alpha。渐变只在浅色、深色、高对比度预览、减少动效四种外观、150 % DPI 下量测，未测其他 DPI、真实系统高对比度、触控与 macOS；状态矩阵、样式表与验证条目已同步到[组件说明](controls/number-box.md)。
- **工程检查（最终态重跑）**：对最终工作树运行 `cargo fmt --all --check` 0；`cargo clippy --workspace --all-targets --locked -- -D warnings` 0；`cargo test --workspace --locked` 0（库 102 项，含 17 项 NumberBox 纯函数与新增的两条描边 alpha 合成断言；showcase 1；文档测试 4）；`cargo check --workspace --all-targets --locked` 0；`cargo build --workspace --locked` 0；`cargo deny check` 0（advisories / bans / licenses / sources 全 ok，撤回类提示同前）；`python -m unittest discover -s scripts\windows -p "test_*.py"` 9 项通过。默认 target 目录下的 `cargo doc --workspace --no-deps --locked` 在本环境再次停在 showcase 文档阶段；按前几轮的做法清空 `RUSTC_WRAPPER`、把 rustup 1.98.0 工具链置前并设 `RUSTDOCFLAGS=-D warnings`，在独立目录运行 `cargo doc --workspace --no-deps --locked --offline --target-dir target/final/doc` 以 0 退出（27.67 s）。日志位于 `target/final/number-box-gradient-{clippy,test,check,build,deny,doc,py}.log`。

<a id="number-box-rework-6"></a>

### NumberBox 返工修订六：按官方聚焦截图修正底边接缝（2026-12-21）

基线 `c9c5659` 加本轮工作树变更；Windows 11 x64 26300.10251、150% DPI、Segoe Fluent Icons、NSH 0.9 Windows Canvas、rustc 1.98.0。WinUI Gallery 3.0.4.0 的 NumberBox 切换到 Inline，先截静止，再通过 UIA `Value.SetValue` 写回 10 并确认出现蓝色聚焦底边。官方窗口截图 `target/final/winui-gallery-numberbox-inline.png` 和 `winui-gallery-numberbox-inline-focus.png` 的底边右下外沿（不含）为 (348,768) 和 (365,768)。本地以 UIA 屏幕框减客户区原点，Inline 对应 (600,90)。对照图 `target/final/number-box-outline-verified.png` 为原始像素最近邻放大 6 倍。

- **反例与修正**：上一节的探针未断言接缝，不能证明角部连续。对 `target/probe/number-box-d/` 回放新断言，`light-rest.png` 倒数第二行报 `interrupted bottom stroke`；`compact-open.png` 的三行左右均提前 6 px 截止，报 `bottom band stops before the corners`。试过加长直边，但静止右角叠色低至 89（强端 134）。最终用 [`field_outline`](../src/controls/number_box.rs) 一次填充内外圆角矩形之间的环，按设备像素取整描边宽度，只在底部短区间定义渐变，避免整高插值使聚焦首行变浅。移除只供旧叠层使用的透明度补量，保留两端主题值、布局、API 和步进行为。AutoSuggestBox 另有自己的边框实现，未改动。
- **像素判据**：沿字段填充到末行中心颜色的方向测相对覆盖率。75% 以上算强色，以排除半覆盖抗锯齿；中心行至少 85%，静止不超过 106%（容纳色值舍入，排除重叠）。同一行强色必须连续，左右独立检查收短。浅色官方与新版 Inline 的两行灰边左右内缩均为 **3、5 px**，中心均为 134、134；三行聚焦左右内缩均为 **2、3、5 px**。官方强调色 `#0067C0`、本库沿用 `focus` 的 `#0F6CBD`；页面底色和抗锯齿也有差别，不代表每个像素相同。
- **原生复测**：`python scripts/windows/smoke_number_box.py --out target/probe/number-box-outline-verified` 四种外观通过；深色首次失去前台，按既有逻辑重跑成功。`python scripts/windows/smoke_number_box_motion.py` 取 Inline 底边中央末行屏幕红通道：浅色从 134 到 15（8.8 ms）、失焦回 134（5.3 ms）；减少动效为 5.7 / 2.9 ms，均未采到插值帧。时间为发出点击后到首变的采样延迟。按钮悬停 255→252→…→243（11.8–108.3 ms），移开 243→246→…→255（4.3–94.3 ms），按下和松开分别在 84.5 / 84.9 ms 到 246 / 243，中断 251→254→255；减少动效悬停及离开均单跳。未测其他 DPI、真实系统高对比度、macOS 或官方深色截图。
- **工程检查**：`cargo fmt --all --check`、workspace 全目标 Clippy `-D warnings`、test、全目标 check、bins build、独立 `target/final/doc` 离线 rustdoc（同上一节）、Python 单测及 `cargo deny --offline --locked check` 通过。离线公告库 2026-12-20 `6fe4086`，有重复依赖与撤回警告，未在线核对。日志 `target/final/number-box-outline-{fmt,clippy,test,check,build,doc,python,deny,verified,motion}.log`。未更改公开接口及使用方式，不需修改双语 README。

<a id="password-box"></a>

### PasswordBox（2026-12-21，含同日复审修复）

复审基线 `2ddec73`（初版 PasswordBox），环境沿用原始验证：Windows 11 x64 26300.10251、150% DPI、Segoe Fluent Icons、NSH 0.9 Windows Canvas、rustc 1.98.0、Python 3.14.7。此次定向修复密码揭示/无障碍语义，不新增公开 API；组件仍复用[共享 `text_field`](../src/controls/text_field.rs) 与原生 TextEdit。[`password_box`](../src/controls/password_box.rs) 增加揭示资格，Peek 的视觉效果与受保护的原生编辑器分离，新增 `Alt+F8`；共享外壳只把 hover 分组名改为 `pub(super)`，未改变其它输入控件的外观或行为。接口与状态矩阵见[组件说明](controls/password-box.md)。

- **揭示资格（修复 P1）**：按照 WinUI 的 `OnGotFocus` / `OnContentChanged` 规则，聚焦、失焦、清空和从空值开始的用户输入分别维护资格；程序化种子值、拒绝写回后恢复的旧非空值、对已有值的追加/删除均不授予资格。回调拒绝清空提案并回到空值时也不会留下资格。原生探针覆盖种子值重聚焦、在旧值后追加、清空后重新输入、失焦取消持久预览、程序化 `set`/clear 及延迟写回。属性、调用方信号和写回协议未改。
- **预览隔离与剪贴板（修复 P2）**：Peek 始终只让可聚焦的原生密码编辑器承担输入与可访问性语义；视觉预览是只读、不可聚焦、`pointer_events(None)`、无障碍隐藏的原生输入层，不再用 `.masked(false)` 解除主编辑器的密码保护。遮蔽时主编辑器报告 password / protected 且不公开 value；按住、UIA `Invoke` 的持久预览及 `Alt+F8` 期间亦如此。本次还强化探针 `assert_uia_has_only_primary_editors`：预览期间 UIA 树里的 `Edit` 数量必须仍等于基线，且不得出现任何非 password、value 为 `abc` 的 `Edit`。现有原生探针在预览中用系统按键执行 Ctrl+A / Ctrl+C / Ctrl+X，确认剪贴板哨兵未被覆盖、主编辑器仍 masked。这里的保证限于该控件进入系统 UI Automation 控制视图与剪贴板命令的状态，不等同于防调试器或防屏幕抓取。
- **`Alt+F8` 与动态名称（修复 P2/P3）**：Windows 上在聚焦且具备揭示资格的 Peek 字段监听 `Alt+F8`，按下时进入同一个只读视觉预览，松开任一键、失焦或窗口失焦停止约 16 ms 的物理按键轮询；其它平台不实现该手势。无标题字段的 `.label(...)` 改为响应式读取占位符信号，样张新增 `Rename placeholder`，探针在运行中把 `Type up to 8` 改为 `Enter new passcode` 后断言只有新名称、无旧名称，随后仍 masked。该项不新增动画：按钮底板与预览均为即时状态切换，轮询只用于检测快捷键释放，不是补间；未测量松开到恢复的精确延迟。
- **原生复验与限制**：修改完成后的当前源码与探针运行 `python scripts/windows/smoke_password_box.py` 退出 0，`light`、`dark`、`contrast`、`reduced` 四套外观均完成并输出 `password_box specimen: ok`；最终原始截图在 `target/probe/password-box/`（1560 × 1481），包含各主题 `initial`、`focused-masked`、`before-reveal`、`held`、`released`、`alt-f8-held`、`invoked`、`end`，以及 light 的 `dynamic-placeholder`、`extended-end`。探针指针按住用投递到窗口的 `WM_LBUTTONDOWN` / `WM_LBUTTONUP`（并非 OS 鼠标移动），`Alt+F8` 和剪贴板用例使用系统键盘输入；因此该通过记录发生于用户要求停止占用鼠标/键盘之前，之后未再运行这一交互探针。曾为另存而重复一次，`target/final/password-box-review-native.log` 记录了 `contrast` 在 `Alt+F8` 检查中 UIA tree 读取 TimeoutError，未完成四套，**不计为通过**；无代码改动。其后遵守用户要求，不再尝试交互复验，因此未获得第二次完整通过的稳定性证据，也未验证真实屏幕阅读器、真实 IME 组字、触摸、macOS 或物理鼠标。已目检 `light-held.png`（显示 abc、眼睛按钮底板与图标正常）与 `dynamic-placeholder.png`（占位符与新文本正确）；其余主题由四套探针的受保护状态、像素变化和截图断言覆盖。此次没有新增或调整过渡曲线，减少动效仍通过。
- **验证范围与安全边界**：`PasswordBox` 仍不是加密保险库；调用方 signal、草稿和写回提案为普通 Rust 串，未承诺锁页或擦除。`Visible` 按模式公开原生文本；`Hidden` 无预览；Peek 预览字符会以普通明文出现在屏幕像素中，这是揭示的预期效果。原生探针只断言 ASCII 与系统 UIA/剪贴板路径；复杂字符簇仍依赖 NSH 核心既有单测，不宣称覆盖所有输入法、密码管理器或非 ControlView 的定制 UIA 客户端。
- **揭示态外观跟随**：复审截图对照发现，只读预览层曾压在共享焦点描边之上，导致按住揭示时蓝色底边从 3 个物理像素被遮到 1 个。共享 `text_field` 现将可选内容覆盖层放在输入内容之上、描边之下，`PasswordBox` 通过该层挂载明文预览；背景、圆角和完整焦点底边不再被预览改写。此修复未改揭示逻辑或公开 API。探针新增 `assert_focus_edge_unchanged`，在指针按住、`Alt+F8` 和 UIA `Invoke` 的揭示帧后比较输入框底部 3 DIP 描边与揭示前是否逐像素一致；对修复前截图的离线回放会报 `password preview changed the focused bottom edge`，对已恢复遮蔽的 `light-released.png` 回放通过（仅验证判据，不等同修复后的原生复测）。按用户不占用桌面输入的要求，未重新运行交互式原生探针，只做了既有截图定位、分层顺序检查及非交互工程检查。
- **非交互工程检查（复审提交 `21dadf2`）**：`cargo fmt --all -- --check` 0；`cargo clippy --workspace --all-targets --locked -- -D warnings` 0；`cargo test --workspace --locked` 0（库 109 项，其中 PasswordBox 纯函数 7 项；showcase 1、文档 4）；`cargo build --workspace --bins --locked` 0；`cargo deny --offline --locked check` 0（advisories / bans / licenses / sources 全 ok，仍有离线规则中未匹配项的提示）；`python -m unittest discover -s scripts\windows -p "test_*.py"` 9 项通过。rustdoc 用 rustup 解析的 1.98.0 工具链 `cargo.exe`、显式 `RUSTC` / `RUSTDOC`、`RUSTDOCFLAGS=-D warnings`、独立 `--target-dir target/final/rustdoc-clean` 运行 `cargo doc --workspace --no-deps --locked` 为 0；本项目 PATH 上的自定义 cargo 1.102.0 执行 doc 会停在旧目标或迟迟不退出，未将其计为通过，最终日志在 `target/final/password-box-review-doc.stdout.log` / `password-box-review-doc.stderr.log`。前述格式、Clippy、测试、构建和离线审计日志在 `target/final/password-box-review-{fmt,clippy,test,build,deny}.log`。文档与双语的公开说明同步更新，工作区只包含上一轮复审改动。
- **揭示态外观修复后的非交互工程检查**：最终工作树 `cargo fmt --all -- --check` 0；`cargo clippy --workspace --all-targets --locked -- -D warnings` 0；`cargo test --workspace --locked` 0（库 109 项，其中 PasswordBox 纯函数 7 项；showcase 1、文档 4）；`cargo build -p fluent-nsh-showcase --bin password_box --locked` 0；`python -m py_compile scripts/windows/smoke_password_box.py` 0；Python 单测 9 项通过。Rust 日志在 `target/final/password-box-style-{test,build,clippy,workspace-test}.log`，Python 单测日志 `target/final/password-box-style-python.log`，旧截图的离线判据回放日志 `target/final/password-box-style-edge-replay.log`。改变的是揭示层与共享描边的绘制顺序，未改揭示资格、无障碍语义或公开 API；未运行需要桌面输入的交互探针。
- **程序化替换的揭示资格（第三轮复审 P1）**：基线为 `a4bb2f8`。`password_box` 现在记录调用方 `password` 信号的值，并仅在同步执行 `change` 回调的范围内置位“受控写回”。同一次用户编辑写回原值或归一化值仍保留资格；回调返回后（或从未进入回调）的任何不同非空值替换都会立即撤销资格，空值同样撤销，外部写入永远不能授予资格。正在按住、已用 UIA `Invoke` 持久预览或 `Alt+F8` 预览时，资格撤销会经过既有 `can_reveal` 约束取消这些状态，主编辑器仍保持密码保护；不需要延长到新密码的预览。原先断言“任何非空程序化写入保留资格”的单测已改为区分受控写回/外部替换，并用真实 NSH `Runtime` 驱动信号验证即时撤销与重新输入后恢复。未新增公开 API，未改变揭示层绘制或动画。
- **第三轮非交互验证与边界**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`（库 110 项，其中 PasswordBox 8 项；showcase 1、文档 4）、`cargo build --workspace --bins --locked` 均为 0；`python -m py_compile scripts/windows/smoke_password_box.py` 0，Python 单测 9 项通过。日志为 `target/final/password-box-replacement-{fmt,clippy,test,build,python}.log`。样张的 `Deferred set reactive` 延迟改为 5 秒，原生探针扩展为在外部替换前先清空、重新输入并启动持久预览，替换后断言仍聚焦、长度更新、无 `change` 调用、主编辑器遮蔽、预览按钮消失；该探针扩展只通过 Python 语法编译和现有 Python 单测，**本轮未执行原生窗口交互或视觉复测**，因此不把它计作端到端通过，也未验证真实屏幕阅读器、IME、剪贴板或其它平台。此前两轮的原生复验记录保留，但不对应第三轮工作树。

<a id="textblock"></a>

## 2026-12-21 · TextBlock

新控件，基线 `d00cea1`（合并 NumberBox 之后）加本工作树变更。环境：Windows 11 x64 26300.10251、150% DPI、Segoe UI、NSH 0.9.0 Windows Canvas、rustc 1.98.0。新增 `src/controls/text_block.rs`、`showcase/src/bin/text_block.rs`、`scripts/windows/smoke_text_block.py`、`docs/controls/text-block.md`；修改 `src/controls.rs` 的导出、双语 README 组件表与子系统导航。

- **上游依据**：[TextBlock 类文档](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.textblock?view=windows-app-sdk-2.0)（属性、默认值、只读文本语义与 F7 光标浏览下的选择）、[`TextBlock_themeresources.xaml` 快照 `144a053`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/TextBlock_themeresources.xaml)、[WinUI Gallery `TextBlockPage.xaml` 快照 `6da9e3a`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/TextBlock/TextBlockPage.xaml)。`BaseTextBlockStyle` 给命名样式设了 14 DIP、SemiBold、换行、字符省略号；九个命名样式再把 Normal 字重写回 Caption / Body / BodyLarge 并逐级放大字号。裸 `TextBlock` 没有样式时是 14 DIP Regular、不换行、不截断，所以 `TextBlockStyle::Default` 不复用命名样式那套默认值；`OpticalMarginAlignment=TrimSideBearings` 只记在 `TextBlockStyle::trims_side_bearings()` 里，不应用到布局。
- **实现**：公开 `fluent_text_block(content, TextBlockSettings)` 与 `TextBlockSettings`、`TextBlockStyle`、`TextWrapping`、`TextTrimming`、`TextAlignment`、`FontStyle`。一个 Settings 选样式再逐项覆盖（`font_weight` / `wrapping` / `trimming` 未设时沿用样式值，给了就覆盖）；`content`、`font_size`、`font_family`、`foreground`（`AdaptiveColor`）、`trimming`、`max_lines`、`line_height`、`character_spacing`、`padding` 是 `Prop`，跟随信号；其余属性是构造时的取值。由单个 NSH `text` 节点绘制，`no_wrap` + `max_lines(n)` + `ellipsize` 映射 XAML 的换行 / 截断 / `MaxLines`，字距按 `CharacterSpacing / 1000 × FontSize` 折算为 DIP，负值或非有限行高回到自然行高。`selectable` 走 NSH `select_text()`，`selection_color` 映射 NSH 选择色。11 个纯函数单元测试覆盖样式表、默认值、覆盖优先级、换行 / 截断 / 行数、字距、行高与 `Copy`。
- **原生探针**：`python scripts\windows\smoke_text_block.py --exe target\debug\text_block.exe --out target\text-block-probe-final` 顺序运行 light（`--light`）、dark（`--dark`）、contrast（`--high-contrast-preview`）、reduced-motion（`--light --reduced-motion`）四个独立窗口，全部通过；汇总日志 `target/text-block-notes/probe-final.log`（尾部 `TextBlock specimen: roles, wrap/trim, formatting, padding, selection, alignment, reactive frames and themes passed`），每次的屏幕截图、`trace.json`、`trace.txt` 在 `target/text-block-probe-final/<主题>/`，较早的运行在 `target/text-block-probe/`。探针只向自己启动的窗口投递窗口消息并用 UIA 枚举（`SetCursorPos` / 系统鼠标输入没有使用），不改窗口样式。
- **UIA 与语义**：滚动后可见的 61 个不同 `Text` 名称全部存在、启用且不可聚焦（`focusable == false`）；30 个样例节点名称完整，截断或换行不改变名称。检查的文本样例名称都是完整字符串，包括字符省略号 / 裁剪 / 两行截断 / 单行 `WrapWholeWords` / 空文本 / 只读 / 内边距 / 对齐 / 选择等块。
- **实测（150% DPI）**：
  - 十个样式的高度（px）：Default 27、Caption 24、Body 27、BodyStrong 28、BodyLarge 36、BodyLargeStrong 36、Subtitle 39、Title 56、TitleLarge 80、Display 135；宽度 310 / 193 / 199 / 291 / 330 / 449 / 355 / 434 / 786 / 1188。
  - 换行 / 截断：`NoWrap` 高 27 px；不换行时尾部省略号与裁剪的墨迹右端为 501 / 509 px（省略号更宽）；窄列两行截断为 490 / 475 px；Body 无限行两例都 139 px；同一段两行文字自然行高 55 px，显式 `LineHeight=32`（48 px）时 96 px。
  - 字重（墨迹像素 / 文字框面积）：NORMAL 0.153、SEMIBOLD 0.188、BOLD 0.233（浅色）；深色 0.193 / 0.221 / 0.263；高对比度 0.194 / 0.222 / 0.265，均严格递增。
  - `CharacterSpacing` 0 → 200（24 DIP 字号）同一字符串宽 214 → 303 px。强调色文本核心色：浅色 (0, 103, 192)、深色 (76, 194, 255)、高对比度 (255, 255, 0)。
  - 内边距（四周 16 DIP，文字框 202 × 66 px）：文字框相对外框的留白 左 / 右 / 上 / 下 = 37 / 22 / 19 / 23 px（另含 2 px 外框内缩）。
  - 选择：可选择的句子在按住并拖动后暖色高亮像素 0 → 11471（浅色），主色带 (247, 211, 178)；深色 0 → 10817，主色 (99, 63, 30)；高对比度 0 → 10817，主色 (77, 41, 8)。不可选择的对照块拖动后不出现高亮。
  - 对齐（540 px 宽，两行的行跨度）：左 [(2, 512), (1, 159)]，中 [(1, 538), (215, 324)]，右 [(14, 538), (381, 538)]，两端对齐 [(0, 538), (1, 109)]（深色 / 高对比度的右对齐为 (13, 539), (380, 539)）。
- **动效验收**：TextBlock 在 WinUI 模板里没有过渡，本库也没有加。样张的响应式块在点击复选框后同时切换文本、字号（14 → 28 DIP）与强调色（常规 → 强调色）；探针在点击后逐帧采样并分类画面，四轮实测每次展开 / 收起 23–36 帧：旧外观 1–2 帧、新外观其余全部、其它状态 0 帧；首次采到新外观在 42–68 ms（发出点击到首次采样的延迟）。没有任何中间帧，反向收起与减少动效（展开 26 帧 68 ms，收起 23 帧 60 ms）同样如此；尺寸 265 × 28 px → 551 × 55 px。分主题（展开帧数 / 首次新外观 ms；收起帧数 / 首次新外观 ms）：light 36 / 42、34 / 43；dark 31 / 49、30 / 52；contrast 32 / 55（旧外观在前 2 帧）、26 / 55；reduced-motion 26 / 68、23 / 60。`trace.txt` 保存每帧的类别和时刻。
- **探针自身的失败样本与修正**：前三轮失败都不是控件缺陷——(1) `probe-2032` / `probe-2036`：`could not scroll the reactive TextBlock and its CheckBox into view`，因为滚轮消息在指针未移入客户区时不被窗口用于滚动，改为用 UIA 读到的样板节点位置来算滚动目标后通过；`probe-2040`：`NameError: name 'palette' is not defined` 是探针内辅助函数的笔误；`probe-2043`：`'Selectable text: ...' appeared at most 0 times as a Text node, expected 1`，原因是 UIA 枚举在滚动后瞬间只返回可见行的一部分，把 `check_tree` 改为最多三轮重新滚到顶枚举、签名稳定后再判定，之后四轮均通过；(2) 最终代码重新构建后再跑四轮，light 在展开之后的 `reveal(probe, EXPAND, 1, role='CheckBox')` 上重试 60 轮后报 `could not scroll 1 × 'Expand text' into view`（`smoke_text_block.py` 的 `check_reactive`；该次 `app.log` 为空，展开的帧与像素断言已经通过）。该样张单独复跑 4 次（一次带逐轮跟踪）均通过，未再复现，根因未能定位；据此把 `reveal` 收紧为只在连续两次 UIA 快照给出相同坐标后才据其转向、每次滚轮最多 12 格，并据此重跑四轮通过（记录写的是最后这次通过的四轮）。这些失败证明角色 / 名称断言不是空断言；像素阈值本身没有做「故意破坏实现」的变异验证。
- **工程检查**：`cargo fmt --all --check` 0；`cargo clippy --workspace --all-targets --locked -- -D warnings` 0；`cargo test --workspace --locked` 0（库 113 项，含 11 项 TextBlock 纯函数；showcase 0 项；文档测试 4 通过、2 个 TextBlock 示例 `ignore`）；`cargo build --workspace --bins --locked` 0；`cargo deny --offline --locked check` 0（advisories / bans / licenses / sources 全 ok，有重复依赖与撤回提示）；`RUSTDOCFLAGS=-D warnings` 下用 rustup 1.98.0 的 `cargo doc --workspace --no-deps --locked --offline --target-dir target/text-block-notes/doc-target` 0（前一次默认 target 的 `cargo doc` 停在 showcase 的 rustdoc 阶段约 4 分钟无进展后终止，与 NumberBox 记录里的环境现象一致）。日志在 `target/text-block-notes/{clippy,test,doc,doc-fallback,build,deny,probe-final}.log`。
- **限制**：只在 Windows 11 26300 / 150% DPI / Segoe UI 下运行；高对比度用的是 `FluentTheme::with_high_contrast_preview()` 配色而不是系统高对比度主题，减少动效是 `--reduced-motion` 预览标志；没有在真实 Windows 10、其他 DPI、触控或 macOS 上验证。探针通过投递的窗口消息和 UIA 输入工作，不覆盖真实指针移动、键盘选择、复制与右键菜单；没有对系统级屏幕阅读器做端到端朗读验证。`WrapWholeWords`、`WordEllipsis`、无 `Inlines` / `Oblique` 等差别记在[组件说明](controls/text-block.md#已知偏差)。
- **评审修正（最终代码与最终证据，2026-12-22；取代上文的计数与数值）**：独立评审指出三处继承 / 计数问题，均已修正并重新验证。
  - `NoWrap` 与 `MaxLines`：原实现把 `NoWrap` 一律折算成 1 行，显式换行在 `MaxLines=2` 或 `0` 时会被丢掉。现在 `effective_line_count(wrapping, max_lines, has_explicit_break)` 只在 `NoWrap` 且没有显式换行（`\n`、`\r`、`\u{2029}`）时返回 `1`，其余情况把 `max_lines` 原样交给 NSH（`0` = 不限）；是否含显式换行在布局时从响应式文本读取，文本变化时重新判定。NSH 0.9.0 不能同时做到「多行硬行计数」与「禁折行 + 槽位截断」：含显式换行的 `NoWrap` 在 `max_lines` 为正时超长硬行会按词折行，`max_lines == 0` 时按自然宽度排版、不在槽位边缘截断，已写入[已知偏差](controls/text-block.md#已知偏差)。纯函数单元测试 12 项（`src/controls/text_block.rs`）。
  - `FontStyle::Normal` 与 `selectable(false)`：NSH 的 `italic()` / `select_text()` 只设置不清除，改为 `.app_class(Some("not-italic".into()))` 写 `font-style: normal`、`.select_none()` 写 `user-select: none`，于是斜体祖先里的 Normal 块恢复正体，可选父视图里的 `selectable(false)` 块不参与分组拖动。
  - 样张新增：`NoWrap` + 显式换行的三块（`MaxLines` 不限 / 2 / 1，均 `CharacterEllipsis`）；斜体父视图中并排的 `FontStyle::Normal` 与 `Italic` 两行样张；可选父视图里的 `selectable(true)`（带 `selection_color`）与 `selectable(false)` 两块。
  - 原生探针（最终代码）：`python scripts\windows\smoke_text_block.py --exe target\debug\text_block.exe --out target\text-block-probe` 四轮通过，日志 `target/text-block-notes/probe-2215.log`（尾部 `TextBlock specimen: roles, wrap/trim, formatting, padding, selection, alignment, reactive frames and themes passed`），截图与 `trace.txt` 在 `target/text-block-probe/<主题>/`。实测：样式高度、宽度、字距、强调色、对齐不变（右对齐 light (14, 538), (381, 538)，dark / contrast (13, 539), (380, 539)）；显式换行三块高度 84 / 55 / 28 px（light / dark / contrast 相同），后两块末行有省略号，宽度都不超过 340 DIP 列；单行 `NoWrap` 省略号 / 裁剪右端仍为 501 / 509 px。字重（墨迹像素 / 文字框面积）：light 0.154 / 0.189 / 0.233，dark 0.195 / 0.222 / 0.263，contrast 0.196 / 0.224 / 0.265（较上一轮 ±0.004 的栅格化取样波动，次序不变）。斜体父视图：正体笔画右缘斜率 -0.000 px/px，斜体 +0.147（light）/ +0.150（dark、contrast）；阈值 |斜率| ≤ 0.04 与 ≥ 0.09。内边距盒 202 × 64 px，留白（左 / 右 / 上 / 下）light 37 / 22 / 19 / 21，dark / contrast 37 / 21 / 19 / 21。选择：单块拖动暖色像素 0 → 11025（light）/ 10374（dark、contrast），主色带不变；分组样张在 `selectable(false)` 块上拖动 0 像素且不泄漏，可选块拖动暖色 6799（light）/ 6368（dark、contrast），拖动前为 0（该样张的父视图用暖色 `selection_color`，所以分组选择在浅色与高对比度下都计入暖色）。UIA：滚动枚举 69 个不同 Text 名称，全部启用且不可聚焦，34 个样例节点名称完整，显式换行样张的名称也按完整内容出现。动效：无中间帧的结论不变；逐主题（展开帧数 / 旧 / 新 / 其它 / 首次新外观 ms；收起同）light 23/1/22/0/66、24/1/23/0/73；dark 23/1/22/0/65、24/1/23/0/67；contrast 22/1/21/0/60、24/1/23/0/59；reduced-motion 21/1/20/0/74、22/1/21/0/77。
  - 最终工程检查：`cargo fmt --all --check` 0；`cargo clippy --workspace --all-targets --locked -- -D warnings` 0；`cargo test --workspace --locked` 0（库 114 项，含 12 项 TextBlock；文档测试 4 通过、2 个示例 `ignore`）；`cargo build --workspace --bins --locked` 0；`cargo deny --offline --locked check` 0；`RUSTDOCFLAGS=-D warnings cargo doc -p fluent-nsh --no-deps --locked --offline` 0。整 workspace 的 `cargo doc --workspace --no-deps --locked --offline` 这次仍停在 showcase 的 rustdoc 阶段（`doc.log` 显示两个 crate 都已开始文档化，约 5.5 分钟无进展后终止，未得到退出码；与首次记录的同类环境现象一致），库本身的文档检查退出 0。日志 `target/text-block-notes/{fmt,clippy,test,build,deny,doc,doc-lib,probe-2215}.log`。
- **复核后的限制**：与上面的限制相同；新增的样式重置与分组选择只在 Windows 11 / 150% DPI / Segoe UI 的 light、dark、高对比度预览与减少动效预览下用像素计数验证，未在真实系统高对比度或其它 DPI 上复测。

<a id="textbox"></a>

## 2026-12-22 · TextBox

新控件，基线 `f27be0b`（合并 TextBlock 之后）加本工作树变更。环境：Windows 11 x64 26300.10251、150% DPI、Segoe UI、NSH 0.9.0 Windows Canvas、rustc 1.98.0、Python 3.14.7。新增 [`src/controls/text_box.rs`](../src/controls/text_box.rs)、[`docs/controls/text-box.md`](controls/text-box.md)、[`showcase/src/bin/text_box.rs`](../showcase/src/bin/text_box.rs)；修改[共享输入外壳](../src/controls/text_field.rs)（排版参数、单行高度公式、按钮列宽、清空列的拉伸模式）、[控件入口](../src/controls.rs)的导出、三个既有输入控件对共享外壳的调用，以及双语 README、子系统导航与本记录。

- **上游依据**：TextBox [类文档](https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.textbox?view=windows-app-sdk-2.0)（属性默认值、`MaxLength` 按 Unicode 标量值、`CharacterSpacing` 以 1/1000 em 为单位、`SelectionHighlightColor`）、[`TextBox_themeresources.xaml` 快照 `144a053`](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/TextBox_themeresources.xaml)（`TextControlThemeMinWidth` 64、`TextControlThemePadding` 5/10/6/6、`TextControlDeleteButton` 宽 30 与 `Margin="0,4,4,4"`、标题 14 DIP / 下间距 8）、[WinUI Gallery `TextBoxPage.xaml` 快照 `6da9e3a`](https://github.com/microsoft/WinUI-Gallery/blob/6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a/WinUIGallery/Samples/TextBox/TextBoxPage.xaml)（样张复刻的四个用例）。单行字段高度按模板的行高公式 `max(32, 13 + 4/3 × FontSize)` 计算，14 DIP 得 32、24 DIP 得 45；多行在模板纵向留白 5 / 6 DIP 上加内容高度。
- **实现**：公开 `fluent_text_box(header, text, TextBoxSettings, change)`，`TextBoxSettings` 提供 `placeholder`、`multiline`、`max_length`、`readonly`、`disabled`、`spell_check`、`selection_color`、`font_size`、`font_family`、`font_style`（另有 `italic`）、`character_spacing`、`foreground`、`min_width`。字段复用共享 `text_field`：静止渐变环、聚焦底部 2 DIP 强调色、组焦点与原生编辑器行为不变，`text_field` 新增 `FieldText` 排版参数与 `multiline` 形参，清空列按模板 30 DIP 宽、右 4 DIP、悬停留白 4 DIP。清空按钮只在可用、已聚焦、非只读且非空时出现（后续修正扩为聚焦或悬停），点击后重新把焦点交回编辑器；`max_length` 的 0 映射为原生无限值；选中文本前景在设置高亮色时改用 `on_accent`。纯函数与 Prop 单元测试 5 项（`clear_available`、`effective_max_length`、默认值、构建器、`single_line_height`），其中需要响应式运行时的断言在 `Runtime::default().enter()` 内执行。
- **非交互检查（本轮全部证据）**：`cargo fmt --all --check` 0；`cargo clippy --workspace --all-targets --locked -- -D warnings` 0；`cargo test --workspace --locked` 0（库 127 项，其中 TextBox 5 项；样张 1；文档测试 4 通过、2 个示例 `ignore`）；`cargo build --workspace --bins --locked` 0；`cargo deny --offline --locked check` 0（advisories / bans / licenses / sources 全 ok，撤回类提示同前）；`RUSTDOCFLAGS=-D warnings cargo doc -p fluent-nsh --no-deps --locked --offline` 0；`python -m unittest discover -s scripts\windows -p "test_*.py"` 9 项通过。日志在 `target/text-box-notes/{fmt,clippy,test,build,deny,doc-lib,py-tests}.log`。整 workspace 的 rustdoc 未运行（前几个控件的记录显示它会在 showcase 的 rustdoc 阶段停住），只验证了库。
- **未运行原生探针**：按用户「不要占用鼠标 / 键盘」的要求，本轮没有启动样张窗口、没有投递窗口消息或系统输入，也没有截取控件画面。因此**本控件没有原生像素、UIA、焦点顺序或四种外观的实测证据**；几何与配色结论只来自模板数值、共享字段已有的原生基线（PasswordBox / NumberBox / TextBlock 记录中的 32 DIP 字段与 150% DPI 像素）和纯函数单测。样张已按 Gallery 的四个用例排好（含 24 DIP / Arial / 斜体 / 字距 200 / 前景色、多行加绿色选中高亮），可用 `cargo run -p fluent-nsh-showcase --bin text_box --locked` 人工复核。
- **动效验收**：WinUI TextBox 模板没有为字段或删除按钮声明 Storyboard / ThemeTransition / BrushTransition，本实现同样只使用共享字段的聚焦底边与按钮的即时状态色，`--reduced-motion` 走同一路径；因为未运行原生探针，这一项没有帧条带或截图像素证据，只声明实现里没有补间。
- **限制与未验证项**：多行字段随内容增长而不是像模板那样由固定 `Height` / `MaxHeight` 加内部滚动约束，继承的 `text_field` 也没有在原生层验证过 24 DIP 等大字号下的垂直居中；`CharacterSpacing` 用固定点偏移近似，不改每个字形的推进量；`IsSpellCheckEnabled` 只控制原生自动更正，没有波浪线与建议菜单；不提供 `AcceptsTab`、`Description`、`TextChanging` / `BeforeTextChanging` 取消委托与撤销历史。未测 macOS、150% 以外的 DPI、真实系统高对比度、触控、输入法与屏幕阅读器。

### 后续修正（2026-12-23，按样张反馈订正）

- **反馈与首轮误判**：用户指出「只读 TextBox 悬停时应变黑（见参考截图），当前仍是原来的蓝色」。首轮把这句误读成「悬停变黑是缺陷」，反而把 `foreground` 固化成解析样式里的固定色，让悬停保持蓝色，并且只核对了静止帧就宣称修复——这是错的：需求是模板行为，悬停要从调用方颜色切到主题墨色。
- **机制**：模板 `PointerOver` / `Focused` 把 `ContentElement.Foreground` 换成 `TextControlForegroundPointerOver` / `TextControlForegroundFocused`（浅色都是 `TextFillColorPrimary`，即墨色），`Disabled` 换成 `...Disabled`。NSH 原生编辑器在 `config()` 发现 `old.style != config.style` 后调用 `apply_formats()`（`nsh-platform-windows` `text_input.rs:2392`、`2413`），所以逐帧闭包返回新颜色会触发重绘，不需要固化颜色。
- **实现**：`text_field` 的 `text_color` 闭包按模板状态取色：禁用 → `disabled_text`；聚焦且全选 → `on_accent`；聚焦或悬停 → `ink`（覆盖调用方 `foreground`）；静止 → 调用方 `foreground`，`None` 用 `ink`。悬停由共享外壳在 `on_mouse_enter` / `on_mouse_leave` 维护的 `hovered` 信号提供；清空按钮可见条件从「聚焦」扩为「聚焦或指针悬停」，对应模板 `ButtonVisible`。
- **证据（无系统输入）**：150% DPI、`PrintWindow(PW_RENDERFULLCONTENT)` 抓帧，未投递鼠标或键盘事件。构建期探针（临时加入、提交前删除）把 `hovered` 置真：只读样张文字为 `(26,26,26)`、2461 像素（[hover-ink.png](../target/text-box-notes/hover-ink.png)），与用户参考截图的墨色一致；探针关闭的静止帧仍为 `(81,120,190)`（[hover-probe.png](../target/text-box-notes/hover-probe.png)）。清空按钮：单行 [hover-probe2.png](../target/text-box-notes/hover-probe2.png)、多行换行三行且 X 垂直居中 [wrap-probe.png](../target/text-box-notes/wrap-probe.png)。抓图脚本 [`shot.py`](../target/text-box-notes/shot.py)；旧的 `capture.ps1` 在 PowerShell 7 下因 `System.Drawing.Common` 缺类型弃用。
- **未验证**：真实指针悬停没有实测（本会话不占用鼠标键盘；NSH 的悬停来自宿主 `GetCursorPos` 轮询加自身命中测试，`PostMessage` 的 `WM_MOUSEMOVE` 不生效）。同一命中路径的字段悬停填充在 NumberBox 原生探针里已实测（悬停时字段进入 `control_fill_hover`），但仍需一次真实悬停确认文字变色；`--probe` 夹具与四种外观截图未重跑。
- **换行动画**：模板中没有高度或换行相关的 Storyboard / `ThemeTransition`，全文唯一的 `DoubleAnimation` 是禁用态删除按钮 `Duration="0"` 的透明度切换；多行换行时字段高度即时变化，与当前实现一致，没有可复刻的补间。


<a id="richtextblock"></a>

## 2026-12-23 · RichTextBlock

新增只读富文本控件，分支 `RichTextBlock`。环境：Windows 11 x64 26300.10251、150% DPI、Segoe UI、NSH 0.9.0 Windows Canvas、rustc 1.98.0。新增 [`src/controls/rich_text_block.rs`](../src/controls/rich_text_block.rs)、[`docs/controls/rich-text-block.md`](controls/rich-text-block.md)、[`showcase/src/bin/rich_text_block.rs`](../showcase/src/bin/rich_text_block.rs)、[`scripts/windows/smoke_rich_text_block.py`](../scripts/windows/smoke_rich_text_block.py)；在 [`src/controls.rs`](../src/controls.rs) 导出公开类型和构造器，并把 [`text_block.rs`](../src/controls/text_block.rs) 的换行、截断、行高与字距纯函数改为 `pub(crate)` 复用（不改 TextBlock 行为）；更新双语 README 与子系统索引。

- **内容模型**：`RichText` → `RichParagraph` → `RichInline`（`Run` / 递归 `Span` / `Bold` / `Italic` / `Underline` / `Hyperlink` / `LineBreak` / `InlineUi`）。`RichRun` 与 `RichSpan` 接受 `RichTextStyle` 的继承式覆盖（字号、字重、斜体、字体族、静态自适应前景、字距、行高、下划线 / 删除线位集合）；文本是静态构建数据，块级属性由 `RichTextBlockSettings` 的 `Prop` / 计算值响应式驱动。`RichHyperlink::new(uri)` 与 `action(callback)` 分别表达导航和纯回调；`RichInline::ui` 提供 `InlineUIContainer` 式内嵌元素。
- **实现**：整个富文本块仍是一个 NSH 文本节点；段落和 `LineBreak` 作为硬换行，`InlineUi` 作为同一文本流里的子元素。块级 `FontSize`、`Foreground`、`FontFamily`、`TextTrimming`、`MaxLines`、`LineHeight`、`CharacterSpacing`、`TextIndent`、`Padding` 与 `SelectionHighlightColor` 更新到同一原生文本节点；`FontStyle::Normal` 用显式 `not-italic`，默认 `selectable(false)` 用 `select_none`，避免从祖先继承。链接使用主题 hyperlink 静止 / 悬停 / 按下色、下划线和 `Link` 角色，并在导航前执行回调。没有新增画面补间或动画。
- **已知偏差**：所有段落共享一个排版节点，段落对齐／缩进／margin 与逐段布局不独立，块级 `alignment` 作用于全块；无 `RichTextBlockOverflow`、`OverflowContentTarget`、`Columns` 等高级属性；`WrapWholeWords` 等同 `Wrap`，`WordEllipsis` 沿用 TextBlock 的字符省略号近似；`CharacterSpacing` 为固定点偏移近似。完整列表见[组件说明](controls/rich-text-block.md#已知偏差)。
- **纯函数单测（6 项）**：装饰位集合、裸默认值、构建器全属性、`plain_text()` 对多段／嵌套 span／链接／内嵌 UI 的投影、字符串到段落、多段与 run / `LineBreak` 的显式换行检测。`cargo test --workspace --locked`：库 133 通过（含本次 6 项），showcase 1，文档测试 4 通过 / 3 ignored（新示例为 `ignore`）。
- **非交互原生探针（不占用鼠标／键盘）**：`python scripts/windows/smoke_rich_text_block.py --exe target/debug/rich_text_block.exe --out target/rich-text-block-probe` 通过（退出 0）。探针仅投递窗口消息，并用 `PrintWindow(PW_RENDERFULLCONTENT)` 与 UIA 读回，不移动系统指针。四种外观（150% DPI）：light 1350×1230、614 色、蓝色像素 20866、背景 (243,243,243)；dark 639 色、蓝色像素 19410、背景 (32,32,32)；high-contrast-preview 605 色、蓝色像素 12975、背景 (0,0,0)；reduced-motion 与 light 同为 614 色、20866 蓝像素。UIA 找到 Dark theme、Large type、Accent text、Limit to 3 lines、Count link 与 state 行；投递点击后 state 从 16→24、accent false→true、limited false→true 并逐项还原，像素核对字号切换与强调色重绘；顶层动作文本的单次点击得到链接回调计数 1。日志 `target/rich-text-block-notes/probe.log`。
- **动效验收（独立）**：本控件及样张没有进场、按压缩放、高度或颜色渐变动画，只有链接主题状态色和响应式属性驱动的即时重绘；`--reduced-motion` 走同一路径。本项没有可采样的过渡帧条带，也没有以“补间已验证”作结论。
- **审核反馈修复（跨类型替换）**：审核 `d7521a0` 复现两处问题——段落中间的行内公式替换为块级公式时 `NodeSelection::new` 在替换前的位置找不到节点而 panic（`a node after a node selection's position`），段首替换后则把正文段落当成选区（继续删除会误删正文）。根因是替换后仍拿替换前的 `from` 建节点选区，而块级替换会拆分段落并移动节点：实测 `abc` 中位置 2 的行内公式换成块级后文档为 `p("a")` / `mathBlock@3` / `p("bc")`，`mapping.map(2,-1)` 仍为 2，映射本身给不出块的位置。修复：`rich_edit_replace_math` 取 transaction mapping 的改动区间 `[map(from,-1), map(to,1))`，在**新文档**里用 `formula_between` 找该区间内的公式节点，再用真实位置重建选区——块级公式整枚选中，行内公式留插入点；两种转换方向交给 `Transform` 的节点语义（行内→块级拆分段落，块级→行内自动包进段落）。新增 4 项回归测试覆盖中间 / 段首的行内→块级、块级→行内与单步撤销，探针同步加了这段。
- **限制与未验证**：通过 `PostMessage` 点击 NSH 嵌套 inline span（包括两种 `RichHyperlink` 与一个最小 `Text::on_press` 探针）未观察到激活，因此原生探针只断言这些链接确实以独立蓝色描画，不断言其被指针对话命中；顶层文本 `on_press` 可正常触发。没有用系统指针或键盘验证链接的 UIA Invoke、Tab + Enter/Space、悬停色，也没有验证真实系统高对比度、macOS、其他 DPI、触控、输入法或屏幕阅读器。本控件是只读排版，不做文本编辑。
- **工程检查（最终代码）**：`cargo fmt --all --check` 0；`cargo clippy --workspace --all-targets --locked -- -D warnings` 0；`cargo test --workspace --locked` 0；`cargo build --workspace --bins --locked` 0；`RUSTDOCFLAGS=-D warnings cargo doc -p fluent-nsh --no-deps --locked --offline` 0。日志在 `target/rich-text-block-notes/{fmt,clippy,workspace-test,build,doc,probe}.log`。未运行 `cargo deny` 与 workspace `cargo doc`。

<a id="ratingcontrol"></a>

## 2026-12-24 · RatingControl

新控件，分支 `RatingControl`，基线 `0c9f618`（合并 RichTextBlock 之后）加本工作树变更。环境：Windows 11 x64 26300.10251、150% DPI、Segoe UI、NSH 0.9.0 Windows Canvas、rustc 1.98.0、Python 3.14.7、Pillow 13.0.0。证据目录为本地 `target/windows-rating-control/`。

- **上游依据**：`RatingControl.cpp` 的 `StampOutRatingItems` / `UpdateRatingItemsAppearance` / `ApplyScaleExpressionAnimation` / `SetRatingTo` / `ChangeRatingBy` 与指针、键盘处理，配合 `RatingControl.xaml` 的六态 `CommonStates`、`RatingControl_themeresources.xaml` 的主题色和字形模板。常量取 `c_scaleAnimationCenterPointXValue` 16、`c_captionSpacing` 12、`c_mouseOverScale` 0.8、`c_touchOverScale` 1.0 只出现在那个恒定取到下限的缩放表达式里，不参与实际绘制；`c_noPointerOverMagicNumber` -100 是焦点哨兵。
- **实现**：公开 `fluent_rating_control(caption, value, RatingControlSettings, change)`。星形是两层叠放：底层轮廓用 `UnselectedForeground`，上层填充按 `16 * min(max(value - i, 0), 1)` 裁剪后只画选中的部分，所以 `3.5` 得到三颗满星和一颗半星。星心按 `ActualRatingFontSize + ItemSpacing` 排布，每颗星恒定画在 `REST_SCALE = 0.5`。
- **纯函数单测（14 项）**：星心节距、五星行宽 112 DIP、字形盒外挂 8 DIP、**缩放表达式在 WinUI 3 的恒定焦点下对每颗星都取到下限**、分数值只填一颗星的一部分、按键整星步进并停在最大值、按下值星清除而 `IsClearEnabled=false` 停在第一颗星、值的 `-1` 哨兵与区间收敛、状态矩阵、高对比度的系统画笔映射、指针预览的整星取整与越界钳制（含悬停未清而焦点落到 `-100` 时算出负填充的那个顺序）、**释放点换算（含左侧越界得负值并钳到清除 / 第一颗星）**、触摸抬起结束预览而按住拖动保持、取消的触摸不提交。
- **原生探针（不占用鼠标键盘）**：`python -m unittest` 之外的四套渲染由 `python scripts/windows/smoke_rating_control.py` 驱动，浅色、深色、高对比度预览与减少动效各一帧并逐行裁切，末尾打印 `RatingControl specimen: geometry, states, pointer, drag, keyboard and guard passed`。所有输入都用 `PostMessageW` 投递，运行期间不调用 `SetCursorPos`、`mouse_event`、`SetWindowPos`，既不移动真实指针，也不搬动窗口、不激活窗口。
- **样张设置页（追加）**：样张顶部加了 `Dark theme` 开关（浅色 / 深色，`--high-contrast-preview` 下禁用），占位行下方加了驱动 `PlaceholderValue` 的滑块（`0..5`、步长 `0.5`、初值 `2.5`，无标题的占位行仍保持空名，滑块标题为 `Placeholder slider`），最后一行加了 `IsClearEnabled` 复选框（默认未勾选，维持原先「拖出停在一颗星」的样张状态）。探针新增 `check_settings`：经 UI Automation `focus` 滑块后投 `End` / `Home`，读数 `PlaceholderValue: 5.0` / `0.0`，并用 `TextFillColorPrimary` 墨迹确认五格全填与全空，再五次 `Right` 回到 `2.5`；`toggle IsClearEnabled` 后同一次拖出把 `Locked` 从 `3.00` 清成 `not set`，取消勾选后拖出回到 `1.00`；`toggle Dark theme` 后页面底色在 `#F3F3F3` 与 `#202020` 之间往返并恢复。加入开关与滑块后行位置出现 0.5 px 的小数偏移，UIA 取整使一行高读作 47 px，`check_geometry` 的行高断言因此改为与 `ROW_HEIGHT * scale` 相差不超过 1 px（32 DIP 的几何值未变）。本轮只在样张与探针层改动，控件源码未动；重跑 `python scripts/windows/smoke_rating_control.py` 四套渲染全过（浅色、深色、高对比度、减少动效）。
- **几何**：星带的 UIA 盒在 150% DPI 下为 168×48 物理像素，即 112×32 DIP（`CalculateActualRatingWidth` 与模板 `Height="32"`）；星心节距 36 物理像素，即 24 DIP（`ActualRatingFontSize` 16 加 `ItemSpacing` 8）；第五颗星的星心加半个星形正好落在星带右沿，首尾字形盒各外挂 8 DIP（模板 `Margin="-8,-8,0,0"`）。
- **配色**：浅色选中星 `#0067C0`（`AccentFillColorDefault`）、未选中轮廓 `#9E000000`（`TextFillColorSecondary`）、占位 `#E4000000`（`TextFillColorPrimary`，实测读作 `(20, 20, 20)`）；深色选中星 `#4CC2FF`；高对比度选中星 `Highlight` 的 `#FFFF00`、未选中 `ButtonText` 的亮色。四个渲染都由像素断言核对，见 `light.png`、`dark.png`、`contrast.png`、`reduced-motion.png`。
- **交互**：**释放**时按 `ceil(x / 星带宽 * MaxRating)` 提交并回调一次 `Change`（`x` 是释放点、不减首星偏移）；从第三颗星拖到第五颗星释放得 5.00，从第五拖到第二得 2.00，垂直拖出 40 px 仍按释放点得 4.00；向左拖出星带释放得负值，可清除的行回到「未评级」，`IsClearEnabled=false` 行停在一颗星；每次操作只提交一次（`Changes` 只加一）。`3.5` 时第一次按键先取整；满值后再按右方向键保持 5 不绕回；`End` 填满、`Home` 清空；按下已是满值的第五颗星清除到「未评级」并让 UIA 范围值回到 0，未评级时再按同一颗星改为评到 5。
- **两处按上游行为修正的绑定**：模板把指针处理器绑在只含星形的 `RatingBackgroundStackPanel` 上，标题是同级的不可命中 `TextBlock`，因此本实现把整组指针事件绑在星带而不是整行——否则点在标题上也会改值。探针的 `check_caption` 专门守这一条。
- **审核后重做提交来源（2026-12-24 第二轮）**：上一轮的提交点在 `on_press_up`，审核指出两处 P1，均已在 NSH 源码层面复核并修复。其一，指针移动超过 10 DIP（`PRESS_SLOP`）时 NSH 取消 Press 并当场发 `PressUp`，从第一颗星慢拖到第五颗星会在途中用中途位置提交（首次复现正是旧二进制读到 `4.00` 而不是 `5.00`）。其二，捕获丢失时 NSH 仍为取消的手势发 `PressUp`，取消被当成正常评分。改法是**删除两个 press 处理，提交统一到 `on_touch` 的 `TouchPhase::End`**：`up()` 在收尾前把指针位置写成释放点并 `report(TouchPhase::End)`，`location` 由 `to_root().unproject()` 换回该视图坐标，因此释放点、包括拖出星带的负坐标都会送到；`Cancel`（鼠标捕获丢失也走这里）只清状态。同时 `Hover::leave` 在 `held` 时不结束预览（对应 XAML 捕获期间保持 `PointerOver`），`Hover::release` 区分鼠标（释放后仍悬停）与触摸（结束预览）。原单测重写为 `a_lifted_touch_ends_the_preview_a_held_drag_keeps`，组件单测仍为 14 项并全部通过。
- **两处 P1 的回归证据（探针）**：`drag()` 改为按约 3 DIP 一步的多点 `WM_MOUSEMOVE`（wparam=1）模拟真实慢拖，`check_drag` 断言从第三颗星拖到第五颗星提交 `5.00` 且 `Changes` 只加 1；新增 `check_cancel` 在星带内按下不动后投递 `WM_CAPTURECHANGED`（0x0215），断言值、`Changes` 都不变，随后补发的 `WM_LBUTTONUP` 也不提交，最后再正常按第四颗星得 `4.00`（未卡死）。旧二进制（2026-12-24 14:13 构建，仍是 `on_press_up`）在 `check_drag` 上失败于 `Value never read '5.00', it read '4.00'`，重建后四套渲染全过并打印 `RatingControl specimen: geometry, states, pointer, drag, keyboard and guard passed`。**注意探针不重建样张**，必须显式 `cargo build -p fluent-nsh-showcase --bin rating_control`，否则跑的是上一次的二进制——本轮第一次失败就是这个原因。
- **工程检查（第二轮最终代码）**：`cargo fmt --all --check` 0；`cargo clippy --workspace --all-targets --locked -- -D warnings` 0（首次因 Cargo 共享目标目录清理报错后重跑通过）；`cargo test --workspace --locked` 0（库 147 项、含 RatingControl 14 项；文档测试 4 通过 3 忽略）；`cargo build --workspace --bins --locked` 0；`RUSTDOCFLAGS=-D warnings cargo doc -p fluent-nsh --no-deps --locked` 0；`cargo deny --locked check` 0（`advisories ok, bans ok, licenses ok, sources ok`）；`git diff --check` 0。工作区 `cargo doc --workspace` 仍卡在之前记录的 showcase bin 阶段，5 分钟后手动终止，未计入通过。
- **两处评审后按上游订正的行为**：一是 `is_read_only(true)` 一并拦住方向键与 `Home` / `End`——上游 `OnKeyDown` 与每个指针处理器都先查 `!IsReadOnly()`，此前按键路径漏了这一层，只读的「平均分」行按 `Home` / `End` 仍会发请求；`nudge` 与 `jump` 共用同一个守卫，删除守卫的负向对照见下一条。二是触摸抬起结束预览——`TouchPhase::End` 早于 press 事件，原先只在 press 里清悬停，抬指后焦点留在 `-100`，`ceil` 出负填充把整行星裁空。
- **只读守卫的负向对照**：临时删掉守卫后重建样张，只跑 `check_read_only`，读数从 `4.25 (0 requests)` 变成 `4.25 (2 requests)`（`Home` 与 `End` 各发一次请求）并让断言失败；恢复守卫后回到 `4.25 (0 requests)` 并通过。说明这条检查确实能抓到原来的漏洞，不是恒真断言。
- **探针遇到并绕过的平台限制**：投递 `WM_MOUSELEAVE` 不能让星带收尾，NSH Windows 的离开判定在 `chrome.rs` 里用 `GetCursorPos` 与 `WindowFromPoint` 复查真实指针，按下期间（`held()`）还会直接跳过；所以 `clear_hover` 改为把指针投到同一窗口的标题上，靠星带自己的 `on_mouse_leave` 落位。
- **动效验收（独立，结论是没有动效）**：上一版按 `ControlFastAnimationDuration` 给星形补间 `167 ms`，并声称「指针下的星从 0.5 补到 0.8」。核对上游后这是错的：`starsScaleFocalPoint` 只在构造（`RatingControl.cpp:114`）与 `PointerExitedImpl`（`:902`、`:1173`）被写成 `c_noPointerOverMagicNumber = -100`，**指针移动的回调从不写它**（`:842-857` 只写 `m_mousePercentage`），所以 WinUI 3 里表达式恒等于下限 `0.5`，星永远以 16 DIP 绘制；有放大的是 WinUI 2（`dev` 分支第 769 行写焦点）。本项目基准是 WinUI 3，因此删掉补间与缩放表达式求值，改为常量 `REST_SCALE`。探针据此断言的是「没有会变的东西」：静止帧与其后 `0.25 s` 的帧逐像素相同、星带墨迹高度 `22 px` 不变、悬停不提交值也不改变 UIA 行尺寸，`--reduced-motion` 与常规渲染一样稳定。填充比例（`Clip`）在两种模式下都不补间，与上游 `UpdateRatingItemsAppearance` 一致。
- **悬停像素证据的边界（已降低断言强度，理由在下）**：投递 `WM_MOUSEMOVE` 后平台立刻武装 `TrackMouseEvent(TME_LEAVE)`；真实指针不在窗口上时系统马上补 `WM_MOUSELEAVE`，预览被清掉。曾试过用 `SetWindowPos(HWND_TOPMOST, SWP_NOACTIVATE)` 把窗口移到静止指针下方来取得真实悬停，确实得到过 `[267,267,267,0,0]`（第三颗星填满、前三颗各 267 像素、被指星与静止满星同为 267 即没有放大、墨迹高度 22 px 不变）。但这个路线**已删除**，原因有三：移动后的样张在整段断言期间停在用户光标下，用户的下一次点击会落进样张（实测读到 `Value '3.00'` 而不是 `'2.00'`）；平台仍按真实指针重新推导，8 次连跑里出现过「第三颗星没填」（`[True, True, False, False, False]`）；窗口移动后紧随的键盘用例读不到值。原因在平台侧——悬停按真实指针推导，而探针不能移动真实指针。因此最终**不**把「悬停填满一颗星、不放大」作为像素断言，改为断言悬停不提交、不改变行尺寸、离开后回到静止像素，并把填满算术与 `0.5` 下限交给单元测试（`preview_value` / `every_star_draws_at_the_floor_of_a_focal_point_that_never_moves`）。这是有意降低的证据强度，不是没做过。
- **探针稳定性（第三轮）**：连跑多轮暴露的五类抖动全部与控件无关，逐条修掉后连续 **8 轮**全过。一是检查之间互相污染值——按在「值所在那颗星」会走清除分支，改为每项检查先用 `rate()` 把值按到位（已是目标值时先按别的星），14 处单点全换掉。二是 UIA 轮询 25 ms 一次太密，改 80 ms、超时 8 s。三是 UIA 会话被超时误杀（`RuntimeError: UI Automation session closed: tree`）——外层 `eventually` 临近截止时把已发出的读掐断、管道失同步，改为每调用用自己的截止时间。四是上面那条移窗路线整体删除。五是投递的 press 不激活窗口，键盘用例偶发「焦点丢给 press」，改为按键前显式 `focus` 再断言。最终 `python scripts/windows/smoke_rating_control.py` 连续 8 次运行全部通过（四种渲染各 `(1350, 960)`），随后只改注释与文档再连跑 3 次仍全过（累计 11 次）。
- **无障碍**：五行的 UIA 角色都是 `Slider`，浅色下依次读到 3.5、只读 4.25、未评级报 0、禁用 3、`No clear` 的 1.0，只读行的 `RangeValuePattern.IsReadOnly` 为 `True`。`SmallChange` / `LargeChange` 由 NSH 的 `(max - min) / 20` 与 `/ 5` 给出，与上游的 1.0 不同——上游 `SmallChange` 恒为 1.0；这是 NSH `Adjustable` 的统一映射，未在本轮改动。
- **工程检查（最终代码）**：`cargo fmt --all --check` 0；`cargo clippy --workspace --all-targets --locked -- -D warnings` 0；`cargo test --workspace --locked` 中核心库 147 项通过（含 14 项 RatingControl）、文档测试 4 项通过 3 项忽略；`cargo doc -p fluent-nsh --no-deps --locked` 与 `cargo doc -p fluent-nsh-showcase --lib --no-deps --locked` 均无警告；`cargo deny --locked check` 全部 ok；提交 `test(rating-control): make the specimen probe repeatable` 之后重跑 fmt / clippy / test / doc 仍全 0，`cargo deny --locked check` 这一次因 `RustSec/advisory-db` 拉取被重置（`Recv failure: Connection was reset`）未完成，该次改动只在探针与文档、未触及任何 `.rs`，上一轮结论沿用。
- **未生成的文档目标**：工作区级 `cargo doc --workspace` 会为 showcase 的每个 bin 生成文档，本机在 `Blocking waiting for file lock on fluent-nsh-showcase` 处一直不返回；对既有 `text_box` bin 单跑 `--bin` 同样复现，所以这不是本控件引入的问题，但**样张 bin 的 rustdoc 文档本轮没有生成**，也没有据此判断其文档注释质量。
- **限制与未验证**：星形用 Fluent System Icons 的 `star` 矢量代替 `RatingItemFontInfo` 的 `E735` / `E734` 字形，并把图标包的 `viewBox` 收到墨迹边界；`RatingItemImageInfo` 未实现；手柄的 A / B 提交与取消未实现；**没有取得官方 WinUI 3 Gallery 的运行截图**（本机无可运行的 WinUI 3 应用），「没有缩放动效、悬停只改填充」这一判断来自官方 `main` 分支 `RatingControl.cpp` 逐行核对，而不是运行对照；未复验其他 DPI、真实系统高对比度与减少动效开关、macOS 或远端 CI。文档测试的 3 项忽略与本次改动无关，沿用仓库既有状态。

<a id="richeditbox"></a>

## 2026-12-23 · RichEditBox

新增可编辑富文本控件，分支 `RichEditBox`，基线 `0c9f618fa16b94949d79ba99c53c7fd4a558ab34`。环境：Windows 11 x64 26300.10251、150% DPI、Segoe UI（只读探针另用 Arial）、NSH 0.9.0 Windows Canvas、rustc 1.98.0、cargo 1.102.0、Python 3.14.7。新增 [`src/controls/rich_edit_box.rs`](../src/controls/rich_edit_box.rs)、[`docs/controls/rich-edit-box.md`](controls/rich-edit-box.md)、[`showcase/src/bin/rich_edit_box.rs`](../showcase/src/bin/rich_edit_box.rs) 与 [`scripts/windows/smoke_rich_edit_box.py`](../scripts/windows/smoke_rich_edit_box.py)，由 [`src/controls.rs`](../src/controls.rs) 导出。根清单启用 `nsh-base` 的 `rich-editor` feature 并新增 `serde_json = "1"` 直接依赖；锁文件更新，`text_field.rs` 只把三个共享外壳项改为 `pub(super)`，未改 TextBox 行为。同步双语 README 与子系统索引。

- **实现与问题／结果**：之前没有 RichEditBox 实现；现在 `fluent_rich_edit_box` 在共享 NSH `EditorSession` 上提供 Fluent 标题（非空才显示，14 DIP / 行高 20 / 间隔 8）、圆角 4 DIP 外壳、占位符、`readonly` / `disabled`、选区高亮与主题节点 / mark 样式。会话直接是文档权威，`change` 通知选区、输入、命令与程序化替换等变更，不要求调用方写回字符串。`RichEditBoxSettings` 所有字段通过 `Prop` / 计算值响应；`placeholder`、`readonly`、`disabled`、`spell_check`、`selection_color`、`font_size`、`font_family`、`character_spacing`、`foreground`、`min_width`、`min_height` 的默认值、归一化与固定高度说明见规范。辅助入口维护纯文本段落 / 选区 / starter marks；更丰富的文档操作使用共享 `EditorSession`。
- **状态与外观**：外壳复用 TextBox 的 `field_outline`、渐变静止环与 2 DIP 聚焦底线；背景按禁用 → 聚焦 `surface` → 悬停 `control_fill_hover` → 静止 `control_fill` 解析。正文禁用用禁用色；悬停 / 聚焦按模板切主题墨色，静止才用调用方的 `foreground`。选区未指定时用当前主题 focus 色；指定具体 `Hsla` 时亮暗均保持该色。亮 / 暗 / 高对比度预览的调色板由共享外观路径提供，未新增第二个主题机制。
- **上游与动效核对（独立验收项）**：核对 [WinUI RichEditBox 概览](https://learn.microsoft.com/en-us/windows/apps/design/controls/rich-edit-box) 和固定快照 [`144a053` RichEditBox_themeresources.xaml](https://github.com/microsoft/microsoft-ui-xaml/blob/144a053ce9cff0862b425a468cf5621a22bc598c/controls/dev/CommonStyles/RichEditBox_themeresources.xaml)。模板的 PointerOver / Focused / Disabled Storyboards 均只有 `DiscreteObjectKeyFrame KeyTime="0"`，无补间或 `BrushTransition`；标题、背景、边框、占位符与文字为离散状态。本实现没有新增过渡动画；`--reduced-motion` 与 light 的布局和颜色一致（同为 412 色、背景 (243,243,243)、选区 925 像素），差异只允许闪烁光标的最多 8 个像素。未在本地渲染 WinUI 对照或取得 Gallery 快照，不能据此声称逐帧复刻。
- **选区修复（用户反馈跟进）**：提交后用户指出选中文字仍是黑色、画廊里 `toolbar` 末尾的 `r` 有一半在高亮外。原因是 NSH 0.9.0 的 `RichEditorStyles.selection` 只有高亮背景，`render.rs` 的 `selection_rects` 在文字下方画矩形，字形沿用正文墨色；最后一个字形的右侧 side bearing 又超出字形 advance。修复在 [`src/controls/rich_edit_box.rs`](../src/controls/rich_edit_box.rs)：给共享 `EditorSession` 注入私有 inline decoration 插件，只把选区范围渲染成 `text-[#…]` Tailwind 类（按高亮 `Hsla::readable_text()` 取白 / 黑，默认亮盘白字、暗盘黑字、自定义绿选区白字、高对比度黄选区黑字），并给高亮 part 加 1 DIP 同色 outline 补住边缘。插件按颜色键幂等替换，`rich_edit_set_text` 会保留它；文档 mark 不受影响。选中字形的墨色由插件决定，不再依赖主题的 `selection` 字段。
- **非交互原生探针（不占用系统鼠标／键盘）**：`python scripts/windows/smoke_rich_edit_box.py --exe target/debug/rich_edit_box.exe --out target/rich-edit-box-probe`，退出 0。只投递窗口消息，用 `PrintWindow(PW_RENDERFULLCONTENT)` 与 UIA 读回，日志 `target/rich-edit-box-notes/probe.log`。探针夹具包含共享会话输入、无标题占位符、Arial 24 DIP / 字距 200 / 自定义蓝字 / 绿色选区只读字段与响应式禁用 / 字号字段；动作是 Apply text、Clear text、Toggle bold、Disable、Enable、Font24、Font14。
  - **色与像素**：light / dark / high-contrast-preview / reduced-motion 截图均为 1230×1481（150% DPI，窗口逻辑 820×~988），分别 412 / 415 / 342 / 412 色；实体背景采样精确为 (243,243,243) / (32,32,32) / (0,0,0) / (243,243,243)。默认选区按盘为蓝 / 浅蓝 / 黄，采样计数均为 925；每个外观中自定义绿色选区 7699、蓝色前景 796。每个外观还断言高亮内的字形分别为白 / 黑反色，正文墨色像素为 0，高亮右边缘越过最后一列字形 2 px（探针 bbox 71..110，白字最多到 108）；绿色选区有 1159 个白字像素、右边缘余 8 px。探针核对背景、不同色数、精确色域阈值，并保留 [light](../target/rich-edit-box-probe/light.png) / [dark](../target/rich-edit-box-probe/dark.png) / [contrast](../target/rich-edit-box-probe/contrast.png) / [reduced-motion](../target/rich-edit-box-probe/reduced-motion.png) 抓图供目视复核。
  - **UIA 与已投递动作**：找到字段标题、占位符和无障碍名称，只读标志对只读 / 禁用字段为真，只读选区移动后原生长度超过 60 px；UIA `Value` 在该宿主为空，断言改用帮助文本 / 共享状态与图像。投递 Toggle bold 后状态 `probe calls = 1; text = "Rich editor probe\nSecond paragraph"; bold = true` 且选区文字加粗；Apply text 后 calls = 2、两行 `Programmatic text` / `Second line`、bold = false 并清格式；Clear text 后 calls = 3、空文本与占位符恢复。Disable 使输入与 Sized 字段 `readonly` 为真并灰化；Font24 改变字号后 input 顶部 208→228、Sized 字段 762→783；Enable 恢复可编辑；Font14 后顶部回到原值（容差 1 原生 px），最终截图与 Clear 后逐字节相同。逐帧证据：[bold](../target/rich-edit-box-probe/light-bold.png)、[applied](../target/rich-edit-box-probe/light-applied.png)、[cleared](../target/rich-edit-box-probe/light-cleared.png)、[disabled](../target/rich-edit-box-probe/light-disabled.png)、[24 DIP](../target/rich-edit-box-probe/light-enabled-24.png)、[restored](../target/rich-edit-box-probe/light-restored.png)。
  - **Gallery 布局与共享状态**：最终样张工具栏不使用会吞高度的 flex wrap，Bold / Italic / Underline / Strike / Code 在同一行且不遮标题；探针断言工具栏底部在 Document 标题顶部之前，Code 与底部 Font24 / Font14 都在客户区内。四个字段都有名称，帮助文本来自共享 session 内容；[亮色画廊](../target/rich-edit-box-probe/gallery-light.png) 1230×1481、287 色、背景 (243,243,243)，[暗色画廊](../target/rich-edit-box-probe/gallery-dark.png) 同尺寸、322 色、背景 (32,32,32)。UIA 找到 Dark theme 开关，投递点击亮→暗→亮通过；还检查只读、自定义字体 / 颜色 / 选区及响应式字体、禁用和实时状态。修复回归还在画廊里双击 `toolbar`：高亮 bbox (418,486,346,375)，其中 234 个白字像素、0 个正文墨色像素，高亮右缘与最后一个 `r` 的字形列齐平，句点仍在高亮外；抓图 [gallery-selected-word.png](../target/rich-edit-box-probe/gallery-selected-word.png)。[探针亮色交互截图](../target/rich-edit-box-probe/probe-light.png) 也供复核。
- **单测与回归**：`cargo test --workspace --locked --offline` 退出 0；库 143 项通过（含本次 10 项 RichEditBox：默认值、构建器、会话初始化、纯文本替换、选区与 mark、样式映射、归一化、选区文字色对比度、decoration 范围和插件幂等替换），showcase 1 项，doc-tests 4 通过 / 3 ignored，无失败。共享外壳仅放宽可见性，没有执行新的 TextBox 行为修改；完整 workspace 测试通过是回归依据。
- **限制与未验证**：文档权威是 `EditorSession`；未复制 WinUI `ITextDocument` / `ITextSelection` 全对象模型、完整块 / 列表 / 表格编辑、富剪贴板格式全覆盖、触控 / 输入法专项或屏幕阅读器朗读；`spell_check` 只映射自动更正，无拼写波浪线 / 建议菜单。`character_spacing` 为固定 DIP 点偏移；自定义选区不是亮暗资源对；高对比度为库内预览而非真实系统主题；未测 macOS、150% 外 DPI、真实鼠标键盘或 WinUI 并排截图。详见[组件说明的已知偏差](controls/rich-edit-box.md#已知偏差与未覆盖)。
- **工程检查（最终代码）**：`cargo fmt --all --check` 0；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 0；`cargo test --workspace --locked --offline` 0；`cargo build --workspace --bins --locked --offline` 0；`RUSTDOCFLAGS=-D warnings cargo doc -p fluent-nsh --no-deps --locked --offline` 0；`cargo deny --locked --offline check` 0（advisories / bans / licenses / sources ok；报告锁文件已有的重复版本、yanked 条目与两个未命中的 ignore advisory 警告，离线未刷新 advisory 数据库）。workspace `cargo doc --no-deps` 在 showcase 包文件锁处等待，已停止该任务，未把它列为通过。日志在 `target/rich-edit-box-notes/{clippy,workspace-test,build,doc-lib,deny,probe}.log`。

<a id="mathblock"></a>

## 2026-12-24 · MathBlock 与公式排版

为库新增原生数学排版：LaTeX 源码 → RaTeX 解析 → KaTeX 度量排版 → `skrifa` 字形轮廓 → NSH 画布，并在 MathBlock、RichTextBlock 行内、RichEditBox 公式节点三处复用同一套代码。分支 `RichEditBox`，基线 `5c9c36773ec82c924b850d1ad06711fe1aabdd1d`。环境：Windows 11 x64 26300.10251、150% DPI、Segoe UI（只读字段另用 Arial）、NSH 0.9.0 Windows Canvas、rustc 1.98.0、cargo 1.102.0、Python 3.14.7。

新增 [`src/math/`](../src/math)（`mod`、`error`、`expression`、`fonts`、`layout`、`cache`、`renderer`、`element`、`node`）、[`src/controls/math_block.rs`](../src/controls/math_block.rs)、[`docs/controls/math-block.md`](controls/math-block.md)、[`docs/subsystems/math-rendering.md`](subsystems/math-rendering.md)、[`showcase/src/bin/math_block.rs`](../showcase/src/bin/math_block.rs)、[`scripts/windows/smoke_math_block.py`](../scripts/windows/smoke_math_block.py)；修改 [`src/controls/rich_text_block.rs`](../src/controls/rich_text_block.rs)（`RichInline::Math`）、[`src/controls/rich_edit_box.rs`](../src/controls/rich_edit_box.rs)（公式节点、节点视图、编辑入口）、[`src/controls.rs`](../src/controls.rs)、[`src/lib.rs`](../src/lib.rs) 与双语 README、子系统索引。根清单把 `nsh-base` 的 feature 扩为 `["math", "rich-editor"]`，新增 `ratex-parser` / `ratex-layout` / `ratex-types` / `ratex-font` 0.1.15、`skrifa` 0.44、`zstd` 0.14 直接依赖；锁文件随之更新。

- **引擎选择（实测）**：先在临时 crate `target/mathprobe-nsh` 里用 `nsh-base` 的 `math` feature + `ratex-*` 跑通 `E = mc^2`，离线首次编译 55.16 s，得到 `width 3.84 / height 0.86` em 的布局；对照方案 Typst 0.15.1 + typst-svg 的首个 `cargo build --release` 耗时 170 579 ms 且编译失败（API 已改为 `World::file(FileId)`、`VirtualPath::new` 返回 `Result`、`today(Option<Duration>)`、`Library::builder` 需 `LibraryExt`），并且 Typst 用 `$ frac(1,x) $` 而非 LaTeX。结论：选 RaTeX（LaTeX 输入、KaTeX 度量），不用 Typst，也不用 WebView / 在线服务 / TeX Live。
- **实现与问题／结果**：`src/math/layout.rs` 的 `typeset` 把解析、`ratex_layout::layout`、`validate_layout` 与 `to_display_list` 串成一次调用，`place` 只按字号缩放 em 盒；行内盒以 `MATH_AXIS = 0.25em` 中置、上下各留 `OVERSHOOT = 0.05em`，块级盒按 `above + below` 高。`src/math/renderer.rs` 遍历 `DisplayItem::{GlyphPath,Line,Rect,Path}`，用 `skrifa` 的 `OutlinePen` 把字体单位映射到点坐标，TeX 默认黑映射为 `SvgPaint::CurrentColor` 以继承文字色。`src/math/fonts.rs` 解 `nsh_base::MATH_FONTS`（230 782 字节 zstd）得 19 个 KaTeX 字体面并在进程内缓存。`src/math/cache.rs` 两级线程内 LRU（各 128 项）。`src/math/element.rs` 是 MathBlock / RichTextBlock / 节点视图共用的元素构造。
- **控件**：`fluent_math_block(expression, settings)`，`MathBlockSettings { font_size: Prop<f32>, foreground: Option<Prop<AdaptiveColor>>, alignment: MathAlignment }`，整个主体（含内联 / 块级分支）在 `dynamic` 内，因此表达式切换显示模式会重建外层容器。`RichInline::Math` 作为行内附件进入同一 NSH 文本节点，字号继承段落、颜色继承文字色。`rich_edit_box` 新增 `mathInline` / `mathBlock` 两个 schema 节点，属性存 `source` / `syntax` / `display` / `version`，由私有 `NodeView` 用同一画布绘制，`render_text` 让纯文本导出保留 `$…$`；编辑入口是 `rich_edit_insert_math` / `rich_edit_insert_math_block` / `rich_edit_selected_math` / `rich_edit_is_math_selected` / `rich_edit_replace_math` / `rich_edit_delete_selection` / `rich_edit_undo` / `rich_edit_redo` / `rich_edit_save_document(_text)` / `rich_edit_restore_document(_text)`。
- **纯文本投影**：`rich_edit_plain_text` 改用 NSH 的 `slice_to_text`（格式写出器）而不是 `doc.text_between`，因为只有前者会调用节点的 `render_text`；没有公式时输出与旧实现相同（既有段落 / 空行断言全部通过）。
- **缓存与性能（本机，release，临时基准程序已删除）**：首次解 19 个字体 1.77 ms（工作集 3 936 → 6 072 KB），第二次 0.000 ms；首个 `E = mc^2` 0.647 ms、命中 0.0027 ms；二次公式 0.140 ms 冷 / 0.0033 ms 热；100 个不同公式 5.5 ms（0.06 ms 每个），重复 0.46 ms；同一公式 6 个字号 0.22 ms（布局复用）；连续 500 个不同公式后两块缓存均为 128（有界），工作集 9 592 → 11 640 KB；50 次用户级插入 0.48 ms。测量用 `std::time::Instant` 与 `GetProcessMemoryInfo`。
- **依赖与体积**：`cargo tree -p fluent-nsh --edges normal` 从 219 个 crate 增至 237 个，新增 18 个（`ratex-font` / `ratex-types` / `ratex-layout` / `ratex-parser` / `ratex-lexer`、`phf_macros` / `phf_generator`、`fastrand`、`fancy-regex`、`bit-set` / `bit-vec`、`thiserror` / `thiserror-impl`、`regex-lite`、`unicode-normalization`、`zstd` / `zstd-safe` / `zstd-sys`）。许可：`ratex-*` MIT、`skrifa` MIT OR Apache-2.0、`zstd` BSD-3-Clause、KaTeX 字体 SIL OFL 1.1。`rich_edit_box` release 二进制 26 961 920 → 30 367 232 字节（+3 405 312，约 +12.6%），debug 49 521 664 → 54 176 256 字节；`math_block` 样张 debug 68 515 840 字节。
- **单测**：`cargo test --workspace --locked --offline` 退出 0，库 186 项通过、showcase 1 项、doc-tests 4 通过 / 5 ignored。其中新增数学相关 43 项：`src/math` 26 项（13 个承诺公式、内联 / 块级盒差异、盒包住公式、字号缩放、空 / 过深 / 超长 / 语法错误、字体解码与未知字体、缓存命中 / 上限 / 错误不缓存、绘制复用、公式节点属性往返与纯文本投影）、MathBlock 3 项（默认值、构建器、空 / 坏公式仍构建）、RichTextBlock 3 项（源码投影、不算硬换行、混排构建）、RichEditBox 11 项（插入并整枚选中、替换与删除、块级公式独占一块并可撤销、含公式文档保存恢复、坏源码留存、无公式 schema 拒绝插入、公式前后打字不破坏公式与选区反色插件、段中行内→块级替换后仍整枚选中、段首替换不会选中正文且删除只删公式、块级→行内后插入点落在公式之后、跨类型替换是单步撤销；该模块共 21 项）。
- **非交互原生探针（不占用系统鼠标／键盘）**：`python scripts/windows/smoke_math_block.py --exe target/debug/math_block.exe --out target/math-block-probe`，退出 0；只投递窗口消息，用 `PrintWindow(PW_RENDERFULLCONTENT)` 与 UIA 读回，日志 `target/math-block-notes/probe.log`。
  - **四种外观**：light 1380×1481、182 色，块级公式盒 [632,195,93,90]（8370 像素）、行内 [347,347,122,33]（3794 像素）、错误回退 [65,438,66,27]（1614 像素）；dark 196 色（行内 3756 / 回退 1597）；high-contrast-preview 147 色（3760 / 1608）；reduced-motion 与 light 逐字节相同（0 像素差异）。背景分别为 (243,243,243) / (32,32,32) / (0,0,0)。
  - **测量与响应式**：探针读到的 `probe box = Ok((62.0, 60.0))` 与 150% DPI 下的 93×90 设备像素一致；字号 16 → 24 → 32 时盒子按 62×60 → 93×90 → 123×120 线性放大，说明宽度 / 高度来自真实布局而不是固定值。
  - **选中反色**：选中块级公式（`NodeSelection`）时高亮 554 像素，公式字形在 light 有 57 个可读墨色像素，dark / contrast 各 87 像素，与选中文字的反色规则一致。
  - **编辑区流程（light 与 dark 各一遍）**：插入行内公式 → 整枚选中 → 替换源码 → 删除 → 撤销 → 重做 → 保存文档 → 清空 → 恢复；每步用 UIA 状态行与画布像素核对，全部通过。
  - light / dark / contrast 三种外观都追加跨类型一段（reduced-motion 只做与 light 的像素比对）：选中行内公式 → `Probe replace block` 换成块级公式，状态行出现 `frac{u}{v}` 的块级源码且 `selected = true`（新建选区落在新公式上而不是相邻段落），再删除该公式后其余文本 `y^2` 仍在；进程不崩溃，后续步骤照常响应。
  - **画廊**：[亮色画廊](../target/math-block-probe/gallery-light.png) 背景 (243,243,243)、19 枚公式都排出了非退化盒（宽 ≥ 6、高 ≥ 8 设备像素，其中 6 枚宽于 40），块级公式在槽内居中；[暗色画廊](../target/math-block-probe/gallery-dark.png) 208 色、背景 (32,32,32)；UIA 主题开关亮→暗→亮通过。
- **动效验收（独立）**：公式没有进场、缩放、渐变或逐帧排版动画；切换主题、字号、表达式都即时落到新帧，`--reduced-motion` 与 light 截图逐字节相同。理由不是「没找到动画就省略」，而是排版本身就是每帧按当前几何重画；WinUI 没有公开数学控件，因此也没有可对照的公式过渡。
- **限制与未验证**：WinUI 没有公开的 MathBlock / 数学排版 API，本控件是库扩展而不是控件复刻，未与 WinUI 公式段落并排对比；当时不支持 MathML / OMML 导入导出、`RichEditMathMode::MathOnly`、结构化光标（进入分子 / 分母 / 根号内部）、数学工具栏、RTF 公式与手写识别（MathML / UnicodeMath 与 `RichEditMathMode::MathOnly` 已在同日下一节[RichEditBox 数学模式、UnicodeMath 与 MathML](#richeditboxmath) 补上；OMML、RTF 公式、结构化光标仍不支持）；符号固定为 KaTeX 字体，不跟随 Cambria Math；NSH 的行内附件只有四种对齐，行内公式基线用 `MATH_AXIS` 中置近似，同一行混用多字号时有 1–2 DIP 级别偏差；跨进程剪贴板只保留公式源码文本；未测 macOS、150% 外的 DPI、真实系统高对比度、触控、输入法与屏幕阅读器。
- **工程检查（最终代码）**：`cargo fmt --all --check` 0；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 0（本次修掉 `clippy::should_implement_trait`：`MathSyntax` / `MathDisplayMode` 的名称解析从 `from_str` 改名 `parse_name`）；`cargo test --workspace --locked --offline` 0；`cargo build --workspace --bins --locked --offline` 0；`RUSTDOCFLAGS=-D warnings cargo doc -p fluent-nsh --no-deps --locked --offline` 0（修掉模块文档里指向私有 `cache` 的链接与冗余显式链接目标）；`cargo deny --locked --offline check` 0（advisories / bans / licenses / sources ok；报告锁文件已有的重复版本、yanked 条目与两个未命中的 ignore advisory 警告，离线未刷新 advisory 数据库）。日志在 `target/math-block-notes/{fmt,clippy,test,build,doc-lib,deny,probe}.log`。workspace `cargo doc --no-deps` 会与 showcase 包文件锁互等，仍只按单包文档检查计入。



<a id="richeditboxmath"></a>

## 2026-12-24 · RichEditBox 数学模式、UnicodeMath 与 MathML

在 Phase 1 数学排版（`785860e`）之上补齐数学模式、边输入边构建、MathML 3 导入导出与三种语法的结构转换。分支 `RichEditBox`。环境同前：Windows 11 x64 26300.10251、150% DPI、Segoe UI、NSH 0.9.0 Windows Canvas、rustc 1.98.0、cargo 1.102.0、Python 3.14.7。

新增 [`src/math/ast.rs`](../src/math/ast.rs)（520 行，结构与语义节点）、[`src/math/latex.rs`](../src/math/latex.rs)（1016 行，LaTeX ↔ AST）、[`src/math/mathml.rs`](../src/math/mathml.rs)（825 行，MathML 3 Presentation ↔ AST）、[`src/math/unicode_math.rs`](../src/math/unicode_math.rs)（978 行，UnicodeMath 子集 ↔ AST）、[`src/math/convert.rs`](../src/math/convert.rs)（144 行，统一的 `read_math_input` / `write_math_input`）、[`src/controls/rich_edit_math.rs`](../src/controls/rich_edit_math.rs)（527 行，`RichEditMathMode` 与自动构建插件）、[`showcase/src/bin/rich_edit_math.rs`](../showcase/src/bin/rich_edit_math.rs)（707 行数学画廊与 `--probe` 夹具）、[`scripts/windows/smoke_rich_edit_math.py`](../scripts/windows/smoke_rich_edit_math.py)（511 行探针）、[`docs/subsystems/math-formats.md`](subsystems/math-formats.md) 与 [`docs/subsystems/math-editing.md`](subsystems/math-editing.md)。修改 [`src/controls/rich_edit_box.rs`](../src/controls/rich_edit_box.rs)（模式、自动构建接入、MathML / UnicodeMath API）、[`src/math/expression.rs`](../src/math/expression.rs)（`MathSyntax::UnicodeMath` / `MathMl`、`unicode_math` / `mathml` 构造、`resolved`）、[`src/math/layout.rs`](../src/math/layout.rs)（先换算再排版）、[`src/math/error.rs`](../src/math/error.rs)（`ModeOff`）、[`src/math/mod.rs`](../src/math/mod.rs)、[`src/controls.rs`](../src/controls.rs)、根清单与锁文件（`roxmltree = "0.21"`，MIT OR Apache-2.0，新增 1 个 crate）、双语 README、三个控件文档与子系统索引。

- **实现与问题／结果**：文档节点仍保存原文与语法（`source` / `syntax` / `display` / `version`，版本仍为 1），LaTeX、UnicodeMath、MathML 三种原文都可保存恢复，排版前统一经 `MathExpression::resolved()` 换算成 LaTeX，不写回节点。`RichEditMathMode` 是会话插件状态（键 `fluent-rich-edit-box-math-mode`，随 `state_to_json` 保存 `{"mode": …}`），默认 `NoMath`；真正切换时用 `EditorState::create` 重建空文档并清空选区与撤销 / 重做历史，相同模式返回 `false`。`MathOnly` 下键入空格时，插件在 `handle_text_input` 里把光标前连续的线性数学字符用 `ast_from_unicode_math` 解析，只有含结构（分数、根号、上下标、大型运算符、矩阵、重音、定界等）的表达式才换成公式节点，并在同一事务里补上触发的空格；`close_history` 让构建成为独立撤销事件。粘贴公式与显式 setter 也构建；回车、Tab、光标移开不构建。IME 组合文本只进 view 的 sink，提交前不经过 `text_input`，所以不会在组合中被转换。
- **与官方行为对照**：默认 `NoMath`；`SetMathMode(MathOnly)` 清空内容与历史并转换为数学输入；`GetMathML` / `SetMathML` 在数学模式外返回 `MathError::ModeOff`（对应 `E_INVALIDARG`）；`SetMathML` 一次事务替换不追加、失败原子。「Working with MathML」样例里的 `<mml:math xmlns:mml=… display="block">` 带 `mathcolor="#000000"` 的 8 个子节点可完整读入并保住颜色，探针画廊读到的 MathML 为 558 字符。三处声明偏差：坏 MathML 保留文档而不是清空；相同模式重复设置不操作；`GetMathML` 的空串定义为「没有单一当前公式」（空文档、多段落、多枚公式、选区跨多枚）。另外排版字体仍是 KaTeX 19 个 OFL 字体而非系统 Cambria Math，接受 MathML 的语义与颜色但不逐像素复刻 WinUI 字形度量。
- **安全与上限**：MathML 用 `roxmltree` 真实解析（非正则），`allow_dtd: false`、`nodes_limit = 20 000`，文档上限 1 MiB，新增 `MAX_MATHML_DEPTH = 256` 深度守卫在转换前拒绝过深文档（`TooComplex`），拒绝未知元素、非 `<math>` 根与带 DTD 的输入；UnicodeMath 上限 8 192 字节；AST 上限 4 096 节点 / 深度 64；`MAX_EXPRESSION_LEN = 4 096`（超过的 MathML 改存规范 LaTeX）；排版前 `check_layout` 复查，失败时文档、选区与历史不变。`\color{…}` 只在本库可读的颜色形式下写回裸值，其它值转义，避免 MathML 属性注入 TeX。
- **单测**：`cargo test --workspace --locked --offline` 退出 0；`fluent-nsh` 库 **242 项通过**（其中 `math` 前缀 71 项；审核修复后为 253 项，见下节），showcase 1 项，doc-tests 4 通过 / 5 ignored。数学测试含 `latex` / `mathml` / `unicode_math` / `convert` 的往返语料（`REQUIRED` 15 条，含 `\frac{1}{2}`、`\frac{a+b}{c+d}`、二次公式与 `pmatrix`，每种写法解析→写出→再解析结构相等，MathML 含行内 / 块级与 Gallery 带前缀样例）、坏 XML / 超长 / 过深 / 未知元素 / 缺失子节点、`RichEditBox` 的模式与自动构建 21 项（默认 NoMath、模式名往返、切换清空与历史、模式随保存恢复、恢复进另一会话后仍按文档模式构建、两个会话独立、空格构建、`1/23` 分母增长、未完成输入保留、普通词与 `a+b` 不构建、NoMath 不解释、撤销 `1/2` → 空 → 重做 → `$1/2$ `、键入覆盖公式回线性、CJK 不构建、`SetMathML` 替换不追加、保留原文语法、无单一公式时 `GetMathML` 为空、坏 MathML 保持文档 / 选区 / 历史、线性 setter 拒绝不可读输入）。
- **非交互原生探针**：`python scripts/windows/smoke_rich_edit_math.py`（默认 `--exe target/debug/rich_edit_math.exe --out target/rich-edit-math-probe`）退出 0；只投递窗口消息、按坐标点击并用 `PrintWindow(PW_RENDERFULLCONTENT)` 与 UIA 读回，不占用系统鼠标 / 键盘。运行 `rich_edit_math.exe --probe` 的固定夹具，对四种外观（light / dark / high-contrast-preview / reduced-motion）各跑一遍。
  - **真实键入与构建**：点击 `Probe math` 后逐字符投递 `1/2`，状态仍是文本（formula = no，calls 不增）；再键入空格后 status 变为 `$1/2$ ` 且 formula = yes，calls 加 1；撤销回到线性 `1/2`，再撤销为空，重做两步回到 `$1/2$ `。`4^2`、`x_1`、`(a+b)/(c+d)`、`1/23` 加空格后都构建；未完成的 `1/` 与 `x^` 后仍是文本；继续键入 `x^2 ` 才构建。
  - **MathML**：`Set MathML` 后 `probe mathml` 为 173 字符且 `fractions = 1`，再设一次仍为 1 个 `<mfrac>`（替换不追加）；`Clear formula` 后 0 字符、再设回 1。
  - **形状的几何断言（取消选中后抓图，按像素分组而不是数非背景像素）**：light 背景 (243,243,243)、239 色；分数墨迹 59×57，分数线在行 664，分子 / 分母两侧都有墨迹；`x²+y²=z²` 墨迹 141×29，8 个列组、3 个组比基线高 ≥12 px；`√(x²+y²)` 墨迹 107×32，上划在行 635–636 横跨 85 px、钩到行 666；2×2 矩阵墨迹 83×64，行组 669–689 / 702–720、列组 566–577 / 607–618（均为截图像素坐标），四个单元都有墨迹。
  - **暗色与高对比度**：dark 255 色，字段底色 (32,32,32)，形状在暗底上可读（最低墨色通道 ≥150），没有比底色更暗（`max ≤ 底色-15`）的残留；high-contrast-preview 198 色、底色 (0,0,0)；reduced-motion 截图与 light 逐字节相同（0 差异）。
  - **模式、历史与持久化**：`Probe mode` 初始 NoMath、文本 `Mode probe body`、saved 0 字节；NoMath 下键入 `1/2` 后仍为文本，保存 241 字节。按 `Probe MathOnly` 后模式变为 MathOnly、文本清空、saved 0；此时撤销 / 重做都不恢复旧内容（历史已清）。键入 `1/2 ` 构建后保存 323 字节；重复设置相同模式不清空；`Probe NoMath` 再次清空；`Probe restore` 后模式回到 MathOnly 且公式 `$1/2$ ` 回到编辑器，共享视图（只读、同会话）出现 28 个公式墨色像素——两个视图读同一会话。
  - **只读 / 禁用**：`Probe shared view` 只读字段与 `Probe locked` 禁用字段都拒绝键入（文本不变，locked calls = 0），初始内容保持。
  - **画廊**：`--light` 页面四个区块（Math Mode、Working with MathML、格式转换扩展、模式切换）都在样张里；`Clear formula` 后代码区恢复 `<!-- No MathML content -->`；暗色下 `Set MathML` 写入的 `mathcolor` 为 `#FFFFFF`、亮色为 `#000000`（探针分别抓了 [gallery-light-mathml.png](../target/rich-edit-math-probe/gallery-light-mathml.png) 与 [gallery-dark-mathml.png](../target/rich-edit-math-probe/gallery-dark-mathml.png)）。公式在样张里由真实 API 生成，不预置节点。
  - 抓图：[light.png](../target/rich-edit-math-probe/light.png)、[dark.png](../target/rich-edit-math-probe/dark.png)、[high-contrast-preview.png](../target/rich-edit-math-probe/high-contrast-preview.png)、[reduced-motion.png](../target/rich-edit-math-probe/reduced-motion.png) 与各形状的 `*-shape-*.png`。
- **动效验收（独立）**：自动构建、模式切换、MathML 替换与主题变化都在触发它们的同一次状态更新内落到新帧，没有补间：官方 Gallery 样例只调用 `SetMathMode` / `GetMathML` / `SetMathML`，未给出任何过渡时长或曲线，因此不加淡入、缩放或逐字动画；`--reduced-motion` 与 light 逐字节相同。未做 WinUI 实际运行录像对照。
- **性能（release，`target/math-perf.log`，临时基准模块已删除）**：冷排版简单公式 1.38 ms、二次公式 0.253 ms、10×10 `pmatrix`（934 字节源码）3.77 ms；暖缓存简单 0.031 ms、大矩阵 2.67 ms（布局克隆仍占用较多）；10 个不同公式 0.94 ms、100 个 10.9 ms；LaTeX→MathML 0.050 ms、MathML→LaTeX 0.025 ms、UnicodeMath 解析 0.010 ms；键入 `1/2 `（含构建）0.150 ms，17 字符无构建 0.472 ms（每字符约 0.028 ms）；`rich_edit_set_unicode_math` 0.049 ms、`rich_edit_get_mathml` 0.018 ms；41 个字号 400 次 `math_size` 平均 0.015 ms，布局缓存 1 / 绘制缓存 40；200 次模式切换平均 0.008 ms；保存 / 恢复 0.008 / 0.022 ms，JSON 296 字节。主题变化不重排（颜色不进布局缓存键），无头环境未单独计时。
- **体积**：`cargo build --release -p fluent-nsh-showcase --bins --offline` 1 分 38 秒；`rich_edit_box.exe` release 30 367 232 → **30 611 456** 字节（+244 224，约 +0.8%）；新建 `rich_edit_math.exe` release 44 766 720 字节（同构建的 `math_block.exe` 44 801 024）；debug `rich_edit_math.exe` 68 980 224 字节。依赖新增 `roxmltree` 0.21 一个 crate，`cargo deny` 许可检查通过。
- **回归**：Phase 1 两个探针仍退出 0：`python scripts/windows/smoke_rich_edit_box.py --exe target\debug\rich_edit_box.exe --out target\rich-edit-box-probe` 与 `python scripts/windows/smoke_math_block.py --exe target\debug\math_block.exe --out target\math-block-probe`。RichTextBlock 行内与 MathBlock 样张未改行为。
- **限制与未验证**：未实现 OMML、RTF 公式、Content MathML、完整 UnicodeMath、结构化光标（进入分子 / 分母 / 根号内部）与矩阵单元编辑（Phase 3）；没有可视化数学工具栏；MathML 的 layout-hint 属性（`displaystyle`、`columnalign` 等）与 `annotation` 被忽略而不存储；超过 4 096 字节的 MathML 不保留原文；自动构建不在回车 / Tab / 失焦时发生。未在真实 WinUI 侧并排对比字形或分帧录屏；未验证 macOS、150% 外 DPI、真实系统高对比度、真实 IME 组合窗口与屏幕阅读器（组合保护由 NSH 的 sink→commit 路径与单测保证，未做真输入法回放）。
- **工程检查（最终代码）**：`cargo fmt --all --check` 0；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 0；`cargo test --workspace --locked --offline` 0；`cargo build --workspace --bins --locked --offline` 0；`cargo deny --locked check` 0（advisories / bans / licenses / sources ok，仅既有的重复版本与 yanked 提示）；`cargo doc -p fluent-nsh --no-deps --locked --offline` 0；`cargo doc -p fluent-nsh-showcase --lib --no-deps --locked --offline` 0。日志：`target/phase2-validation.log`、`target/phase2-validation2.log`、`target/math-perf.log`、`target/probe1.log`、`target/probe2.log`。

### 后续修正（2026-12-24，按第二阶段审核反馈订正）

第二阶段提交 `61961d7` 后的审核给出四条 P1，本轮全部修复并各留一条回归测试（未推送，候选提交另见文末）。

- **P1-1 块级公式覆盖后键入顺序错乱**：`src/controls/rich_edit_math.rs` 的 `edit_formula` 把块级公式换回线性文本时会把块转成段落，文档里因此多出一个开头位置，旧代码仍按 `from + 键入长度` 放光标，于是连续键入的 `a`、`b` 落成 `ba`。修复按 `node.is_inline()` 决定这段开头偏移（行内 0、块级 1），再夹到文档长度内。回归：`typing_after_a_block_formula_keeps_the_order` 断言块级 `x` 覆盖后键入 `a`、`b` 得到 `xab`。
- **P1-2 光标在公式旁边不贴着的文本里仍替换公式**：旧 `math_at` 只看相邻子节点的序号，`$x$abcdef` 中把光标放在 `c` 与 `d` 之间也会命中 `$x$`。修复改为逐个累加子节点偏移，只有位置**正好等于**公式起点或终点才算当前公式。回归：`an_insert_far_from_a_formula_does_not_replace_it`（`$x$abcdef` 光标在第 3 段文本中得到 `$x$abc$y^2$def`）、`an_insert_touching_a_formula_replaces_it`（紧贴公式仍替换）、`a_caret_in_the_text_after_a_formula_inserts_there`。
- **P1-3 缺子节点的上下标被当成合法输入**：`<msup><mi>x</mi></msup>` 原先返回成功并把公式换成 `x`，多余子节点也被静默丢弃。修复新增 `exact_children`，`msub` / `msup` / `msubsup`（2 / 2 / 3）与 `munder` / `mover` / `munderover` 都按精确个数校验，错误文本为 `<msup> needs 2 child elements, found 1`。回归：`a_script_without_its_script_is_refused`、`extra_children_in_a_script_are_refused_not_dropped`，以及编辑器侧 `a_script_without_its_script_is_refused_and_keeps_the_document`（文档、选区、历史、文本都不变）。
- **P1-4 `mfenced` 默认分隔符丢失**：`<mfenced><mn>1</mn><mn>2</mn></mfenced>` 曾读成 `(12)`。修复在缺省 `separators` 时按 MathML 规范取 `,`，并把分隔符作为运算符子节点写进 body，`separators=""` 才是无分隔。回归：`a_mfenced_group_keeps_its_separators`（`(1,2)`）、`a_mfenced_group_keeps_a_declared_separator`（`(1;2)`）、`a_mfenced_group_round_trips_with_its_separators`（写出为 `mrow` + 围栏运算符，读回可见字符不变）与编辑器侧 `a_fenced_group_keeps_its_separators_in_the_document`（`\left(1,2\right)`）。
- **文档同步**：[`docs/subsystems/math-formats.md`](subsystems/math-formats.md) 的 `mfenced` 与上下标行改为「分隔符保留、子节点个数必须精确」，有损点段落改述 `mfenced` 写出形态；[`docs/subsystems/math-editing.md`](subsystems/math-editing.md)「当前公式」一节补上「贴着某一侧」的判定与块级覆盖的插入点说明。
- **复验**：`cargo fmt --all --check` 0；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 0；`cargo test --workspace --locked --offline` 0（`fluent-nsh` 库 **253 项通过**，比上一提交多 11 项：数学侧 5 项、`RichEditBox` 侧 6 项；按名过滤 `math` 77 项、`controls::rich_edit_box` 47 项）；`cargo build --workspace --bins --locked --offline` 0；`cargo deny --locked check` 0；`cargo doc` 两条命令 0。三个 Windows 探针重跑均退出 0：`smoke_rich_edit_box.py`、`smoke_math_block.py`、`smoke_rich_edit_math.py`。日志：`target/review-fix-validation.log`、`target/review-fix-validation2.log`。

### 后续修正二（2026-12-24，按第二阶段第二次审核反馈订正）

`653c41b` 之后的复审确认上次四个 P1 全部通过，但补测又发现两个 P1，本轮同样各留一条回归测试。

- **P1-1 选中正文时仍覆盖相邻公式**：`math_span` 把非空选区的起点当光标再判一次邻接，文档 `$x$abcdef` 中选中 `abc` 后 `rich_edit_set_unicode_math("y^2")` 得到 `$y^2$abcdef`（未选中的 `$x$` 被一起替换）。修复后只有**空选区**（真正光标）才走邻接判定，不是一整枚公式的非空选区直接返回「没有当前公式」，写入于是替换选区本身：`$x$$y^2$def`。回归：`a_selected_text_range_is_replaced_instead_of_the_formula_beside_it`。
- **P1-2 `mfenced` 多分隔符按取模循环**：`separators="+-"` 的四个子元素曾读成 `8+3-2+1`（值 10），MathML 3 要求分隔符不足时**重复最后一个**，正确结果是 `8+3-2-1`（值 8）。修复改用 `separators.get(index - 1)` 并在越界时取最后一项。回归：`a_mfenced_group_repeats_its_last_separator`（`(8+3-2-1)`）。
- **文档同步**：[`docs/subsystems/math-formats.md`](subsystems/math-formats.md) 的 `mfenced` 行明确「逐个取用、不足时重复最后一个，不是取模循环」；[`docs/subsystems/math-editing.md`](subsystems/math-editing.md)「当前公式」一节补上非空选区的排除规则与 `$x$$y^2$def` 示例。
- **复验**：同上一节的全套命令重跑均退出 0（日志 `target/review2-validation.log`），`fluent-nsh` 库 **255 项通过**（`math` 前缀 78 项、`controls::rich_edit_box` 48 项）；三个 Windows 探针重跑退出 0。

<a id="richeditboxmath-phase3"></a>

## 2026-12-25 · RichEditBox 结构化数学编辑（Phase 3）

- **范围与实现**：在第二阶段的数学模式、自动构建与三种格式转换之上，本轮为公式节点自己的 AST 加入结构光标和矩阵单元编辑。`src/math/editor/` 的 `position`、`geometry`、`hit_test`、`navigation`、`commands`、`flow` 是纯算法；`src/controls/rich_edit_math_edit.rs` 是接入 `MathNodeView` 的输入、命令、剪贴板与视图状态插件。没有修改 vendored NSH，也没有另建文档或会话；公式仍是共享 `EditorSession` 中带原文属性的 `mathInline` / `mathBlock` 节点。公开入口、按键和限制见[组件规范](controls/rich-edit-box.md)、[数学编辑子系统](subsystems/math-editing.md)与[数学格式](subsystems/math-formats.md)。
- **交互验收**：点击分子 / 分母、根号被开方体 / 根指数、上下标、大运算符上下限或矩阵单元会进入对应槽；上下键跨槽移动，Tab / Shift+Tab 巡槽，Home / End 到槽端，可删除的 Backspace / Delete 与字符输入修改内部 AST，边界处交还宿主或退出到正文。Shift+左右扩展内部选区，Ctrl/Cmd+A 选中公式内部，C/X 写 `$…$` 文本及 HTML `<code>`；活动内部光标接受单行 LaTeX（`$…$` / `$$…$$`）、`<…>` MathML 或 UnicodeMath 粘贴。工具栏的 `MathCommand` 可插入结构、包裹前缀、增删矩阵行列（拒绝删唯一的行或列）并撤销；`ReleaseStructure` 是库扩展，把规范原文改为 UnicodeMath，撤销连原格式一起恢复。直接键入 / 删除保持节点原格式，不把 AST 画成伪 LaTeX 文本；每次编辑 / 命令是独立历史事件，撤销 / 重做恢复公式及当时可用的内部光标。`MathOnly` 真正切换会清空内容、选区、历史和旧内部光标；`SetMathML` 也令旧光标失效，新公式可重新点击编辑。只读 / 禁用拒绝编辑，失焦保留位置，离开再进入或保存 / 恢复保留原文、格式、显示模式与会话模式。
- **收尾修复**：原生探针在重复运行时暴露出偶发读回停滞。内部光标只发零延迟信号唤醒视图，而 NSH `set_timeout` 捕获当前 reactive owner；按下事件可能发生在节点视图重建 / 释放时，定时任务被一起取消。通知不再使用会卡住的 `scheduled` 闩锁，并在 `Owner::detached()` 下安排只负责递增信号的一次性唤醒，使其不随旧视图释放而取消。修复后的最终可执行文件连续三次通过完整结构探针。
- **单测**：最终 `cargo test --workspace --locked --offline` 退出 0：`fluent-nsh` 库 **325 项通过**，showcase 1 项通过，doctests 4 通过 / 5 ignored，均无失败。按名过滤 `math` **148 项通过**（177 filtered）、`controls::rich_edit_box` **64 项通过**（261 filtered）；相对第二阶段 255 项新增 70 项。覆盖 AST 位置与往返、槽 / 矩阵几何与命中、上下与槽导航、内部选区、键入 / Backspace / Delete、结构命令与矩阵行列、撤销 / 重做和光标恢复、原文语法保留与 ReleaseStructure、只读 / 禁用 / 模式失效、离开清理及保存 / 恢复；会话测试覆盖内部复制 / 剪切 / 粘贴和 LaTeX / MathML / UnicodeMath 转换。日志 `target/phase3_final_test.txt`。
- **工程检查（最终代码）**：`cargo fmt --all -- --check` 0；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 0；`cargo test --workspace --locked --offline` 0；`cargo build --workspace --bins --locked --offline` 0；`RUSTDOCFLAGS="-D warnings" cargo doc -p fluent-nsh --no-deps --locked --offline` 0；`cargo doc -p fluent-nsh-showcase --lib --no-deps --locked --offline` 0；`cargo deny --locked --offline check` 0（advisories / bans / licenses / sources ok；只报告锁文件既有的重复 / yanked `serde_derive` 与两个未命中的 advisory 警告）。日志：`target/phase3_final_clippy.txt`、`target/phase3_final_test.txt`、`target/phase3_final_build.txt`、`target/phase3_final_doc_lib.txt`、`target/phase3_final_doc_showcase.txt`、`target/phase3_final_deny.txt`。
- **结构化编辑原生探针**：`python scripts/windows/smoke_rich_edit_math_editor.py --exe target/debug/rich_edit_math_editor.exe --out target/rich-edit-math-editor-probe`，修复后三个独立进程连续退出 0，最终输出 `ok: structured math editing`；日志 `target/phase3_probe_editor_fixed1.txt`、`target/phase3_probe_editor_fixed2.txt`、`target/phase3_probe_editor_fixed3.txt`。它只投递窗口消息、读 UIA、用 `PrintWindow(PW_RENDERFULLCONTENT)` 截图，不占系统鼠标 / 键盘；运行 `rich_edit_math_editor.exe --probe` 的固定夹具。逐项断言：分子 / 分母命中后输入与撤销 / 重做；嵌套分数、根指数与 Backspace；上下键到另一槽；工具栏上标包裹后键入指数；矩阵单元 Tab 输入、增删行列前后的几何；ReleaseStructure 后的原文 / 规范 LaTeX / 撤销格式恢复；编辑后保存恢复；只读 / 禁用拒绝；MathOnly 切换清空；混排正文退出、失焦重入与周围文字完好；SetMathML 后旧光标无效，编辑新公式的上标得到 `x^{23}+y^{2}`，撤销回到 `x^{2}+y^{2}`。截图（如 `caret-fraction.png`、`matrix-before.png`、`released-fraction.png`、`mixed-formula-edit.png`）保存在 `target/rich-edit-math-editor-probe`。
- **回归**：最终构建后重跑三个既有 Windows 探针全部退出 0：`python scripts/windows/smoke_rich_edit_math.py`（`target/phase3_probe_math_final.txt`，覆盖模式、自动构建、MathML 与四外观 / 减少动效像素比较）、`python scripts/windows/smoke_rich_edit_box.py`（`target/phase3_probe_box_final.txt`，选中反色、亮暗 / 高对比度预览、只读 / 自定义样式）与 `python scripts/windows/smoke_math_block.py`（`target/phase3_probe_math_block_final.txt`，行内 / 块级公式、替换、撤销、保存 / 恢复及外观）。
- **动效验收（独立）**：结构光标、内部选区和结构重排是同一画布的即时状态，在触发它们的输入 / 命令更新中落到新帧；没有新增补间、入场或定时动画。依据仍是固定 Gallery 源码只展示 `SetMathMode` / `GetMathML`，没有公开过渡时长或曲线，不以截图替代官方分帧证据。本轮新结构探针只验证默认外观，未给内部光标另做 dark / 高对比度 / reduced-motion 截图或 WinUI 逐帧录像；既有模式 / 转换探针的四外观与减少动效比较通过，不能据此声称实测了每个结构编辑状态。
- **限制与未验证**：结构编辑是库自有 AST 能力，不是可编辑的 MathML DOM、OMML 或 RTF 公式编辑器，也不提供完整 UnicodeMath、MathML 布局属性保真、结构化拖放或矩阵的逐单元光标历史重放。画布光标没有逐槽 UIA 元素，屏幕阅读器仍只能读原文投影；未自动化真实输入法组合窗口、系统剪贴板跨进程、实体指针 / 键盘、触控或真实系统高对比度。只在 Windows 11 x64、150% DPI、NSH 0.9.0 Canvas 上运行原生探针；其他 DPI、平台与 WinUI 并排对照未验证。

### 后续修正（2026-12-25，按第三阶段审核反馈订正）

本轮只修复内部结构光标的键盘所有权并补回归；上文 325 项与旧探针记录是提交 `7729b27` 时的历史基线。

- **P1-1 根行末 Delete 删除整枚公式**：`a+b` 根行末的折叠结构光标收到 Delete / Ctrl+Delete 时，内部无目标可删，`MathEditShared::handle_key` 曾返回未处理；NSH 宿主的默认命令于是删掉作为节点选区的整枚公式。现在结构光标有效时 Backspace / Delete（包括 Ctrl 等修饰键变体）由公式编辑器消费：有内部目标就结构化删除，无目标的 Delete / Ctrl+Delete 是无操作；只有折叠 Backspace 在根起点退出到正文。
- **P1-2 折叠 Ctrl+X 剪切整枚公式**：分数分子的折叠结构光标没有内部选区，`copy_formula` 失败后旧实现交还宿主，宿主复制并删除整个公式节点。现在活动结构光标下 Ctrl/Mod + A / C / X（不带 Alt / Meta）始终被消费：A 只在有几何时选整枚内部内容；C 只在有几何时写 `$…$` 文本及 HTML `<code>` 片段，折叠选区不复制；X 只在复制和删除都成功时提交内部删除。折叠 C / X 不写剪贴板、不改公式或内部位置；其他 Ctrl 组合仍交还宿主。
- **单测**：`src/controls/rich_edit_box.rs` 新增 `delete_at_the_root_end_is_consumed_without_changing_the_formula` 与 `clipboard_shortcuts_with_a_collapsed_caret_keep_the_formula_and_clipboard`。前者在 `a+b` 根行末分别发 Delete、Ctrl+Delete，核对按键已处理、公式源码仍为 `a+b`、结构编辑仍有效，且首次删除后 head 仍为根 offset 3；后者在 `\frac{ab}{cd}` 分子先以 Shift+Right 选 `a` 并 Ctrl+C 得到 `$a$`，右移折叠后发 C、X，核对公式与既有剪贴板 `$a$` 不变、折叠 head 与活动状态保持，并确认宿主节点选区仍在。原生探针还核对无操作后继续键入得到 `a+bc`、独立哨兵剪贴板与原文输入不变。最终 `cargo test --workspace --locked --offline` 退出 0：`fluent-nsh` 库 **327 项通过**、showcase 1 项、doctests 4 通过 / 5 ignored，无失败；按名过滤 `math` **150 项通过**（177 filtered）、`controls::rich_edit_box` **66 项通过**（261 filtered）。日志 `target/review3_tests.log`。
- **工程检查**：`cargo fmt --all -- --check` 与 `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 退出 0（`target/review3_fmt_clippy.log`）；`cargo build --workspace --bins --locked --offline`、`RUSTDOCFLAGS="-D warnings" cargo doc -p fluent-nsh --no-deps --locked --offline`、`cargo doc -p fluent-nsh-showcase --lib --no-deps --locked --offline` 与 `cargo deny --locked --offline check` 通过（`target/review3_build_docs_deny.log`；deny 仅保留既有的锁文件重复 / yanked 与未命中 advisory 警告）。
- **原生回归**：`smoke_rich_edit_math_editor.py` 增加 `Probe sum` 固定夹具（`a+b`），在根行末发 Delete / Ctrl+Delete，核对公式与原文 / 内部位置不变，再用普通字符键入确认光标仍活并得到 `a+bc`；分数分子用已进入位置再按左键取得折叠光标，发 C / X，核对公式、原文、内部位置及哨兵剪贴板均不变，再用 Shift+Right 选 `a` 发 C，等剪贴板变成 `$a$` 且公式仍不变，最后恢复原剪贴板文本。组合键通过 `AttachThreadInput` 连接目标 UI 线程，保存并临时设置修饰键的键盘状态，投递 `WM_KEYDOWN` 后恢复；没有 `SendInput`、物理输入或前台窗口，剪贴板经 Win32 接口访问。最终构建后三个独立进程各退出 0，末尾均为 `ok: structured math editing`；日志 `target/review3_probe_editor_1.txt`、`target/review3_probe_editor_2.txt`、`target/review3_probe_editor_3.txt`。
- **既有探针与文档**：最终构建后重跑 `smoke_rich_edit_math.py`、`smoke_rich_edit_box.py` 与 `smoke_math_block.py` 全部退出 0，日志 `target/review3_probe_math.txt`、`target/review3_probe_box.txt`、`target/review3_probe_math_block.txt`。没有新增动画或改变视觉状态，结构编辑探针仍只跑默认外观。[组件规范](controls/rich-edit-box.md)与[数学编辑子系统](subsystems/math-editing.md)已同步键盘所有权、折叠 C/X、测试计数与探针机制。

### 自动化剪贴板安全修正（2026-12-25，第三阶段复审）

本轮只修改结构化数学编辑探针与文档，没有改动 Rust 控件。上一节的控件 P1 修复与 327 项库测试仍是当前基线。

- **P1 探针破坏非文本剪贴板**：`smoke_rich_edit_math_editor.py` 旧实现只读取 `CF_UNICODETEXT`，测试后却无条件 `EmptyClipboard()` 再写回文本；原剪贴板的图片、文件、富文本或私有格式因此丢失。现在删除通用剪贴板写入器。只有 `clipboard_seed_if_empty` 在同一把 `OpenClipboard` 锁内先用 `EnumClipboardFormats(0)` 确认剪贴板没有格式，才写入哨兵；已有任何格式、无法枚举或剪贴板忙碌都打印 `skip` 并直接跳过 C / X 原生用例，不调用 `EmptyClipboard`、`SetClipboardData` 或任何会改写原内容的接口。
- **仍归测试所有才清理**：写入哨兵后记录 `GetClipboardSequenceNumber`。折叠 C / X 后同时核对文本与序列号不变；正向 C 写入 `$a$` 后捕获新的序列号。`restore_empty_if_owned` 在清理的 `OpenClipboard` 锁内再次核对序列号和 Unicode 文本，二者仍匹配才清空；若期间有其他写入者改变了剪贴板则打印警告并保留新内容。只对经原子确认原本为空的剪贴板恢复空状态，不声称能完整备份或恢复非空剪贴板。
- **隔离的 Python 回归**：新增 [`test_smoke_rich_edit_math_editor.py`](../scripts/windows/test_smoke_rich_edit_math_editor.py)。子进程先 `CreateWindowStationW` / `SetProcessWindowStation` 并 `CreateDesktopW` / `SetThreadDesktop`，核对已离开原窗口站后才导入并调用探针的剪贴板辅助函数，因此只操作该进程的私有剪贴板。它验证：空剪贴板写入成功并可读回哨兵、第二次写入被拒绝且序列号与文本不变、过期序列号与错误文本两种清理请求都被拒绝并保留哨兵、正确清理后恢复为空、再次写入仍能成功。`python -W error -m unittest discover -s scripts/windows -p "test_smoke_*.py" -v` 共 **10 项通过**（含新增 1 项及既有 9 项），日志 `target/review4_python_tests.log`；两份脚本的 `py_compile` 通过。
- **原生复验与未执行分支**：最终探针经只读观察器运行一次退出 0，末尾 `ok: structured math editing`；真实剪贴板当时有格式 `[49442, 13, 49976, 49403, 16, 1, 7]`、序列号 227，运行前后格式列表与序列号完全相同。探针实际打印 `skip: native collapsed Copy/Cut clipboard case (the clipboard is not empty); original clipboard untouched`，证明该桌面没有进入写入分支。因为用户原剪贴板非空，本轮**没有**用真实桌面剪贴板重新执行 C / X 分支；其写入 / 拒绝覆盖 / 清理生命周期由上述私有窗口站回归覆盖，公式的 C / X 行为由上一节 327 项单测与 `target/review3_tests.log` 覆盖。日志 `target/review4_probe_final.txt`。
- **工程复验**：即使本轮没有 Rust 源码改动，仍重跑 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 与 `cargo test --workspace --locked --offline` 全部退出 0；`fluent-nsh` 库 327 项、showcase 1 项、doctest 4 通过 / 5 ignored，日志 `target/review4_fmt_clippy.log`、`target/review4_tests.log`。[组件规范](controls/rich-edit-box.md)与[数学编辑子系统](subsystems/math-editing.md)已同步空剪贴板限制、清理所有权与隔离回归。

<a id="colorpicker"></a>

## 2026-12-26 · ColorPicker

新增 Fluent ColorPicker 与 WinUI Gallery 式样张。分支 `ColorPicker`（基线 `5a6178d`）；Windows 11 x64、150% DPI、NSH 0.9.0 Windows Canvas、rustc 1.98.0、cargo 1.102.0、Python 3.14.7。

新增 [`src/controls/color_picker.rs`](../src/controls/color_picker.rs)、[`docs/controls/color-picker.md`](controls/color-picker.md)、[`showcase/src/bin/color_picker.rs`](../showcase/src/bin/color_picker.rs) 与 [`scripts/windows/smoke_color_picker.py`](../scripts/windows/smoke_color_picker.py)；[`src/controls.rs`](../src/controls.rs) 导出 `fluent_color_picker`、`ColorPickerSettings`、`ColorSpectrumShape`。共享改动只有三处：[`src/controls/combo_box.rs`](../src/controls/combo_box.rs) 抽出 `combo_box_field`，让 `Color representation` 与 `fluent_combo_box` 共用字段行；[`src/controls/text_box.rs`](../src/controls/text_box.rs) 的 `TextBoxSettings` 新增 `accessibility_label`（提供时作为 TextBox 的 `.label`）；[`scripts/windows/read_uia.ps1`](../scripts/windows/read_uia.ps1) 的 `focus` 请求可带可选 ControlType（同名 `Value` 滑块与文本框需要区分）。README（中英）、子系统索引与 WinUI 样式规范已同步，未改其他控件行为。

- **API 与状态**：`fluent_color_picker(color: impl Into<Prop<Rgba>>, settings: ColorPickerSettings, change: impl Fn(Rgba) + 'static) -> View`。`ColorSpectrumShape::{Box, Ring}`（默认 Box）。`ColorPickerSettings` 默认显示色面、预览、明度滑块、通道输入与 Hex；`is_more_button_visible = false`、`alpha_enabled = false`，并提供 `previous_color: Prop<Option<Rgba>>`、`disabled` 及逐项 builder。内部用 hue / saturation / value / alpha 信号；RGB↔HSV 切换、文本输入与失焦规范化按 `Skip` 保留对应分量。受控 `color` 是最终依据：内部修改先显示并调用 `change`，随后立即读回 `color` 对账（接受、拒绝回滚或采用修正，见下方审核修复）。无效文本留到离开整组文本输入时再规范化。
- **外观与几何**：根 `min_w 312 / max_w 392`；150% DPI 探针量得色面 384×384 px（256 DIP）、Value 滑块 468×48 px（312×32 DIP）、表示法下拉 180 px（120 DIP）、Hex 198 px（132 DIP）、预览 44 DIP、选项列 264 DIP；圆角 4、边框 2 DIP、滑块轨道 12 DIP / 高 32 DIP、滑块拇指 18 DIP（外画 22 DIP）。亮色 canvas 243 / 选项列 251，暗色 32 / 43，高对比度预览 0 / 0；点取色面后预览中心与 Gallery 矩形像素都等于选中的 RGB，50% alpha 时两者分别混到 canvas / 选项列背景色。截图：[geometry.png](../target/probe/color-picker/geometry.png)、[dark.png](../target/probe/color-picker/dark.png)、[contrast.png](../target/probe/color-picker/contrast.png)、[ring.png](../target/probe/color-picker/ring.png)、[more-expanded.png](../target/probe/color-picker/more-expanded.png)、[alpha-enabled.png](../target/probe/color-picker/alpha-enabled.png)、[disabled.png](../target/probe/color-picker/disabled.png)。
- **上游与动效核对（独立验收项）**：对照 WinUI 的 `ColorPicker.xaml`、`ColorSpectrum.xaml` 与 `ColorPickerSlider` 模板，无 Storyboard 或 BrushTransition，状态切换为即时；实现不加淡入、缩放或补间。探针点击取色面后立即抓帧，再等 250 ms 抓帧，dark / 高对比度预览 / reduced-motion 两组逐字节相等（`*-changed.png` 与 `*-later.png`）；reduced-motion 走与 light 相同的外观断言。未做 WinUI 实际运行的分帧录像对照。
- **非交互原生探针**：`python scripts/windows/smoke_color_picker.py --out target/probe/color-picker` 退出 0，末尾 `ColorPicker specimen: ok`，日志 `target/probe/color-picker/run2.txt`。只用 `PostMessage` 窗口消息、UIA 与 `PrintWindow` 抓图，不移动系统鼠标、不激活或移动窗口，无 `SendInput` / `SetForegroundWindow` / `AttachThreadInput`。light 组覆盖：初始树与几何；取色面与两种滑块的指针点击 / 拖动；方向键、Home / End 与色相回绕；Hex / RGB / HSV 文本输入与非法输入；启用 alpha 后的透明度滑块、`Edit Opacity` 与 `#AARRGGBB`；7 个复选框（含 `Alpha Enabled`）；More 展开 / 收起文本网格；Ring 形状点击的几何。dark / contrast / reduced 组做初始树、几何与外观像素断言；`--probe-disabled` 组核对禁用控件拒绝输入。修正过两处探针自身的问题：Hex 自动补 `#` 使读回比较失败，改为 `name == 'Hex' and current == '#' + text` 也算命中；文本替换改为整段重试并读回核对（焦点切换偶发丢 Backspace）。
- **单测与回归**：`cargo test --workspace --locked` 退出 0：`fluent-nsh` 库 **349 项通过**（基线 341，+8，均在 `color_picker.rs`：RGB↔HSV、往返、Hex ARGB 格式化与解析（含 6 位 + alpha → alpha 0）、`parse_number`、`wrap_channel`、`selection_is_light`），showcase 1 项，doctests 4 通过 / 5 ignored，无失败。`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo build --workspace --bins --locked` 均退出 0；`cargo deny --locked check` 退出 0（advisories / bans / licenses / sources ok；仅有既有 RUSTSEC-2026-0192、RUSTSEC-2026-0620 的未命中 advisory 警告）。日志 `target/colorpicker-validation.log`、`target/colorpicker-deny.log`。
- **文档检查**：`RUSTDOCFLAGS="-D warnings" cargo doc -p fluent-nsh --no-deps --locked` 退出 0（`target/doc-lib.log`，14.02 秒）。全工作区 `cargo doc --workspace --no-deps --locked` 在 fork cargo 的细粒度锁下会停在 `Blocking waiting for file lock on fluent-nsh-showcase`；官方 1.98 cargo 则先因长路径在 zstd-sys 的 `cl` 报 `D8050`、共用 target-dir 时又报 `E0514`（`nsh_core` 由 incompatible rustc 编译）。最终以 fork 源码 features.rs 里的临时开关 `__CARGO_TEMPORARY_FINE_GRAIN_LOCKING_OPT_OUT=1` 重编依赖后退出 0（5 分 29 秒，`target/doc-workspace.log`），无 rustdoc 警告。
- **限制与未验证**：不提供 `Orientation=Horizontal`、`ColorSpectrumComponents`（HueSaturation 以外的组合）与 `MinHue` / `MaxHue` 等分量范围属性；未加 WinUI 取色面获得焦点时的取色名 tooltip（无障碍 Value 已给出 HSV）。`Ctrl` 大步与取色面 30° / 0.10 步长按上游 `IncrementColorChannel` 的常见值实现并经探针验证方向与回绕；Opacity 输入在失焦前保留原始文本；文本非法值回滚以整个文本网格失焦为边界，字段间 Tab 不会立即规范化；启用 alpha 时 6 位 Hex 按 `#AARRGGBB` 解析（高两位成 alpha，与 WinUI `HexToRgba` 同一取舍）；棋盘格 4 DIP 为自定值；`change` 只给新颜色，不提供 WinUI 事件参数结构。未自动化真实输入法、实体指针 / 键盘、屏幕阅读器、其他 DPI 或平台，也未与 WinUI 并排对照字形或分帧录屏。

#### 审核修复：受控状态以调用方颜色为准（2026-12-26）

审核指出 P1：内部先改 `shown` 再调用 `change`，拒绝写回后 `color` 信号没变，effect 不再运行，显示状态与调用方永久不同步。修复把 HSV / alpha / `shown` 与最近一次确认快照收进 `ColorState`：每次修改调用 `change(c)` 后立即用 `color.get_untracked()` 读回——等于候选值则接受并记住快照；等于修改前确认值则恢复快照（含灰色时记住的色相）；其它值视为调用方修正并采用为新的编辑基准。延迟写回仍由 `color` effect 采用；外部修正、灰色 / 黑色的 HSV 记忆（`adopt` / `set_from_rgb` 保留色相、饱和度）同样处理。取色面、明度 / Alpha 滑块与 RGB / HSV / Hex / Opacity 字段均经过该对账；文本字段被拒绝时整体 `sync(Skip::Nothing)` 回滚。

回归测试（[`src/controls/color_picker.rs`](../src/controls/color_picker.rs)）：新增 4 项 —— `rejected_write_back_restores_the_confirmed_color_and_edit_base`、`external_correction_is_adopted_as_the_new_edit_base`、`delayed_write_back_is_adopted_by_the_color_effect`（在 `Runtime` 中装真实 `effect`）、`gray_and_black_keep_remembered_hsv_channels`。`cargo test -p fluent-nsh --lib color_picker --locked` 12 通过（原 8 + 4）；`cargo test --workspace --locked` 通过，库 353 项、showcase 1 项、doctest 4 通过 / 5 ignored（`target/colorpicker-review-tests.log`）。`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings` 退出 0；重新构建 `color_picker` 样张并重跑非交互探针 `python scripts/windows/smoke_color_picker.py --out target/probe/color-picker` 退出 0，`ColorPicker specimen: ok`（`target/colorpicker-review-probe.txt`）。[`docs/controls/color-picker.md`](controls/color-picker.md) 新增「受控颜色」一节并修正验证说明。拒绝 / 修正 / 延迟写回由无窗口的 `Runtime` 单测覆盖；原生探针仍只走接受路径，未新增拒绝交互的窗口探针。

#### 后续修正：按住取色面时选框保持 16 DIP（2026-12-26）

用户反馈「这圈在鼠标按住的时候不要放大保持原来的大小就可以」。此前为贴近 WinUI `PressedLarge`，按下取色面时选框从 16 DIP 变成 48 DIP；本轮有意偏离该状态，[`src/controls/color_picker.rs`](../src/controls/color_picker.rs) 删除 `PRESSED_SIZE = 48` 与 `panel_size`，选框位置改为按固定 `SELECTION_SIZE / 2` 计算、宽高始终 `px(SELECTION_SIZE)`（16 DIP），Box 与 Ring 都适用。`spectrum_held` 只保留给悬停不透明度 0.8 的门控，不再改变大小；滑块拇指未改。

[`scripts/windows/smoke_color_picker.py`](../scripts/windows/smoke_color_picker.py) 新增 `assert_held_selection`，在 light 组的 Ring 检查后，以白色选框描边定位并比较静止与按住 150 ms 的抓帧：修复前同一断言对旧二进制测得选框 **72×72 px（48 DIP）**并失败，期望约 24 px；修复后为 **24×24 px（16 DIP）**，且 `selection-rest.png` 与 `selection-held.png` 逐字节相等，探针打印 `held selection ring: 24x24 px, changed region: unchanged`。松开动作在 `finally` 中完成，探针仍只用窗口消息与 UIA，不占系统鼠标 / 前台。截图：[selection-rest.png](../target/probe/color-picker/selection-rest.png)、[selection-held.png](../target/probe/color-picker/selection-held.png)。

- **复验**：重新构建 `color_picker` 样张后 `python scripts/windows/smoke_color_picker.py --out target/probe/color-picker` 退出 0，light / dark / contrast / reduced / disabled 全部通过，末尾 `ColorPicker specimen: ok`（`target/colorpicker-ring-probe.txt`）。`cargo fmt --all --check` 退出 0；`cargo clippy --workspace --all-targets --locked -- -D warnings` 退出 0（`target/colorpicker-ring-clippy.log`）；`cargo test --workspace --locked` 退出 0：`fluent-nsh` 库 **353 项通过**、showcase 1 项、doctests 4 通过 / 5 ignored（`target/colorpicker-ring-tests.log`）。本轮未新增 Rust 单测，353 与受控颜色修复后的基线相同；按住选框的回归由上述原生探针覆盖。
- **动效与文档**：选框不随按下放大，静止与按住画面相同，无新增过渡帧；既有 dark / contrast / reduced 的改色后与 250 ms 后逐字节比较仍通过。 [`docs/controls/color-picker.md`](controls/color-picker.md) 的尺寸表、取色面交互、动效、已知偏差与探针覆盖已改为「按住不放大（16 DIP）」，并把不采用 WinUI `PressedLarge` 记为有意偏差。

## 2026-12-29 · DatePicker 与共享 Picker 部件

新增 WinUI `DatePicker` 三列日期字段与浮层，并把字段、循环选择器、浮层按钮和 `PickerFlyoutThemeTransition` 运动抽到共享模块，供其他选择器复用。分支 `DatePicker`（基线 `ae9534d`）；Windows 11 x64、150% DPI、NSH 0.11.1、rustc 1.98.0、cargo 1.102.0、Python 3.14.7。

新增 [`src/controls/date_picker.rs`](../src/controls/date_picker.rs)、[`src/controls/picker.rs`](../src/controls/picker.rs)、[`docs/controls/date-picker.md`](controls/date-picker.md)、[`showcase/src/bin/date_picker.rs`](../showcase/src/bin/date_picker.rs)、[`scripts/windows/smoke_date_picker.py`](../scripts/windows/smoke_date_picker.py) 与 [`scripts/windows/test_smoke_date_picker.py`](../scripts/windows/test_smoke_date_picker.py)；[`src/controls.rs`](../src/controls.rs) 导出 `DatePickerSettings`、`fluent_date_picker`、`fluent_date_picker_with_open`。共享改动：[`src/controls/picker.rs`](../src/controls/picker.rs) 提供 `PickerFrame` / `PickerMotion` / `picker_field` / `picker_presenter` / `looping_selector` / `nav_button` / `flyout_button`；[`src/globalization/mod.rs`](../src/globalization/mod.rs) 及 Windows / macOS 后端新增 `ClockIdentifier`、`DateField`、`DateOrder`、`Calendar::clock_is_twelve_hour` / `date_order` / `format_time`、`"day"` token 与时间默认格式，`Calendar::parts` 携带日号并增加 `with_day` / `shift_months` / `shift_years` / `month_start` / `year_start` 内部辅助。README（中英）、子系统索引与 WinUI 样式规范已同步，未改其他控件行为。

- **API 与状态**：`fluent_date_picker(date: impl Into<Prop<Option<CalendarDate>>>, settings: DatePickerSettings, change: impl Fn(Option<CalendarDate>) + 'static) -> impl IntoElement`；`fluent_date_picker_with_open` 增加受控 `open: Prop<Option<bool>>`、`default_open` 与 `on_open_change`。字段显示已提交日期或按语言本地化的占位（en `day/month/year`、zh `日/月/年`）；浮层从已提交日期开始预览（无值用 `today`）。Accept / Enter / Space / Alt+↑ / Alt+↓ 提交预览并关闭，预览与已提交相同则不回调；Dismiss / Escape / 浮层外点击丢弃预览。字段只在提交后更新。列顺序由 `Calendar::date_order()` 决定，RTL 反转；隐藏列时只保留可见列和分隔线。默认范围 `today ± 100` 年，按目标历法扩展到首/末天；`min_year > max_year` 时列空、Accept 只关闭；越界提交由 `effect` 夹取回传；月/年切换保留并夹取日号；日/月列循环、年列不循环。
- **外观与几何**：字段 `min_w 296 / max_w 456`、高 32 DIP、圆角 4、1 DIP 描边；列权重 78/132/78，列间 1 DIP；标题 14/20、下边距 4；浮层宽 = 字段宽、高 398 DIP、圆角 4、1 DIP 描边、32 DIP 阴影、`p.surface` 背景；内部 355 DIP 主机区 + 41 DIP Accept/Dismiss 行，高亮行 40 DIP（含边框 158.5–198.5 DIP），项高 40 DIP。150% DPI 探针 `light` 量得字段 450×48 px（300×32 DIP）、浮层 450×597 px（300×398 DIP），`vertical_offset_px = 30.5`（字段中心在浮层中心上方约 20.3 DIP，目标 20.5），`placement = center`。`near-bottom` 量得浮层 `[97, 997, 547, 1594]`、字段 `[97, 1516, 547, 1564]`，底边夹在工作区底部上方 6 px（4 DIP）、水平居中，`vertical_offset_px = -244.5`（约 +163 DIP），`placement = clamped`。截图与几何 JSON 在 `target/date_picker-smoke/<case>/`（本地产物，不入库）。
- **上游与动效核对（独立验收项）**：对照 WinUI `DatePicker` / `LoopingSelector` 模板与 `PickerFlyoutThemeTransition`（`s_OpenDuration=250`、`s_CloseDuration=167`、`s_OpacityChangeDuration=83`、`s_OpacityChangeBeginTime=84`、`SplitOpen` closedRatio 0.50、`SplitClose` closedRatio 0.15、`cubic-bezier(0,0,0,1)`）。只裁剪浮层内容，不缩放内容；裁剪带围绕 `OffsetFromCenter = fieldCenter − flyoutCenter` 纵向缩放。打开从 `closed_clip_scale(offset, 398, 0.50)` 到 `2 × (0.5 + |offset| / 398)`；关闭从当前比例到 `closed_clip_scale(offset, 398, 0.15)`，透明度前 84 ms 保持后 83 ms 线性淡出。未夹取时打开 0.5 → 1.1030151、关闭到 0.15；近底部夹取时实测 offset +163 DIP，打开 0.8190955 → 1.8190955，首可见裁剪带贴浮层底边（顶边 199 DIP、高约 200 DIP），证明裁剪中心随实际字段位置移动。`overlay.on_position` 取得放置后结合 `watch_measure` 的字段页面中心计算真实 offset 再启动动画；关闭淡出完成才卸载，关闭期间 `pointer_events = None`；减少动效直接到终态 / 卸载。探针实测（150% DPI，毫秒以点击前 `perf_counter` 为起点）：`light` 打开首可见 90.1 ms、首帧高 300 px → 终帧 597 px、裁剪变化 230.7 ms、最后变化 320.8 ms；关闭保持到 104.6 ms、最后可见 191.7 ms、卸载 202.1 ms、淡出 87.1 ms、裁剪变化 177.6 ms、597 → 92 px；`outside-hide` 保持 97.8 ms、最后可见 192.6 ms、卸载 204.1 ms、淡出 94.8 ms、裁剪 179.7 ms、597 → 90 px；`near-bottom` 打开首可见 81.9 ms、首帧高 299 px → 597 px、裁剪 237.4 ms、最后变化 319.3 ms，关闭保持 105.4 ms、最后可见 191.3 ms、卸载 202.1 ms、淡出 85.9 ms、裁剪 178.8 ms；`reduced-motion` 打开首帧即 597 px、关闭无淡出中间帧；`interrupt_show`（打开首帧后 Escape）与 `interrupt_hide`（关闭淡出途中重开）均通过，弹窗不重挂载、日期与回调次数不变。未做 WinUI 实际运行的分帧录像对照。
- **非交互原生探针**：`python scripts/windows/smoke_date_picker.py --exe target/debug/date_picker.exe --out target/date_picker-smoke` 退出 0，末尾 `date_picker: passed`（`target/datepicker-final/probe.log`，产物 `target/date_picker-smoke/<case>/`）。只用 `PostMessageW` 窗口消息、UIA 与 `PrintWindow` 抓图，不移动系统鼠标、不激活或移动窗口，无 `SendInput` / `SetForegroundWindow` / `AttachThreadInput`。六组用例：`light` 覆盖几何、打开/关闭/外部关闭轨迹、Accept/Dismiss/Escape/外部点击、键盘循环与列焦点移动、双向中断；`dark`、`high-contrast-preview` 做主题外观与几何断言；`reduced-motion` 验证直接终态；`disabled` 验证禁用字段拒绝打开；`near-bottom` 验证夹取定位与底边锚定裁剪轨迹。反例测试 `python -m unittest discover -s scripts/windows -p 'test_smoke_date_picker.py'` 21 项通过（`target/datepicker-final/counterexample.log`），覆盖裁剪高度倒退、顶边下移、底边上移、打开淡入、缺少中间高度、起始过高、未到全高、时长过快/过慢、关闭裁剪上升/反向、未收缩到 15%、透明度上升、缺少 84 ms 保持、缺少中间透明度、淡出过快、淡出中消失、窗口闪烁、淡出后滞留和未卸载。
- **单测与回归**：`cargo test --workspace --locked` 退出 0：`fluent-nsh` 库 **399 项通过**（基线 379，+20：`date_picker` 14 项 + 共享 `picker` 6 项），showcase 各二进制 4 项通过（含 `date_picker` 样张 1 项），doctests 5 通过 / 5 ignored，无失败（`target/datepicker-final/test.log`）。`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo build --workspace --bins --locked` 均退出 0（`target/datepicker-final/{fmt,clippy,build-bins}.log`）；`cargo deny --locked check` 退出 0（advisories / bans / licenses / sources ok，`target/datepicker-final/deny.log`）。
- **文档检查**：`RUSTDOCFLAGS="-D warnings" cargo doc -p fluent-nsh --no-deps --locked -j 1` 与 `cargo doc -p fluent-nsh-showcase --lib --no-deps --locked -j 1` 退出 0（`target/datepicker-final/doc-lib.log`、`doc-showcase-lib.log`）。全工作区 `cargo doc --workspace --no-deps --locked` 与单二进制 `--bin date_picker` 在 fork cargo 1.102 的细粒度锁下停在 `Blocking waiting for file lock on fluent-nsh-showcase (83941b42ef5c3728)`；设置 `__CARGO_TEMPORARY_FINE_GRAIN_LOCKING_OPT_OUT=1` 会重编依赖后仍停在 showcase 文档阶段，未完成全工作区 bin 文档检查。
- **限制与未验证**：未实现完整 WinUI 日期格式模板语法、`HeaderTemplate`、`Description`、`SelectedDateFormat`、`DayOfWeekFormat` 及全部历法显示细节；字段宽度固定 296–456 DIP、字体不随系统文字大小缩放；浮层用 `p.surface` 实色近似 Acrylic、32 DIP 阴影近似官方阴影；多显示器 / 负坐标 / DPI 切换中移动未验证；字段是 NSH 按钮，不暴露官方 `ValuePattern`；未验证屏幕阅读器、IME、触摸、真实系统高对比度 / 减少动效开关；macOS 时钟/日期格式仅做源码静态检查，未交叉编译或运行真实窗口；未与 WinUI 并排对照字形或分帧录屏。

#### 后续修正：关闭淡出期间保留预览（2026-12-29）

实现 TimePicker 时发现同一共享模式下的视觉回跳：Dismiss / Escape / 外部点击若在请求关闭前立即清空预览，浮层在 167 ms 关闭裁剪与淡出期间仍挂载，循环选择器会从预览日期滚回已提交日期并移动悬停行背景。修正 [`src/controls/date_picker.rs`](../src/controls/date_picker.rs) 的 `dismiss` 只调用 `change_open(false)`，保留最后预览直到卸载；下一次打开时既有 `open` 分支从 `selected_date` 重建预览，因此丢弃语义不变。同步更新 [`docs/controls/date-picker.md`](controls/date-picker.md) 的值语义与动效说明。

复验：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`（库 **399 项通过**、showcase 4 项、doctests 5 通过 / 5 ignored）与 `cargo build -p fluent-nsh-showcase --bin date_picker --locked` 均退出 0（`target/datepicker-final/{fmt,clippy,test,build-date-picker}.log`）。重新构建的 `target/debug/date_picker.exe`（sha256 `d00cd6da615556ac012fbcf50da477f9fd3fd6f36fd69b2938f0202ac085fb47`）上 `python scripts/windows/smoke_date_picker.py --exe target/debug/date_picker.exe --out target/date_picker-smoke` 六组用例全部通过、`date_picker: passed`（`target/datepicker-final/probe.log`），反例测试 21 项通过（`target/datepicker-final/counterexamples.log`）。探针仍只用 `PostMessageW` / UIA / `PrintWindow`，不占用鼠标与窗口。

#### 后续修正：分隔线宽度改为 1 DIP（2026-12-29）

按用户要求，将 DatePicker 字段与浮层中列间灰色分隔线从 2 DIP 改为 **1 DIP**，与 TimePicker 统一：[`src/controls/date_picker.rs`](../src/controls/date_picker.rs) 两处 `.w(px(2.0))` 改为 `.w(px(1.0))`，颜色仍为字段 `p.border` / 浮层 `p.section_border` / 高对比度 `p.ink`。同步更新 [`docs/controls/date-picker.md`](controls/date-picker.md)、[`docs/winui-style-guide.md`](winui-style-guide.md) 与本节几何记录。字段宽度、列权重、浮层尺寸、定位、交互与动画均未改。

复验：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`（库 **399 项通过**、showcase 4 项、doctests 5 通过 / 5 ignored）与 `cargo build -p fluent-nsh-showcase --bin date_picker --locked` 均退出 0（`target/datepicker-final/{fmt,clippy,test,build-date-picker}.log`）。重新构建的 `target/debug/date_picker.exe`（sha256 `f06febc99b32f42176f34eef5e143a66234dc9a888a4ce61c5878a897304c345`）上 `python scripts/windows/smoke_date_picker.py --exe target/debug/date_picker.exe --out target/date_picker-smoke` 六组用例通过、`date_picker: passed`（`target/datepicker-final/probe.log`；连续两次通过）。本轮未新增分隔线像素宽度断言，宽度由源码与截图复核。

#### 后续修正：删除关闭动画、CalendarView 同源上下箭头与悬停收敛（2026-12-29）

按用户四项要求调整共享 picker 与 DatePicker：[`src/controls/picker.rs`](../src/controls/picker.rs) 删除 `PickerMotion` 的关闭动画（`value()`、`close()`、`CLOSE_*` 常量与 `frame_at_close` 全部移除），关闭分支取消打开任务、把帧落到 `OPEN_END`，通过 `after_render` 回焦字段并在下一次提交卸载，不再有 `closing` 信号或 `pointer_events` 切换；[`src/controls/date_picker.rs`](../src/controls/date_picker.rs) 同步移除 `closing` 与减少动效的关闭分支。上下箭头改用本地图标包 `caret_up` / `caret_down`（`icon_variant(glyph, 12, IconStyle::Filled, None).svg_markup()`，16 DIP），与 [`src/controls/calendar_view.rs`](../src/controls/calendar_view.rs) 的翻页按钮同源，不再自绘 8 DIP chevron。`nav_button` 根节点底色始终为不透明 `p.surface`，悬停/按下改为绝对定位子层叠加 `subtle_fill_hover` / `subtle_fill_pressed`（高对比度悬停叠加 `action_text`、前景 `action`），不会透出后面的列内容；按钮仅在列 `on_mouse_leave` 时卸载，列 `on_mouse_move` 跟踪顶部/底部 34 DIP 导航区。`looping_selector` 新增 `stepping` 与 `nav_over` 信号：步进滚动动画完成前（`offset.timing` future 配合代号守卫）或指针位于导航区时移除行的悬停/选中临时类，按上下按钮切换过程中不出现闪现的悬停样式。同步更新 [`docs/controls/date-picker.md`](controls/date-picker.md)、[`docs/winui-style-guide.md`](winui-style-guide.md)、[`docs/subsystems/README.md`](subsystems/README.md)、[`README.md`](../README.md) 与 [`README.zh-CN.md`](../README.zh-CN.md)；[`scripts/windows/smoke_date_picker.py`](../scripts/windows/smoke_date_picker.py) 的 `check_hide` 改为即时关闭断言并新增 `reopen_after_close`，[`scripts/windows/test_smoke_date_picker.py`](../scripts/windows/test_smoke_date_picker.py) 重写关闭反例。

- **动效实测（独立验收项）**：150% DPI、非交互探针（仅 `PostMessageW` / UIA / `PrintWindow`，不移动真实鼠标、不激活窗口），`target/debug/date_picker.exe` sha256 `d5ea23f05704ab34e6e637468f0e932ad3f26920aa8e1f95e3c578243b72e452`。打开仍为官方 250 ms 裁剪扩展：`light` 首可见 90.5 ms、首帧高 300 px（200 DIP）→ 终帧 597 px（398 DIP）、裁剪变化 227.8 ms、最后变化 318.3 ms；`near-bottom` 首可见 84.3 ms、299 → 597 px、裁剪变化 241.8 ms、最后变化 326.1 ms。关闭为即时卸载：`light` 仅 1 个可见帧、完整 597 px 且样本 255（不透明）、最后一次可见后 15.3 ms 卸载；`outside-hide` 2 个完整不透明帧、最后可见后 23.5 ms 卸载；`near-bottom` 1 个完整不透明帧、12.8 ms 卸载；`reduced-motion` 打开首帧即 597 px、关闭无裁剪高度变化与淡出中间帧。`interrupt_show` 在打开首帧后 Escape 直接卸载且 0.45 s 内无重挂载；`reopen_after_close` 在 Dismiss 提交后立即点击字段保持打开与 `Expanded`、0.45 s 内不卸载，日期与回调次数不变。
- **悬停与图标验证**：Rust 无窗口单测向 Core 派发 `MouseEnter`/`MouseMove`/`MouseLeave`，断言列悬停前不挂载 Previous/Next、悬停后挂载且按钮背景 alpha 为 1.0 且非透明、指针位于顶部导航区时按钮保持挂载、按 Next 后选中月份变化、移出列后按钮卸载；`picker_nav_icons_are_calendar_view_caret_svgs` 断言 `caret_up` / `caret_down` 渲染结果与 `icon_variant(..., 12, IconStyle::Filled, None)` 完全一致且 `viewBox="0 0 12 12"`。NSH Windows 输入在合成 `PostMessageW` 鼠标移动且真实光标不在弹窗上时会立即收到 `WM_MOUSELEAVE` 并清除悬停，因此未通过非交互探针抓取真实悬停截图（未移动真实鼠标）；悬停显示、不透明底与切换期间抑制悬停由上述无窗口单测覆盖。
- **命令与结果**：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`（库 **399 项通过**，showcase 各二进制通过，doctests 5 通过 / 5 ignored）、`cargo build --workspace --bins --locked`、`cargo deny --locked check`、`CARGO_PROFILE_DEV_DEBUG=0 RUSTDOCFLAGS="-D warnings" cargo doc -p fluent-nsh --no-deps --locked -j 1` 与 `-p fluent-nsh-showcase --lib` 均退出 0（`target/datepicker-final/{fmt,clippy,test,build-bins,deny,doc-lib,doc-showcase-lib}.log`）。`python scripts/windows/smoke_date_picker.py --exe target/debug/date_picker.exe --out target/date_picker-smoke` 六组用例全部通过、`date_picker: passed`（`target/datepicker-final/probe.log`）；反例测试 14 项通过（`target/datepicker-final/counterexamples.log`），覆盖打开裁剪倒退/顶边下移/底边上移/淡入/缺少中间高度/起始过高/未到全高/时长异常，以及关闭裁剪收缩、关闭淡出、关闭后未卸载、关闭后滞留过久、关闭前无完整可见帧。全工作区 bin 文档仍受 fork cargo 1.102 细粒度锁限制，未完成。

#### 后续修正：循环列首尾回绕补回滚动动画（2026-12-29）

用户反馈 12 月切到 1 月时动画消失、1 月切回 12 月也没有动画，而 1 月到 2 月正常。根因在共享 [`src/controls/picker.rs`](../src/controls/picker.rs) 的 `looping_selector`：旧实现发现下一步将跨出中心副本（`v < len` 或 `v >= 2 * len`）时先把视觉索引预归位到另一副本，并把该情况当作立即 `offset.set`，因此循环列的首尾回绕跳过了 250 ms 滚动；普通步进仍走 `offset.timing`，所以 1 月→2 月有动画。现在回绕步进先在当前三副本范围内向相邻副本启动 `offset.timing(target, 250 ms, cubic-bezier(0,0,0,1))`，滚动结束且代号仍匹配后，把 `visual` 与 `offset` 一次性归位到中心副本中同一逻辑项的等价位置（视觉无跳变）；动画中途新步进仍停止旧动画并更新代号，旧归位被忽略；快速连续步进超出三副本范围、`|delta| > 6`、`Home`/`End`、数据长度变化与减少动效仍直接落到中心副本/终态。同步在 [`src/controls/date_picker/tests.rs`](../src/controls/date_picker/tests.rs) 新增 `month_wrap_steps_animate_in_both_directions`，断言 12 月→1 月、1 月→12 月、12 月→1 月与 1 月→2 月都产生目标偏移的 250 ms `Timing` 动画；[`scripts/windows/smoke_date_picker.py`](../scripts/windows/smoke_date_picker.py) 的 `light` 用例新增 `check_month_wrap_animation`，用选中行带质心非侵入测量四次步进并写入 `target/date_picker-smoke/light/wrap-animation.json`。

- **动效实测（独立验收项）**：150% DPI、非交互探针（仅 `PostMessageW` / UIA / `PrintWindow`，不移动真实鼠标、不激活窗口），`target/debug/date_picker.exe` sha256 `e7a4717b88698ced1d620995c35764fb71f5e0cd8f42e4db4d43917177ae651b`。月列 12 月→1 月（回绕）：峰值位移 60 px（40 DIP）、11 个移动帧、变化跨度 146.2 ms、首帧偏差 15.2 ms，稳定到 `January`；1 月→12 月（反向回绕）：60 px、12 帧、141.2 ms、10.9 ms，稳定到 `December`；12 月→1 月再次回绕：60 px、13 帧、151.9 ms、12.3 ms，稳定到 `January`；1 月→2 月（普通步进）：60 px、12 帧、147.1 ms、10.4 ms，稳定到 `February`。四次质心轨迹均单调移向高亮行中心 323.5 px，与 250 ms `cubic-bezier(0,0,0,1)` 曲线一致，回绕与普通步进无差异。
- **命令与结果**：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`（库 **400 项通过**，showcase 各二进制通过，doctests 5 通过 / 5 ignored）、`cargo build --workspace --bins --locked`、`cargo deny --locked check`、`CARGO_PROFILE_DEV_DEBUG=0 RUSTDOCFLAGS="-D warnings" cargo doc -p fluent-nsh --no-deps --locked -j 1` 与 `-p fluent-nsh-showcase --lib` 均退出 0（`target/datepicker-final/{fmt,clippy,test,build-bins,deny,doc-lib,doc-showcase-lib}.log`）。`python scripts/windows/smoke_date_picker.py --exe target/debug/date_picker.exe --out target/date_picker-smoke` 六组用例全部通过、`date_picker: passed`（`target/datepicker-final/probe.log`）；反例测试 14 项通过（`target/datepicker-final/counterexamples.log`）。同步更新 [`docs/controls/date-picker.md`](controls/date-picker.md) 的交互、动效表、实现要点与探针说明。

#### 后续修正：选择器步进时长对齐官方单步速度（2026-12-29）

用户反馈选择器上下切换动画比官方慢。核对 WinUI 源码：`LoopingSelector::SelectNextItem` / `SelectPreviousItem` 通过 `ScrollViewer::ChangeViewWithOptionalAnimation` 使用 DManip `ZoomToRect` 默认动画，没有公开固定时长；在本机 Windows 11 用最小 WinUI 3 程序实测 `ScrollViewer.ChangeView(null, +40, null, false)` 单步 40 DIP 总时长约 174–186 ms（四次：186.0 / 175.8 / 180.5 / 174.0 ms，50% 约 17–33 ms、90% 约 78–89 ms、99% 约 139–150 ms），160 DIP 约 216 ms。将共享 [`src/controls/picker.rs`](../src/controls/picker.rs) 的 `SELECT_MS` 从 250 ms 调整为 **180 ms**，曲线保持 `cubic-bezier(0,0,0,1)`，以近似官方单步 40 DIP 速度；打开动画 `OPEN_MS = 250 ms` 不变。[`src/controls/date_picker/tests.rs`](../src/controls/date_picker/tests.rs) 的回绕回归断言改为 180 ms；同步更新 [`docs/controls/date-picker.md`](controls/date-picker.md)。

- **动效实测（独立验收项）**：150% DPI、非交互探针（仅 `PostMessageW` / UIA / `PrintWindow`，不移动真实鼠标、不激活窗口），`target/debug/date_picker.exe` sha256 `c4a575a4193c99be753ac389e838159a14c8bb0e02d363a14fd955216749e0a5`。月列 12 月→1 月（回绕）：峰值位移 60 px（40 DIP）、7 个移动帧、变化跨度 91.3 ms、首帧偏差 11.2 ms；1 月→12 月（反向回绕）：60 px、9 帧、98.3 ms、11.0 ms；12 月→1 月再次回绕：60 px、9 帧、103.4 ms、11.1 ms；1 月→2 月（普通步进）：60 px、9 帧、104.3 ms、10.7 ms；选中项分别稳定在 `January`/`December`/`January`/`February`。可见移动跨度较原 250 ms 的 141–152 ms 缩短约三分之一，与官方单步实测更接近。
- **命令与结果**：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`（库 **400 项通过**，showcase 与 doctests 通过）、`cargo build --workspace --bins --locked` 均退出 0（`target/datepicker-final/{fmt,clippy,test,build-bins}.log`）。`python scripts/windows/smoke_date_picker.py --exe target/debug/date_picker.exe --out target/date_picker-smoke` 六组用例全部通过、`date_picker: passed`（`target/datepicker-final/probe.log`）；反例测试 14 项通过（`target/datepicker-final/counterexamples.log`）。

#### 后续修正：步进滚动期间隐藏选中行灰色背景（2026-12-29）

用户指出选择器切换过程中会闪现与悬停相同的灰色样式。根因是共享 [`src/controls/picker.rs`](../src/controls/picker.rs) 的 `looping_selector` 仅通过 `stepping` 抑制了 CSS 悬停类，选中行的 `subtle_fill_hover` 背景仍绑定在 `visual == vi` 上并随滚动列一起移动；高亮带本身是固定 accent 色块，灰色选中行经过带外区域时就像一块移动的悬停背景。现在选中行背景条件收紧为 `visual == vi && !stepping`，只有列停稳于高亮行后才显示（高对比度 `action` 同样受控），文字颜色仍在 `visual == vi` 时使用 `on_accent`/`action_text`，滚动结束后恢复灰底。同步更新 [`src/controls/date_picker/tests.rs`](../src/controls/date_picker/tests.rs)：`month_wrap_steps_animate_in_both_directions` 断言步进动画期间月列 `January` 选中行背景 alpha 为 0；[`scripts/windows/smoke_date_picker.py`](../scripts/windows/smoke_date_picker.py) 的 `wrap-animation` 改为对高亮带外列文字暗度剖面做互相关来测位移，并逐帧断言高亮带外灰色行像素为 0，[`scripts/windows/test_smoke_date_picker.py`](../scripts/windows/test_smoke_date_picker.py) 新增移动灰色行与瞬跳无动画反例。同步更新 [`docs/controls/date-picker.md`](controls/date-picker.md)。

- **动效实测（独立验收项）**：150% DPI、非交互探针（仅 `PostMessageW` / UIA / `PrintWindow`，不移动真实鼠标、不激活窗口），`target/debug/date_picker.exe` sha256 `1696144a3febe756fb85901e17ad1fe8f10108157d2889836d02fad6c16f3b94`。月列 12 月→1 月（回绕）：峰值位移 60 px（40 DIP）、10 个移动帧、变化跨度 115.3 ms；1 月→12 月（反向回绕）：60 px、10 帧、122.3 ms；12 月→1 月再次回绕：60 px、9 帧、116.7 ms；1 月→2 月（普通步进）：60 px、11 帧、125.8 ms；四次高亮带外灰色像素均为 0，选中项分别稳定在 `January`/`December`/`January`/`February`，轨迹写入 `target/datepicker-final/probe/light/wrap-animation.json`。
- **命令与结果**：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`（库 **400 项通过**，showcase 与 doctests 通过）、`cargo build --workspace --bins --locked`、`cargo deny --locked check`、`CARGO_PROFILE_DEV_DEBUG=0 RUSTDOCFLAGS="-D warnings" cargo doc -p fluent-nsh --no-deps --locked -j 1` 与 `-p fluent-nsh-showcase --lib` 均退出 0（`target/datepicker-final/{fmt,clippy,test,build-bins,deny,doc-lib,doc-showcase-lib}.log`）。`python scripts/windows/smoke_date_picker.py --exe target/debug/date_picker.exe --out target/datepicker-final/probe` 六组用例全部通过、`date_picker: passed`（`target/datepicker-final/probe.log`）；反例测试 17 项通过（`target/datepicker-final/counterexamples.log`）。

## 2026-12-29 · TimePicker（复用共享 Picker 部件）

新增 WinUI `TimePicker` 小时/分钟/（上午下午）时间字段与浮层，字段、浮层、循环选择器、按钮和 `PickerFlyoutThemeTransition` 全部复用 DatePicker 建立的共享模块，不另起一套选择器。分支 `TimePicker`（基线 `774cf35`，并包含 DatePicker 后续修正 `356fb8d`、`182752c`、`1927516`、`404c077`、`59ace0d`、`0caf165`）；Windows 11 x64、150% DPI、NSH 0.11.1、rustc 1.98.0、cargo 1.102.0、Python 3.14.7。

新增 [`src/controls/time_picker.rs`](../src/controls/time_picker.rs)、[`src/controls/time_picker/tests.rs`](../src/controls/time_picker/tests.rs)、[`docs/controls/time-picker.md`](controls/time-picker.md)、[`showcase/src/bin/time_picker.rs`](../showcase/src/bin/time_picker.rs)、[`scripts/windows/smoke_time_picker.py`](../scripts/windows/smoke_time_picker.py) 与 [`scripts/windows/test_smoke_time_picker.py`](../scripts/windows/test_smoke_time_picker.py)；[`src/controls.rs`](../src/controls.rs) 导出 `TimePickerSettings`、`TimeOfDay`、`fluent_time_picker`、`fluent_time_picker_with_open` 并再导出 `ClockIdentifier`。[`src/globalization/mod.rs`](../src/globalization/mod.rs) 新增 `TimeField`、`TimeOrder` 与 `Calendar::time_order(clock)`，[`src/globalization/windows.rs`](../src/globalization/windows.rs) 用 `DateTimeFormatter` 的 `"hour minute"` 模式定位 `{hour` / `{minute` / `{period` 并读取 `"month.full"` 的 RTL 标记，[`src/globalization/macos.rs`](../src/globalization/macos.rs) 用 `NSDateFormatter` 本地化模板 `hmm` / `Hmm` 与 RTL 标记实现同一接口。[`scripts/windows/specimen_cli.py`](../scripts/windows/specimen_cli.py) 向后兼容地增加 `extra_flags` 参数。README（中英）、子系统索引、WinUI 样式规范与 `date-picker.md` 的共享说明已同步；`src/controls/picker.rs` 与 `src/controls/date_picker.rs` 在 TimePicker 提交中未改（后者随基线包含 DatePicker 关闭预览修正与 1 DIP 分隔线）。

- **API 与状态**：`fluent_time_picker(time: impl Into<Prop<Option<NaiveTime>>>, settings: TimePickerSettings, change: impl Fn(Option<NaiveTime>) + 'static) -> impl IntoElement`；`fluent_time_picker_with_open` 增加受控 `open: Prop<Option<bool>>`、`default_open` 与 `on_open_change`。`TimePickerSettings` 默认 `header = None`、`clock = System`、`minute_increment = 1`、`language = English`、`disabled = false`。字段显示已提交时间或本地化占位（en `hour/minute/AM`、zh `小时/分钟/上午`）；浮层从已提交时间开始预览（无值用当前本地时间）。Accept / Enter / Space / Alt+↑ / Alt+↓ 提交预览并关闭，预览等于夹取后的已提交时间则不重复回调；Dismiss / Escape / 浮层外点击丢弃预览。秒被忽略、分钟向下夹到增量（增量 0 只显示 `00`，>59 按 59），启动/变化时夹取结果经 `effect` 回传。12 小时制小时项 `12,1..11`、时段 `AM/PM`（中文 `上午/下午`）不循环；24 小时制 `0..23` 两列并隐藏时段列；小时列始终循环，分钟列仅在增量为 1–59 时循环。列顺序读取 `Calendar::time_order(clock)`：en 12/24 小时为小时/分钟/时段，zh 12 小时为时段/小时/分钟，ar-SA 12/24 小时 RTL 为小时/分钟/时段且 `rtl = true`（单元测试与 Windows 原生格式器核对）。关闭不播放动画，卸载前保留最后预览，下一次打开再重建，避免选择器在关闭过程中回跳。
- **外观与几何**：字段 `min_w 242 / max_w 456`、样张宽 300 DIP、高 32 DIP、圆角 4、1 DIP 描边；等宽星号列 `* / Auto / * / Auto / *`，列间 1 DIP 分隔线；标题 14/20、下边距 4；字段文字 14/20、上 3 下 6 内边距且居中；浮层宽 = 字段宽、高 398 DIP、圆角 4、1 DIP 描边、32 DIP 阴影、`p.surface` 背景；内部 355 DIP 主机区 + 41 DIP Accept/Dismiss 行，高亮行 40 DIP 跨全部列并位于主机区顶部 157.5 DIP（含边框 158.5–198.5 DIP），项高 40 DIP；Accept 与 Dismiss 均使用左 2 右 4 外边距、高 33、图标 16。150% DPI 探针 `light` 量得字段 450×48 px（300×32 DIP）、浮层 450×597 px（300×398 DIP），`vertical_offset_px = 30.5`（字段中心在浮层中心上方约 20.3 DIP，目标 20.5），`placement = center`。`near-bottom` 量得浮层 `[97, 997, 547, 1594]`、字段 `[97, 1516, 547, 1564]`，底边夹在工作区底部上方 6 px（4 DIP）、水平居中，`vertical_offset_px = -244.5`（约 +163 DIP），`placement = clamped`。截图、轨迹与几何 JSON 在 `target/time_picker-smoke/<case>/`（本地产物，不入库）。
- **上游与动效核对（独立验收项）**：对照 WinUI `TimePicker` / `TimePickerFlyoutPresenter` / `LoopingSelector` 模板与共享 `PickerFlyoutThemeTransition`（`s_OpenDuration=250`、`SplitOpen` closedRatio 0.50、`cubic-bezier(0,0,0,1)`）；按用户要求删除官方 167 ms 关闭裁剪与 83 ms 淡出，关闭直接卸载。只裁剪浮层内容，不缩放内容；裁剪带围绕 `OffsetFromCenter = fieldCenter − flyoutCenter` 纵向缩放。打开从 `closed_clip_scale(offset, 398, 0.50)` 到 `2 × (0.5 + |offset| / 398)`；未夹取时 0.5 → 1.1030151，近底部夹取时 offset +163 DIP，打开 0.8190955 → 1.8190955，首可见裁剪带贴浮层底边（顶边 199 DIP）。`overlay.on_position` 取得放置后结合 `watch_measure` 的字段页面中心计算真实 offset 再启动动画；关闭取消打开任务、经 `after_render` 回焦并在下一次提交卸载；减少动效直接到终态 / 卸载。探针实测（150% DPI，毫秒以点击前 `perf_counter` 为起点）：`light` 打开首可见 63.0 ms、首帧高 300 px → 终帧 597 px、裁剪变化 227.9 ms、最后变化 290.9 ms；关闭仅 1 个完整 597 px 不透明帧、最后可见后 12.2 ms 卸载；`outside-hide` 1 个完整不透明帧、10.6 ms 卸载；`near-bottom` 打开首可见 62.7 ms、首帧高 345 px → 597 px、裁剪 233.8 ms、最后变化 296.5 ms，关闭 1 个完整不透明帧、11.1 ms 卸载；`reduced-motion` 打开首帧即 597 px、关闭 1 个完整不透明帧、10.1 ms 卸载；`interrupt_show`（打开首帧后 Escape）直接卸载且 0.45 s 内无重挂载；`reopen_after_close`（Dismiss 后立即重开）保持打开与 `Expanded`、0.45 s 内不卸载，时间与回调次数不变。未做 WinUI 实际运行的分帧录像对照。
- **非交互原生探针**：`python scripts/windows/smoke_time_picker.py --exe target/debug/time_picker.exe --out target/time_picker-smoke` 退出 0，末尾 `time_picker: passed`（`target/timepicker-final/probe.log`，产物 `target/time_picker-smoke/<case>/`）。只用 `PostMessageW` 窗口消息、UIA 与 `PrintWindow` 抓图，不移动系统鼠标、不激活或移动窗口，无 `SendInput` / `SetForegroundWindow` / `AttachThreadInput`。九组用例：`light` 覆盖几何、打开/立即关闭/外部关闭轨迹、关闭后立即重开、Accept/Dismiss/Escape/外部点击、键盘列移动与循环（含分钟 60 项列表相邻项点击）、打开中断；`dark`、`high-contrast-preview` 做主题外观与几何断言；`reduced-motion` 验证直接终态；`disabled` 验证禁用字段拒绝打开；`near-bottom` 验证夹取定位与底边锚定裁剪轨迹；`24-hour` 验证无时段列、两列与键盘步进；`minute-increment` 用 13:47 启动验证 15 分钟增量夹取回传、列表项 00/15/30/45 与提交 13:30；`chinese` 验证列名/时段/顺序为时段、小时、分钟并提交 13:44。反例测试 `python -m unittest discover -s scripts/windows -p 'test_smoke_time_picker.py'` 14 项通过（`target/timepicker-final/counterexamples.log`），覆盖打开裁剪高度倒退、顶边下移、底边上移、打开淡入、缺少中间高度、起始过高、未到全高、时长过快/过慢，以及关闭裁剪收缩、关闭淡出、关闭后未卸载、关闭后滞留过久、关闭前没有完整可见帧。
- **单测与回归**：`cargo test --workspace --locked` 退出 0：`fluent-nsh` 库 **413 项通过**（基线 399，+14：`time_picker` 14 项，共享 `picker` 6 项沿用），showcase 各二进制 5 项通过（`calendar_date_picker`、`calendar_view`、`date_picker`、`time_picker`、`toggle_split_button` 各 1 项），doctests 5 通过 / 5 ignored，无失败（`target/timepicker-final/test.log`）。`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo build --workspace --bins --locked` 均退出 0（`target/timepicker-final/{fmt,clippy,build}.log`）；`cargo deny --locked check` 退出 0（advisories / bans / licenses / sources ok，`target/timepicker-final/deny.log`）。探针用二进制 `target/debug/time_picker.exe`，sha256 `9094a4856174333c3633e64ce132316daf624df993ef31167dfad5a80fe31ca0`。
- **文档检查**：`CARGO_PROFILE_DEV_DEBUG=0 RUSTDOCFLAGS="-D warnings" cargo doc -p fluent-nsh --no-deps --locked -j 1` 与 `cargo doc -p fluent-nsh-showcase --lib --no-deps --locked -j 1` 退出 0（`target/timepicker-final/doc-lib.log`、`doc-showcase-lib.log`）。全工作区 `cargo doc --workspace --no-deps --locked` 与单二进制 `--bin time_picker` 在 fork cargo 1.102 的细粒度锁下仍不可用（与 DatePicker 相同的锁等待，未完成全工作区 bin 文档检查）。
- **限制与未验证**：未实现 `SelectedTime` 与 `Time` 双值、`HeaderTemplate`、`Description`、`LightDismissOverlayMode` 等模板/宿主属性；占位与列名仅内置英文/中文，其他语言时段/数字走原生格式器；`MinuteIncrement` 大于 59 夹到 59；字段宽度固定 242–456 DIP、字体不随系统文字大小缩放；浮层用 `p.surface` 实色近似 Acrylic、32 DIP 阴影近似官方阴影；RTL 仅验证列顺序逻辑与原生格式器输出，未在真实 RTL 系统验证文字方向、图标镜像或定位；多显示器 / 负坐标 / DPI 切换中移动未验证；字段是 NSH 按钮，不暴露官方 `ValuePattern`；未验证屏幕阅读器、IME、触摸、真实系统高对比度 / 减少动效开关；macOS 时间顺序与格式仅做源码静态检查，未交叉编译或运行真实窗口；未与 WinUI 并排对照字形或分帧录屏。

#### 后续修正：同步删除关闭动画、同源上下箭头与悬停收敛（2026-12-29）

TimePicker 复用 DatePicker 的共享 picker，因此在 DatePicker 提交 `1927516` 后同步获得：关闭无动画直接卸载（[`src/controls/time_picker.rs`](../src/controls/time_picker.rs) 移除 `closing`、减少动效关闭分支与 `pointer_events` 切换，关闭经 `after_render` 回焦并在下一次提交卸载）；上下箭头改用本地 `caret_up` / `caret_down`（12 px Filled，16 DIP，同 CalendarView）；导航按钮底色始终不透明 `surface`，悬停/按下以叠加层显示；按钮仅在指针移出所在列时卸载，步进滚动与导航区抑制行悬停样式。[`docs/controls/time-picker.md`](controls/time-picker.md)、[`docs/winui-style-guide.md`](winui-style-guide.md)、[`docs/subsystems/README.md`](subsystems/README.md)、[`README.md`](../README.md) 与 [`README.zh-CN.md`](../README.zh-CN.md) 已同步；[`scripts/windows/smoke_time_picker.py`](../scripts/windows/smoke_time_picker.py) 的 `check_hide` 改为即时关闭断言并新增 `reopen_after_close`，[`scripts/windows/test_smoke_time_picker.py`](../scripts/windows/test_smoke_time_picker.py) 重写关闭反例；[`src/controls/time_picker/tests.rs`](../src/controls/time_picker/tests.rs) 新增 `column_hover_mounts_caret_nav_buttons_until_leave`，验证列悬停前不挂载 Previous/Next、悬停后挂载且背景 alpha 1.0 且非透明、导航区移动保持挂载、按 Next 后小时步进、移出列后卸载。

- **复验结果**：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`（库 **413 项通过**，showcase 各二进制通过，doctests 5 通过 / 5 ignored）、`cargo build --workspace --bins --locked`、`cargo deny --locked check`、`CARGO_PROFILE_DEV_DEBUG=0 RUSTDOCFLAGS="-D warnings" cargo doc -p fluent-nsh --no-deps --locked -j 1` 与 `-p fluent-nsh-showcase --lib` 均退出 0（`target/timepicker-final/{fmt,clippy,test,build-bins,deny,doc-lib,doc-showcase-lib}.log`）。`python scripts/windows/smoke_time_picker.py --exe target/debug/time_picker.exe --out target/time_picker-smoke` 九组用例全部通过、`time_picker: passed`（`target/timepicker-final/probe.log`，二进制 sha256 `9094a4856174333c3633e64ce132316daf624df993ef31167dfad5a80fe31ca0`）；反例测试 14 项通过（`target/timepicker-final/counterexamples.log`）。探针仍只用 `PostMessageW` / UIA / `PrintWindow`，不移动真实鼠标、不激活窗口；与 DatePicker 相同，NSH `TrackMouseEvent` 在合成鼠标消息下立即产生 `WM_MOUSELEAVE`，悬停视觉由无窗口单测覆盖，未用非交互探针抓取真实悬停截图。

#### 后续修正：小时列首尾回绕补回滚动动画（2026-12-29）

TimePicker 随 DatePicker 提交 `404c077` 同步获得共享 [`src/controls/picker.rs`](../src/controls/picker.rs) `looping_selector` 的回绕动画修正：循环列首尾回绕（小时 11→12、12→11）不再预归位后直接 `offset.set`，而是先向相邻副本启动 250 ms `cubic-bezier(0,0,0,1)` 滚动，动画结束后在同一提交中把 `visual` 与 `offset` 归位到中心副本的等价位置；快速连续步进超出三副本范围、`|delta| > 6`、`Home`/`End`、数据长度变化与减少动效仍直接落到中心副本/终态。[`src/controls/time_picker/tests.rs`](../src/controls/time_picker/tests.rs) 新增 `hour_wrap_steps_animate_in_both_directions`，以 23:45（12 小时制 11:45 PM）验证 11→12、12→11、11→12 与 12→1 都产生目标偏移的 250 ms `Timing` 动画；[`scripts/windows/smoke_time_picker.py`](../scripts/windows/smoke_time_picker.py) 的 `light` 用例新增 `check_hour_wrap_animation`，用选中行带质心非侵入测量四次步进并写入 `target/time_picker-smoke/light/wrap-animation.json`。

- **动效实测（独立验收项）**：150% DPI、非交互探针（仅 `PostMessageW` / UIA / `PrintWindow`，不移动真实鼠标、不激活窗口），`target/debug/time_picker.exe` sha256 `fed87d3c9f7d29564e495cec16a981e32848a698d7a3e616b584af6c32056d3a`。小时列 11→12（回绕）：峰值位移 60 px（40 DIP）、13 个移动帧、变化跨度 162.2 ms、首帧偏差 16.2 ms，稳定到 `12`；12→11（反向回绕）：60 px、12 帧、140.8 ms、11.1 ms，稳定到 `11`；11→12 再次回绕：60 px、13 帧、146.9 ms、11.0 ms，稳定到 `12`；12→1（普通步进）：60 px、13 帧、147.0 ms、10.8 ms，稳定到 `1`。四次质心轨迹均单调移向高亮行中心 323.5 px，与 250 ms `cubic-bezier(0,0,0,1)` 曲线一致，回绕与普通步进无差异。
- **命令与结果**：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`（库 **415 项通过**，含 DatePicker 回绕回归与 TimePicker 回绕回归，showcase 各二进制通过，doctests 5 通过 / 5 ignored）、`cargo build --workspace --bins --locked`、`cargo deny --locked check`、`CARGO_PROFILE_DEV_DEBUG=0 RUSTDOCFLAGS="-D warnings" cargo doc -p fluent-nsh --no-deps --locked -j 1` 与 `-p fluent-nsh-showcase --lib` 均退出 0（`target/timepicker-final/{fmt,clippy,test,build,deny,doc-lib,doc-showcase-lib}.log`）。`python scripts/windows/smoke_time_picker.py --exe target/debug/time_picker.exe --out target/time_picker-smoke` 九组用例全部通过、`time_picker: passed`（`target/timepicker-final/probe.log`）；反例测试 14 项通过（`target/timepicker-final/counterexamples.log`）。同步更新 [`docs/controls/time-picker.md`](controls/time-picker.md) 的交互、动效表、实现要点、探针说明与验证清单。

#### 后续修正：选择器步进时长对齐官方单步速度（2026-12-29）

TimePicker 随 DatePicker 提交 `59ace0d` 同步获得共享 [`src/controls/picker.rs`](../src/controls/picker.rs) 的 `SELECT_MS` 调整：从 250 ms 改为 **180 ms**，曲线保持 `cubic-bezier(0,0,0,1)`，以近似官方 `LoopingSelector` 通过 `ScrollViewer.ChangeView` 调用 DManip 单步 40 DIP 的实测速度（本机约 174–186 ms，距离相关）；打开动画 `OPEN_MS = 250 ms` 不变。[`src/controls/time_picker/tests.rs`](../src/controls/time_picker/tests.rs) 的回绕回归断言改为 180 ms；同步更新 [`docs/controls/time-picker.md`](controls/time-picker.md)。

- **动效实测（独立验收项）**：150% DPI、非交互探针（仅 `PostMessageW` / UIA / `PrintWindow`，不移动真实鼠标、不激活窗口），`target/debug/time_picker.exe` sha256 `9d1610308dc7ccd19e7d5f982c3c55140736c1368f918398b5cc4ab3e6e0a306`。小时列 11→12（回绕）：峰值位移 60 px（40 DIP）、11 个移动帧、变化跨度 125.7 ms、首帧偏差 17.5 ms，稳定到 `12`；12→11（反向回绕）：60 px、9 帧、97.7 ms、11.1 ms，稳定到 `11`；11→12 再次回绕：60 px、10 帧、110.7 ms、11.0 ms，稳定到 `12`；12→1（普通步进）：60 px、10 帧、109.6 ms、11.3 ms，稳定到 `1`。可见移动跨度较原 250 ms 的 141–162 ms 明显缩短。
- **命令与结果**：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`（库 **415 项通过**，showcase 各二进制通过，doctests 5 通过 / 5 ignored）、`cargo build --workspace --bins --locked`、`cargo deny --locked check`、`CARGO_PROFILE_DEV_DEBUG=0 RUSTDOCFLAGS="-D warnings" cargo doc -p fluent-nsh --no-deps --locked -j 1` 与 `-p fluent-nsh-showcase --lib` 均退出 0（`target/timepicker-final/{fmt,clippy,test,build,deny,doc-lib,doc-showcase-lib}.log`）。`python scripts/windows/smoke_time_picker.py --exe target/debug/time_picker.exe --out target/time_picker-smoke` 九组用例全部通过、`time_picker: passed`（`target/timepicker-final/probe.log`）；反例测试 14 项通过（`target/timepicker-final/counterexamples.log`）。

#### 后续修正：TimePicker 步进滚动期间隐藏选中行灰色背景（2026-12-29）

TimePicker 随 DatePicker 提交 `0caf165` 同步获得共享 [`src/controls/picker.rs`](../src/controls/picker.rs) `looping_selector` 的修正：选中行背景条件收紧为 `visual == vi && !stepping`，步进滚动期间不再把 `subtle_fill_hover`（高对比度 `action`）灰色块带出固定高亮带，列停稳后才恢复。同步更新 [`src/controls/time_picker/tests.rs`](../src/controls/time_picker/tests.rs)：`hour_wrap_steps_animate_in_both_directions` 断言 11→12 回绕滚动期间小时列 `12` 选中行背景 alpha 为 0；[`scripts/windows/smoke_time_picker.py`](../scripts/windows/smoke_time_picker.py) 的 `wrap-animation` 改为对高亮带外列文字暗度剖面做互相关测量位移并逐帧断言高亮带外灰色像素为 0，[`scripts/windows/test_smoke_time_picker.py`](../scripts/windows/test_smoke_time_picker.py) 新增移动灰色行与瞬跳无动画反例。同步更新 [`docs/controls/time-picker.md`](controls/time-picker.md)。

- **动效实测（独立验收项）**：150% DPI、非交互探针（仅 `PostMessageW` / UIA / `PrintWindow`，不移动真实鼠标、不激活窗口），`target/debug/time_picker.exe` sha256 `bf46c0b648185d12dae5221be09fcc1e49fd9cb5c4f392555d1037d639b772ca`。小时列 11→12（回绕）：峰值位移 60 px（40 DIP）、9 个移动帧、变化跨度 112.0 ms；12→11（反向回绕）：60 px、10 帧、111.9 ms；11→12 再次回绕：60 px、10 帧、113.6 ms；12→1（普通步进）：60 px、10 帧、111.8 ms；四次高亮带外灰色像素均为 0，选中项分别稳定在 `12`/`11`/`12`/`1`，轨迹写入 `target/timepicker-final/probe/light/wrap-animation.json`。
- **命令与结果**：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`（库 **415 项通过**，showcase 各二进制通过，doctests 5 通过 / 5 ignored）、`cargo build --workspace --bins --locked`、`cargo deny --locked check`、`CARGO_PROFILE_DEV_DEBUG=0 RUSTDOCFLAGS="-D warnings" cargo doc -p fluent-nsh --no-deps --locked -j 1` 与 `-p fluent-nsh-showcase --lib` 均退出 0（`target/timepicker-final/{fmt,clippy,test,build-bins,deny,doc-lib,doc-showcase-lib}.log`）。`python scripts/windows/smoke_time_picker.py --exe target/debug/time_picker.exe --out target/timepicker-final/probe` 九组用例全部通过、`time_picker: passed`（`target/timepicker-final/probe.log`）；反例测试 17 项通过（`target/timepicker-final/counterexamples.log`）。


## 2026-12-29 · Flyout

新增 WinUI `Flyout`（分支 `Flyout`，工作树 `.agents/worktrees/Flyout`，基线 `5fc54b1`），Windows 11 x64 26300、150% DPI、NSH 0.11.1、rustc 1.98.0、Python 3.14.7 / Pillow 13.0.0。对照官方提交 `144a053` 的 `FlyoutBase_partial.cpp`、`PopupThemeTransition_partial.cpp`、`FlyoutPresenter_themeresources.xaml` 与 `Common_themeresources_any.xaml`。

- **实现**。新增 [`src/controls/flyout.rs`](../src/controls/flyout.rs) 与 [`src/controls/flyout/tests.rs`](../src/controls/flyout/tests.rs)，经 [`src/controls.rs`](../src/controls.rs) 导出 `FlyoutPlacementMode`（13 种，默认 `Top`）、`FlyoutSettings`（`placement` / `animations_enabled`）、`FlyoutHandle`（`open` / `close` / `toggle` / `is_open` / `focus_on_open`）、`fluent_flyout` 与 `fluent_flyout_with_open`。触发按钮为 `nsh_base::ButtonElement`，附加 `element_ref`、`expanded`、`has_popup` 与按压切换；开合复用 `menu_state` 的受控/非受控与回调顺序。Presenter 取模板的 8 DIP 圆角、1 DIP / 高对比度 2 DIP 描边、16/15/16/17 内边距、96–456 × 40–758 DIP、32 DIP 阴影与 `ACRYLIC_FALLBACK` 实色回退（高对比度 `p.surface`）；锚定放置间隙与安全边距 4 DIP；`Full` 用窗口内非锚定 overlay、透明背板与 4 DIP 居中容器实现。外部按压由全窗口透明轻关闭盾牌拦截，不穿透下层按钮；关闭淡出期间 `pointer_events = None`，可再次点击触发按钮重开。
- **动效实测（独立验收项）**。官方 `PopupThemeTransition`：按实际主边 ±50 DIP、367 ms、`cubic-bezier(0.1,0.9,0.2,1.0)` 平移；透明度 0→1 线性 83 ms、延迟 83 ms；关闭保持位移 0 并线性 83 ms 淡出；打开中关闭取消启动帧并把位移落到 0 后淡出，关闭中重开从实时透明度回升到 1；减少动效与 `animations_enabled(false)` 直接落到终态。非交互探针（仅 `PostMessageW` / UIA / `PrintWindow`，不移动真实鼠标、不激活窗口；仅 `near-top` 用 `SetWindowPos(... NOSIZE|NOZORDER)` 移动样张自身窗口），最终 `target/debug/flyout.exe` sha256 `e4338652f4dcc43ebee9307644dc6a7a03cd521f06179af4cab0ece0d603db2c`：
  - `light`（默认 `Top`，向上）：首次可见延迟 86.4 ms、首可见顶边 69 → 终态 57（12 px，单调）、淡入 90.8 ms、位移持续到 259.1 ms；关闭从 249 线性降到 12（`249→230→187→…→48→30→12`）、淡出 85.7 ms、103.8 ms 卸载，淡出段顶边恒为 57 且连续挂载无 `None` 间隙。
  - `bottom`（向下）：延迟 99.2 ms、顶边 44 → 57（13 px）、淡入 78.7 ms、位移持续到 388.4 ms；`right`（向右）：87.5 ms、left 44 → 57（13 px）、淡入 91.4 ms；`left`（向左，`--near-right`）：96.0 ms、left 70 → 57（13 px）、淡入 82.6 ms；`aligned`（`top-left`）：112.8 ms、顶边 67 → 57（10 px）、淡入 72.8 ms；`near-top`（移到工作区顶部，触发顶边目标 108）：翻到下方并向下运动，延迟 89.9 ms、顶边 44 → 57（13 px）、淡入 89.9 ms。
  - `reduced-motion` 与 `no-animations`：打开首可见帧（36.3 / 27.1 ms）即顶边 57、表面色 249，全部可见帧无位移和中间透明度；关闭仅一帧完整表面色，6.5 / 9.0 ms 卸载。
  - `interrupt_show`：打开首帧后再次点击触发按钮，连续挂载到 270.6 ms 卸载，终态位置淡出且 0.45 s 内无重挂载，`Requests` 精确增加 2。`interrupt_hide`：淡出中途点击触发按钮，透明度回升到 249（最后帧 159.3 ms）、顶边保持 57，0.30 s 内保持 `Expanded` 且内容焦点回到确认按钮。
  - 几何：`light` 表面 `[936,448,1469,592]`、触发 `[1135,597,1269,644]`、间隙 5 px；`bottom` 表面 `[936,652,1469,796]`、间隙 8 px；`right` 表面 `[1275,550,1808,694]`、间隙 6 px；`left` 表面 `[1071,550,1604,694]`、触发 `[1610,597,1743,644]`、间隙 6 px；`aligned` 左边与触发按钮同为 1135 px。150% DPI 下包围盒含阴影/抗锯齿取整，容差 ±3 px。
  - `full`：主窗口抓帧，内区 `[336,7,1013,832]`（678 × 826 px，即外框 456 × 552 DIP），与 1350 × 840 px（900 × 560 DIP）客户区减 8 DIP 边距一致，水平居中、顶部偏移 ±4 px 内，确认按钮左边与 16 DIP 内边距吻合；不创建 `NshPopup` 窗口，点击背板处下层按钮只关闭（`Background` 保持 0）。
  - 交互与焦点：打开后 UIA `focused` 移到确认按钮，`Enter` 可激活确认并清空购物车（`Cart: 0 items`）；点击背景按钮被盾牌拦截不触发下层（`Background: 0`），点击空白、触发按钮、Escape、Space/Enter 开合、关闭后回焦触发按钮均通过。`dark` 表面 `#2C2C2C`；`high-contrast-preview` 表面黑、白边 2 DIP（3 px，±1 px）。
- **定向反例**。[`scripts/windows/test_smoke_flyout.py`](../scripts/windows/test_smoke_flyout.py) 20 项通过，覆盖四个方向的正确/错误方向、错轴、反向位移、跳过中间位置、缺少不可见帧/延迟、跳过淡入、中间透明度不足、平移过短、淡入过慢、平移早停、关闭移动、关闭无淡出、淡出前消失、淡出变亮、淡出中卸载、关闭后未卸载、滞留过久、淡出过慢和空轨迹均能被断言发现。
- **命令与结果**（按用户要求只构建当前样张、只跑定向检查，未运行全工作区检查、未构建其他 Showcase 二进制或旧 Gallery）：`cargo fmt --all --check`、`cargo test --locked -p fluent-nsh --lib flyout`（15 项通过，含 Flyout 10 项及同主题/选择器相关匹配）、`cargo clippy --locked -p fluent-nsh --lib -- -D warnings`、`cargo clippy --locked -p fluent-nsh-showcase --bin flyout -- -D warnings`、`cargo build --locked -p fluent-nsh-showcase --bin flyout` 均退出 0；`python scripts/windows/smoke_flyout.py --exe target/debug/flyout.exe --out target/probe/flyout` 11 个用例全部通过、`flyout: passed`；`python -m unittest discover -s scripts/windows -p 'test_smoke_flyout.py' -v` 20 项通过。日志在 `target/flyout-final/{fmt,test,clippy-lib,clippy-flyout,build-flyout,probe,counterexamples}.log`，轨迹/几何/截图在 `target/probe/flyout/<case>/`。未运行 `cargo doc`、`cargo deny` 与全工作区 clippy/test/build。
- **未验证与偏差**。Presenter 背景为实色 `ACRYLIC_FALLBACK` 回退，未实现宿主背景模糊与噪声；打开焦点需内容显式调用 `focus_on_open`，未自动寻找第一个可聚焦子元素；NSH 锚定浮层按显示器工作区而非窗口客户区计算翻转与边距，触发按钮贴近窗口边缘且工作区有空间时浮层可伸出窗口；未实现 `FlyoutShowOptions` / `ShowAt` / `LightDismissOverlayMode` / `ShouldConstrainToRootBounds` / `FlyoutPresenterStyle` / `OverlayInputPassThroughElement`；水平滚动、缩放、长文本/窄窗口、多显示器/负坐标/DPI 切换未验证；未在真实系统高对比度或减少动效开关、真实屏幕阅读器朗读、IME、触摸下复验；macOS 未交叉编译或运行。详见 [Flyout 规范](controls/flyout.md)。

## 2026-12-29 · TeachingTip

新增 WinUI `TeachingTip` 临时提示：带目标时按 14 种放置模式与官方可用性回退让尾巴指向目标，无目标时贴窗口边缘；支持标题/副标题/图标、任意内容、Hero 顶/底贴边、Action/Close 页脚按钮、标题关闭按钮与可选轻关闭。分支 `TeachingTip`（worktree `.agents/worktrees/TeachingTip`，基线 `5fc54b1`）；Windows 11 x64 10.0.26300、150% DPI、NSH 0.11.1、rustc 1.98.0、cargo 1.102.0、Python 3.14.7。

新增 [`src/controls/teaching_tip.rs`](../src/controls/teaching_tip.rs)、[`src/controls/teaching_tip/tests.rs`](../src/controls/teaching_tip/tests.rs)、[`docs/controls/teaching-tip.md`](controls/teaching-tip.md)、[`showcase/src/bin/teaching_tip.rs`](../showcase/src/bin/teaching_tip.rs) 与 [`scripts/windows/smoke_teaching_tip.py`](../scripts/windows/smoke_teaching_tip.py)；[`src/controls.rs`](../src/controls.rs) 导出 `TeachingTipSettings`、`TeachingTipEvents`、`TeachingTipPlacementMode`、`TeachingTipHeroContentPlacementMode`、`TeachingTipTailVisibility`、`TeachingTipCloseReason`、`fluent_teaching_tip`、`fluent_teaching_tip_with_open`。README（中英）、子系统导航、WinUI 样式规范与本文档已同步；未改其他控件行为。

- **API 与状态**：`fluent_teaching_tip(settings, events)`；`fluent_teaching_tip_with_open(settings, open: impl Into<Prop<Option<bool>>>, default_open, events)`，`open = Some` 以调用方为准、`None` 本地应用请求，`on_open_change` 是提案。`TeachingTipEvents` 提供 `on_open_change`、`on_action_button_click`、`on_close_button_click`、`on_closing(reason) -> bool`、`on_closed(reason)`、`on_opened`。Action 点击保持打开；标题/页脚关闭按钮以 `CloseButton`，挡板或 Escape 以 `LightDismiss`，调用方改值或放置不下以 `Programmatic` 触发 `on_closing`/`on_closed`；放置不下直接关闭时只通知、不采纳取消。按钮与标题关闭可见性按官方 `UpdateButtonsState`，轻关闭时标题关闭隐藏。轻关闭启用窗口内 Acrylic 与全窗口挡板，打开定位后聚焦页脚第一个按钮。
- **外观与几何**：包装层最小宽 320 / 最大宽 336、最小高 40 / 最大高 520 DIP（内容根四边各让 8 DIP 尾巴槽 → 宽 304–320、高 24–504）；圆角 8、内容内边距 12、1 DIP `SurfaceStrokeColorDefault` 描边（`#66757575`）、32 DIP 主题阴影、常规三级底色；尾巴长边 20 / 可见短边 8（几何短边 10 扣 2 遮挡）/ 边距 10；标题关闭外层 40×40、内层 32×32 可见按钮（圆角 4、1 DIP 描边、图标 16），页脚按钮高 32、两列等宽、间距 8、行上边距 12。150% DPI 探针 `light` 量得示例 1 内容根 `[268,186,748,284]`（480×98 px，320×65.33 DIP）、包装层 336×81.33 DIP、轴心 `(268,235)`、标题关闭 `[687,187,747,246]`；示例 2 内容根 `[300,597,780,762]`（480×165 px，320×110 DIP）、包装层 336×126 DIP、Action `[319,693,533,741]` 与 Close `[546,693,760,741]`（各 214×48 px）、无尾巴；示例 3 内容根 `[125,95,605,535]`（480×440 px，320×293.33 DIP）、Hero `[126,96,603,366]`、标题关闭 `[543,366,603,425]`、目标 `[794,984,202,48]`，首选 Bottom 回退到 `TopRight`。颜色（修正前 `flyout_edge` 记录）：`light` 示例 1 内部 `(249,249,249)`、描边最暗 234、右侧阴影最暗 233、尾巴 `(249,249,249)`；示例 2 轻关闭内部众数 `(248,248,248)`、下方阴影最暗 217；`dark` 内部 `(40,40,40)`、轻关闭 `(42,42,42)`、阴影最暗 30 / 26；`high-contrast-preview` 内部与尾巴 `(0,0,0)`、顶边最大亮度 255、无阴影、轻关闭禁用 Acrylic。修正后复验见下节。截图、UIA 快照与 `summary.json` 在 `target/teaching_tip-final/probe/<case>/`（本地产物，不入库）。
- **上游与动效核对（独立验收项）**：对照 WinUI `TeachingTip` 源码（`144a053ce9cff0862b425a468cf5621a22bc598c` 的 `TeachingTip.cpp` / `.h` / `.xaml` / `_themeresources.xaml`）。官方没有 XAML `Storyboard` 或 `ThemeTransition`，`CreateExpandAnimation` / `CreateContractAnimation` 用 Composition 关键帧缩放 `TailOcclusionGrid`（模板提供时还有 `TailEdgeBorder`），轴心为 `UpdateTail` 写入的 `CenterPoint`：展开 300 ms、`cubic-bezier(0.1,0.9,0.2,1.0)`，从 `(min(0.01, 20/w), min(0.01, 20/h), 1)` 到 `(1,1,1)`；收起 200 ms、`cubic-bezier(0.7,0,1,0.5)`，从 `(1,1,1)` 到 `(20/w, 20/h, 1)`（不夹到 1）；同一 `ScopedBatch` 还把 `ContentRootGrid.Translation.Z` 插值到 32（展开）或 0.01（收起），批次完成才触发 `Opened` / `ClosePopup`；`SharedHelpers::IsAnimationsEnabled()` 为假时跳过动画。本库保持 300/200 ms、曲线、轴心、起止比例与无透明度淡出；阴影为内容根静态 32 DIP 主题阴影并随包装层缩放，不单独插值高度；内容根与尾巴描边均为四边 1 DIP `SurfaceStrokeColorDefault`（官方模板 `TeachingTipBorderBrush` 与 `TeachingTipContentBorderThicknessUntargeted=1,1,1,1` 对全部放置一致）。探针实测（150% DPI，毫秒以点击前 `perf_counter` 为起点，修正前记录）：`light` 示例 1 展开首可见 26.3 ms、5 个中间比例、716.3 ms 稳定到 1.0，按官方曲线拟合启动偏移 39.0 ms、RMS 0.0057、11 帧拟合；收起最后可见 219.5 ms（比例 X 0.341 / Y 0.469）、243.8 ms 卸载、6 个中间比例，拟合启动偏移 19.5 ms、RMS 0.0107、8 帧拟合；所有可见帧底色保持三级底色，`(0.75w, 0.8h)` 无淡入。`reduced-motion` 打开首可见 23.4 ms 即完整包围盒（13 个可见帧全部满幅），关闭仅 1 个完整帧、33.7 ms 卸载。中断：示例 2 展开 70 ms 后 Escape，`Opened` 保持 3、`Closed: light-dismiss`、卸载后 0.45 s 不重挂载；示例 1 收起 90 ms 后重开，保持打开、`Closed: close-button`、展开完成后 `Opened: 3`、几何仍 320×65.33 DIP。
- **非交互原生探针**：`python scripts/windows/smoke_teaching_tip.py --exe target/debug/teaching_tip.exe --out target/teaching_tip-final/probe` 退出 0，末尾 `teaching_tip: passed`（`target/teaching_tip-final/probe.log`）。只用 `PostMessageW` 窗口消息、UIA 与 `PrintWindow` 抓图，不移动系统鼠标、不激活或移动窗口，无 `SendInput` / `SetForegroundWindow` / `AttachThreadInput`。四组用例：`light` 覆盖示例 1 展开/收起轨迹与无淡入、几何、尾巴/描边/阴影/底色、标题关闭；示例 2 无目标几何、无尾巴、轻关闭 Acrylic、焦点（Action 按钮）、Action 保持打开、Close 按钮、Escape、外部挡板点击、展开途中关闭；示例 3 TopRight 回退、Hero 像素、正文与标题关闭；示例 1 收起途中重开。`dark` 与 `high-contrast-preview` 核对主题外观、几何与关闭；`reduced-motion` 核对即时开合。
- **实现中发现并修复的问题**：（1）放置 effect 在首次测量从 0 稳定到内容高度时会重跑，effect 自带的 owner 会取消展开/收起完成任务，导致 `on_opened` 不触发或关闭后不卸载；改为 `spawn_detached`（`Owner::detached()`）并保留 `alive` 与 `generation` 守卫后，展开完成、关闭卸载与中断恢复正常。（2）关闭卸载时未清空 `tip_size`，重新打开时放置 effect 先以旧尺寸运行、对尚未挂载的新页脚按钮调用 `focus()` 无效，轻关闭焦点留在 Show 按钮；在所有卸载/取消/放置不下分支重置 `tip_size`、`hero_height`、`nonhero_height` 为 0 后，重开焦点回到 Action 按钮，探针 `wait_focus` 通过。
- **单测与定向检查**：按要求只构建当前样张二进制，未运行会编译其他 showcase 二进制的全工作区 clippy/test/build。实际执行并退出 0：`cargo fmt --all --check`（`target/teaching_tip-final/fmt.log`）；`cargo clippy --locked -p fluent-nsh --all-targets -- -D warnings`（`clippy-lib.log`）；`cargo clippy --locked -p fluent-nsh-showcase --bin teaching_tip -- -D warnings`（`clippy-showcase.log`）；`cargo test --locked -p fluent-nsh --lib teaching_tip::tests::` **16 项通过**（`test-lib.log`）；`cargo test --locked -p fluent-nsh-showcase --bin teaching_tip` **1 项通过**（`test-showcase.log`）；`cargo build --locked -p fluent-nsh-showcase --bin teaching_tip`（`build.log`）；`cargo deny --locked check`（advisories / bans / licenses / sources ok，`deny.log`）；`CARGO_PROFILE_DEV_DEBUG=0 RUSTDOCFLAGS="-D warnings" cargo doc -p fluent-nsh --no-deps --locked -j 1` 与 `cargo doc -p fluent-nsh-showcase --lib --no-deps --locked -j 1`（`doc-lib.log`、`doc-showcase-lib.log`）。探针二进制 `target/debug/teaching_tip.exe` sha256 `80b55a7ff953c3655bac1b78b4082ab1053465aa65c367fc90727b9fbf530e5e`。
- **限制与未验证**：未实现 `TitleTemplate` / `SubtitleTemplate`、位图/字体/路径图标源、`ActionButtonCommand` / `CloseButtonCommand` / 按钮样式属性、deferral、`TeachingTipAutomationPeer` 窗口开闭通知、F6 焦点循环与关闭后回焦先前元素；`Target` 仅支持同窗口 `ElementRef`。提示渲染在宿主 overlay 内，不是官方独立 `Popup` 窗口，轻关闭挡板覆盖宿主客户区。未验证其它 DPI、多显示器/负坐标、真实系统高对比度或减少动效开关、触摸、IME、屏幕阅读器完整朗读、macOS、窄窗口长文本滚动与真实 RTL 系统；未做 WinUI 实际运行的分帧录像对照。

## 2026-12-30 · TeachingTip 外观修正

根据用户反馈修正三处外观问题：（1）标题图标与标题/副标题文本块垂直居中（标题行由 `items_start` 改为 `items_center`）；（2）内容根与尾巴描边改用官方 `SurfaceStrokeColorDefault`（`#66757575`，亮/暗一致；高对比度映射到窗口文字色），不再使用过淡的 `flyout_edge`；（3）标题关闭按钮改为独立内缩按钮：外层 40×40 透明命中区，内层 32×32 可见按钮（四边 4 DIP 内缩、圆角 4、1 DIP 描边），按官方 `AlternateCloseButtonStyle` 的 `Padding=4` / `BackgroundSizing=InnerBorderEdge` / 离散状态绘制；高对比度按下描边修正为 `Highlight`。

- **上游核对**：WinUI `TeachingTip_themeresources.xaml`（`144a053ce9cff0862b425a468cf5621a22bc598c`）中 `TeachingTipBorderBrush` 为 `SurfaceStrokeColorDefaultBrush`，`Common_themeresources_any.xaml` 在 Light 与 Dark 字典均定义 `SurfaceStrokeColorDefault=#66757575`，HighContrast 为 `SystemColorWindowTextColor`；`TeachingTip.xaml` 对全部放置模式使用 `TeachingTipContentBorderThicknessUntargeted=1,1,1,1`，修正此前文档中“官方带目标时朝向尾巴一边厚度为 0”的错误说法。`AlternateCloseButtonStyle` 为 40×40 Button、`Padding=4`、`BorderThickness=1`、`CornerRadius=ControlCornerRadius=4`、`BackgroundSizing=InnerBorderEdge`，内容字形 `E711` 16 DIP；状态为离散 `ObjectAnimationUsingKeyFrames`：常规透明，悬停/按下 `SubtleFillColorSecondary`/`Tertiary`，按下前景 `TextFillColorSecondary`；高对比度常规 `ButtonFace`/`ButtonText`，悬停与按下填充 `HighlightText`、描边与前景 `Highlight`。
- **实现**：`src/theme.rs` 新增 `Palette::surface_edge()`（亮/暗 `grey(117/255, 102/255)`，高对比度 `ink`）及主题单测；`src/controls/teaching_tip.rs` 内容根与尾巴描边改用它，标题行改 `items_center()`；标题关闭外层保留 `nsh_base::button()` 的 40×40 透明命中区与 `Close` 无障碍名称，内部新增 32×32 视图承载圆角 4 / 1 DIP 描边 / 背景与 `group_hover_named` / `group_active_named` / `group_focus_visible_named` 状态，字形 16 DIP 随组状态切换颜色；高对比度按下描边改为 `p.action`。文档 `docs/controls/teaching-tip.md`、`docs/winui-style-guide.md`、`docs/subsystems/README.md` 同步修正。
- **无窗口单测**：`src/controls/teaching_tip/tests.rs` 新增 3 项（共 19 项）：`header_close_is_an_inset_button_with_winui_states` 核对标题关闭外层 40×40、内层 32×32 帧与圆角/描边/静止透明/悬停与按下填充描边/离开恢复/键盘焦点 2 DIP 环；`high_contrast_header_close_uses_highlight_pressed_stroke` 核对高对比度悬停与按下描边均为 `Highlight`；`teaching_tip_border_uses_surface_stroke_color_default` 核对内容根描边为 `Color::rgba(117,117,117,102)`。`src/theme.rs` 新增 `teaching_tip_uses_winui_surface_stroke`（共 12 项）。`cargo fmt --all -- --check`、`cargo clippy --locked -p fluent-nsh --all-targets -- -D warnings`、`cargo clippy --locked -p fluent-nsh-showcase --bin teaching_tip -- -D warnings`、`cargo test --locked -p fluent-nsh --lib teaching_tip::tests::`（19 项通过）、`cargo test --locked -p fluent-nsh --lib theme::tests::`（12 项通过）、`cargo test --locked -p fluent-nsh-showcase --bin teaching_tip`（1 项通过）、`cargo build --locked -p fluent-nsh-showcase --bin teaching_tip` 均退出 0。
- **非交互原生探针**：`python scripts/windows/smoke_teaching_tip.py --exe target/debug/teaching_tip.exe --out target/teaching_tip-fix/probe-final2` 退出 0，末尾 `teaching_tip: passed`（`target/teaching_tip-fix-probe-final2.log`）；当次二进制 sha256 `2cb38e30e3062a113877d4097984faec12a499f1749a24b689468032f429e417`。探针仍只用 `PostMessageW`、UIA 与 `PrintWindow`，不移动鼠标、不激活窗口；新增顶边描边行按 `SurfaceStrokeColorDefault` 合成值断言（亮色 196、暗色 71、高对比度 255，示例 3 Hero 顶边逐行中位数核对），示例 1 内容根 `[268,186,748,284]`、标题关闭 UIA `[687,187,747,246]`（60×59 px，40 DIP）等几何不变；示例 1 截图裁切复核图标与标题/副标题块垂直居中。当次复验动效：展开首可见 53.7 ms、6 个中间比例、738.4 ms 稳定，拟合偏移 37.5 ms、RMS 0.0165、12 帧；收起最后可见 196.8 ms（比例 0.5302/0.6122）、221.4 ms 卸载、5 个中间比例，拟合偏移 19.0 ms、RMS 0.0053、8 帧；`reduced-motion` 打开首可见 26.0 ms、关闭 29.5 ms 卸载。抓帧耗时随机器负载波动，首次复验曾因中间帧过少触发探针自身断言；`reduced-motion` 复验还曾把点击瞬间 Show 按钮的按下帧误判为提示首帧，探针现忽略被点击的 Show 按钮矩形后通过，生产代码未改。
- **放置缓存重验（后续）**：修复“打开期间窗口尺寸或目标位置变化后继续复用缓存方向导致提示框越界”的问题。原 `determine_effective_placement` 在 `cached != Auto` 时直接返回缓存方向，且放置 effect 只在内容尺寸或 Hero 设置变化时清空缓存；现改为带目标时把缓存方向纳入当前可用性判定，仅当该方向仍可用时保留，否则按官方回退顺序重选并把新方向写回缓存，全部方向不可用时走既有放置不下关闭流程（已打开请求关闭，未打开触发 `Closing`/`Closed`）；无目标分支不再被缓存绕过窗口尺寸检查。新增无窗口单测 `cached_placement_is_revalidated_when_target_moves_or_window_resizes`（共 20 项）：800×600 视口下目标在 x=40、首选 Right 时提示位于目标右侧（包装层 x=120）；点击按钮把目标移到 x=650 后缓存 Right 失效，回退到 Left 并移到 x=314；目标移回 x=40 后恢复 Right；再把视口缩到 300×300，所有方向不可用，提示卸载。另在 `effective_placement_rules_follow_winui` 补充缓存方向失效回退与无目标缓存不绕过适配检查断言。`cargo fmt --all -- --check`、`cargo clippy --locked -p fluent-nsh --all-targets -- -D warnings`、`cargo clippy --locked -p fluent-nsh-showcase --bin teaching_tip -- -D warnings`、`cargo test --locked -p fluent-nsh --lib teaching_tip::tests::`（20 项通过）、`cargo test --locked -p fluent-nsh-showcase --bin teaching_tip`（1 项通过）、`cargo build --locked -p fluent-nsh-showcase --bin teaching_tip` 均退出 0。非交互探针 `python scripts/windows/smoke_teaching_tip.py --exe target/debug/teaching_tip.exe --out target/teaching_tip-fix/probe-cache-final` 退出 0，末尾 `teaching_tip: passed`（`target/teaching_tip-fix-probe-cache-final.log`），二进制 sha256 `e23250115f2102a2d7041da45907febb245287fc1b6ff1d2ecbb89a3f4b2cf72`；亮/暗/高对比度描边、尾巴与几何断言通过。动效复测：展开首可见 51.3 ms、4 个中间比例、743.9 ms 稳定，拟合偏移 50.5 ms、RMS 0.0413、7 帧；收起最后可见 220.2 ms（比例 0.0605/0.2245）、269.5 ms 卸载、2 个中间比例，拟合偏移 17.0 ms、RMS 0.0045、4 帧；`reduced-motion` 打开首可见 50.7 ms、关闭 55.3 ms 卸载。
- **悬停证据说明**：NSH `TrackMouseEvent` 在 `PostMessageW` 合成鼠标消息下立即产生离开事件，非交互探针无法抓取标题关闭按钮的真实悬停/按下截图；其 32×32 内缩几何与各状态颜色由上述无窗口单测覆盖，探针核对静止透明外观与 40×40 命中区。
- **尾巴连接处修正（后续）**：用户反馈尾巴与内容根连接处生硬。原描边路径从三角形虚拟底边（内容根内 2 DIP）起笔，1 DIP 描边越过内容根边框进入卡片内部，在上下连接处留下小台阶/钩状缺口；填充本身已按官方 2 DIP 遮挡盖住卡片边框。现改为描边在内容根外缘（距尖端 8 DIP）收口，四个方向都从边框外缘直接接到斜边，填充多边形保持官方 `TailPolygon` 不变；`tail_markup_draws_fill_and_open_border` 更新路径断言。复验 `cargo fmt --all -- --check`、`cargo clippy --locked -p fluent-nsh --all-targets -- -D warnings`、`cargo clippy --locked -p fluent-nsh-showcase --bin teaching_tip -- -D warnings`、`cargo test --locked -p fluent-nsh --lib teaching_tip::tests::`（19 项通过）、`cargo test --locked -p fluent-nsh-showcase --bin teaching_tip`（1 项通过）、`cargo build --locked -p fluent-nsh-showcase --bin teaching_tip` 均退出 0。非交互探针 `python scripts/windows/smoke_teaching_tip.py --exe target/debug/teaching_tip.exe --out target/teaching_tip-fix/probe-tail-final` 退出 0，末尾 `teaching_tip: passed`（`target/teaching_tip-fix-probe-tail-final.log`），二进制 sha256 `c9236c6c989df9bce296a403a4d5912610cef73d7293b8e565de1ac3282a3e8a`；亮/暗/高对比度描边与尾巴像素断言通过，示例 1 连接处 12× 裁切复核边框直接过渡到斜边。动效复测：展开首可见 28.6 ms、7 个中间比例、755.0 ms 稳定，拟合偏移 30.5 ms、RMS 0.0039、12 帧；收起最后可见 217.2 ms（比例 0.127/0.2857）、242.5 ms 卸载、5 个中间比例，拟合偏移 17.5 ms、RMS 0.0209、8 帧；`reduced-motion` 打开首可见 28.2 ms、关闭 25.6 ms 卸载。

<a id="content-dialog"></a>
## 2026-12-29 · ContentDialog 对齐官方

按用户要求对照 WinUI 3 `ContentDialog`（上游快照 `144a053ce9cff0862b425a468cf5621a22bc598c`）修正现有弹窗，并新增无窗口回归与[组件对照文档](controls/dialog.md)。分支 `ContentDialog`（基线 `5fc54b1`）；Windows 11 x64、150% DPI、NSH 0.11.1、rustc 1.98.0。改动限于 [`src/dialog.rs`](../src/dialog.rs)、[`src/dialog/tests.rs`](../src/dialog/tests.rs)、[`src/theme.rs`](../src/theme.rs) 的弹窗令牌、[`scripts/windows/smoke_dialog_specimen.py`](../scripts/windows/smoke_dialog_specimen.py) 的预期，以及 README（中英）、子系统索引、Button 文档、WinUI 样式规范与本文档；未改其他控件行为。

- **官方依据**：`controls/dev/CommonStyles/ContentDialog_themeresources.xaml`（模板与尺寸）、`dxaml/xcp/dxaml/lib/ContentDialog_Partial.cpp`（初始焦点、遮罩、退出行为）、`dxaml/xcp/dxaml/lib/LayoutTransition_partial.cpp` 的 `ContentDialogOpenCloseThemeTransition::CreateStoryboardImpl`（转场）、`Common_themeresources_any.xaml`（`ControlFastOutSlowInKeySpline` 与 250 / 167 / 83 ms 时长）、`ElevationHelper.cpp`（Elevation 32）。
- **修正的偏差**：打开缩放由 0.85→1.0 改为官方 1.05→1.0（250 ms `cubic-bezier(0,0,0,1)`）；关闭由 1.0→0.85 / 250 ms `cubic-bezier(0.8,0,0.78,1)` 改为 1.0→1.05 / 167 ms 同曲线；卡片与遮罩透明度统一为 83 ms 线性（原遮罩 250 ms 独立曲线且高对比度不动画）；卡片补齐高度 184–756 DIP、圆角裁剪、高对比度 2 DIP 描边与 32 DIP 阴影；模板拆为 24 DIP 内边距的内容区（`ContentDialogTopOverlay` 底色 + 1 DIP `ContentDialogSeparatorBorderBrush` 底边）与 24 DIP 内边距的命令区；标题改 20 Semibold、自动换行、最多 2 行、下边距 12，正文 14 自动换行；按钮由 Cancel 在左、主操作在右的靠右布局改为官方主操作（默认按钮）居左、Cancel 居右、各 `flex_1` 等宽、间距 8 DIP；初始焦点由 Cancel 改为主操作；遮罩点击由关闭改为吞掉不关闭；退出期间由按钮 `disabled = !open` 灰掉改为按钮保持可用、仅卡片与遮罩 `pointer_events = None`；颜色令牌改为 `SurfaceStrokeColorDefault`（浅深均 `#66757575`，高对比度文字色）、`SmokeFillColorDefault`（`#4D000000`，高对比度窗口色 80%）、`ContentDialogTopOverlay`（浅色不透明白、深色 `#0DFFFFFF`、高对比度透明）与 `CardStrokeColorDefault` 分隔线；关闭动画增加代号守卫与减少动效中途响应，旧关闭任务不再误卸载重开的弹窗。
- **动效核对（独立验收项）**：源码与官方 `CreateStoryboardImpl` 逐项一致：打开 `ScaleX/Y` 1.05→1.0 于 250 ms `cubic-bezier(0,0,0,1)`、`Opacity` 0→1 于 83 ms 线性；关闭 `ScaleX/Y` 1.0→1.05 于 167 ms 同曲线、`Opacity` 1→0 于 83 ms 线性；卡片与遮罩共用透明度时间线，缩放原点 `(0.5, 0.5)`；减少动效直接显示或卸载。无窗口测试用 `sample_driver` 校验 `cubic-bezier(0,0,0,1)` 采样与 `Timing` 时长，断言打开/关闭绑定、初始 1.05 / 0.0、退出期间按钮未禁用、`pointer_events = None`、中途重开从实时值反向且旧任务不卸载、退出中开启减少动效立即卸载。
- **无窗口回归**：`cargo test -p fluent-nsh --locked` 退出 0：库 **423 项通过**（基线 416，新增 `dialog` 7 项与 `theme::content_dialog_uses_its_own_winui_tokens` 1 项），doctests 5 通过 / 5 ignored。`dialog` 测试覆盖官方转场常量与缓动采样、模板几何与令牌（卡片尺寸/圆角/描边/阴影、内容区底色与分隔线、按钮顺序与等宽、主操作 Accent 与 Cancel Default 子树填充、遮罩底色）、初始焦点仅主操作、遮罩按压不关闭、确认/取消/Escape/模态取消、关闭动画结束后卸载并回焦、退出期间命中关闭、中途重开反向、减少动效即时及中途切换。`cargo fmt --all --check`、`cargo clippy -p fluent-nsh --all-targets --locked -- -D warnings`、`cargo build -p fluent-nsh --locked`、`RUSTDOCFLAGS="-D warnings" cargo doc -p fluent-nsh --no-deps --locked -j 1` 均退出 0；按用户“只编译当前这个、不要编译其他 showcase”的要求，仅额外构建 `cargo build -p fluent-nsh-showcase --bin dialog --locked`，未构建其他样张或工作区二进制。
- **限制与未验证**：按用户“测试时不要占用鼠标和窗口”的要求，本轮未运行交互式原生探针，[`smoke_dialog_specimen.py`](../scripts/windows/smoke_dialog_specimen.py) 仅按官方行为更新预期（初始焦点 Publish、Tab Publish→Cancel→Publish、主操作居左等宽、遮罩点击不关闭、退出不禁用与命中关闭、重开聚焦 Publish），尚未在真实桌面复验。主操作始终使用 Accent，未实现官方 `DefaultButtonStates` 在焦点移到 Cancel 时把默认按钮退回 Default 外观的动态切换（`fluent_button` 外观静态）；公开 API 仍只支持静态标题/正文/主操作文字与固定 `"Cancel"`，未实现 SecondaryButton、自定义内容模板、DefaultButton 选择、FullDialogSizing、AccentColorBorder 与 RequestedTheme 覆盖。遮罩画在模态模板内而非官方独立烟雾层弹窗。未与 WinUI 并排逐帧录屏，未运行 macOS 真实窗口。

#### 后续修正：支持无默认操作与可选命令按钮（2026-12-29）

按用户要求对齐 WinUI `ContentDialog` 的按钮可见性与 `DefaultButton` 行为：新增 `ContentDialogButton`（`None` / `Primary` / `Close`）、`DialogSettings`（`primary` / `close` 可省略或空串隐藏，`default_button` 默认 `Primary`）与 `fluent_dialog_with_settings`；`fluent_dialog` / `fluent_dialog_with_focus_return` 保持原签名并等价于 `DialogSettings::new().primary(primary).close("Cancel")`。`DefaultButton = None` 或默认按钮指向隐藏按钮时，所有可见命令按钮使用 Default 外观，初始焦点落到首个可见命令按钮（Primary → Close）；单按钮占右半列，双按钮各占一半、间距 8 DIP，全部隐藏时命令区折叠。独立样张 [`showcase/src/bin/dialog.rs`](../showcase/src/bin/dialog.rs) 新增 `Open without default action` 触发按钮与对应弹窗（Primary `Save`、Close `Cancel`、`DefaultButton = None`）及 `Saved without default` 计数。

- **API 与实现**：[`src/dialog.rs`](../src/dialog.rs) 新增 `ContentDialogButton`、`DialogSettings`、`fluent_dialog_with_settings`，由 [`src/lib.rs`](../src/lib.rs) 重导出；按钮区按官方 `ButtonsVisibilityStates` 布局，单按钮包在右列单元格中以保持与双按钮相同的半宽；初始焦点与 Tab 顺序按可见性与 `default_button` 选择。动态强调色仍为静态配置（焦点移到另一命令按钮时默认按钮不会退回 Default），已记录于 [`docs/controls/dialog.md`](controls/dialog.md)。
- **无窗口回归**：`cargo test -p fluent-nsh --locked` 退出 0：库 **427 项通过**（基线 423，新增 `dialog` 4 项：`no_default_action_uses_default_buttons_and_first_command_focus`、`close_only_occupies_right_half_and_closes_without_confirming`、`close_default_marks_close_as_accent_and_focuses_it`、`no_command_buttons_collapses_the_command_area_and_escape_closes`），doctests 5 通过 / 5 ignored。`cargo fmt --all --check`、`cargo clippy -p fluent-nsh --all-targets --locked -- -D warnings`、`cargo build -p fluent-nsh --locked`、`RUSTDOCFLAGS="-D warnings" cargo doc -p fluent-nsh --no-deps --locked -j 1` 与 `cargo build -p fluent-nsh-showcase --bin dialog --locked` 均退出 0；未构建其他样张。
- **文档与限制**：同步更新 [`docs/controls/dialog.md`](controls/dialog.md)、README（中英）、[`docs/subsystems/README.md`](subsystems/README.md)、[`docs/controls/button.md`](controls/button.md) 与 [`docs/winui-style-guide.md`](winui-style-guide.md)。按用户不占用鼠标与窗口的要求，未运行交互式原生探针；原生窗口中的无默认操作演示与 Tab / Enter 行为待桌面复验。未实现 SecondaryButton、自定义内容模板、动态 `DefaultButtonStates` 强调色切换与 FullDialogSizing。

<a id="canvas"></a>

## 2026-12-30 · Canvas

新增 WinUI `Canvas` 绝对定位面板：子元素按 `Canvas.Left`、`Canvas.Top` 与 `Canvas.ZIndex` 排列，拥有可选的 `Panel.Background`，以无限空间测量子元素、自身期望尺寸恒为 `0 × 0`、不裁剪子元素。分支 `Canvas`（worktree `.agents/worktrees/Canvas`，基线 `a673a45`）；Windows 11 x64 10.0.26300、NSH 0.11.1、rustc 1.98.0、cargo 1.102.0。

新增 [`src/controls/canvas.rs`](../src/controls/canvas.rs)、[`showcase/src/bin/canvas.rs`](../showcase/src/bin/canvas.rs)、[`docs/controls/canvas.md`](controls/canvas.md)；[`src/controls.rs`](../src/controls.rs) 导出 `CanvasSettings`、`CanvasBuilder`、`fluent_canvas`；README（中英）、子系统导航、WinUI 样式规范与本文档已同步，未改其他控件行为。

- **API 与实现**：`fluent_canvas(settings, |canvas| ...)` 返回 `impl Element + Styled`；`CanvasSettings` 提供响应式 `background: Option<Prop<AdaptiveColor>>`（默认 `None`，即 `Panel.Background = null`）；`CanvasBuilder` 提供 `new()`、`child`、`child_at`、`child_with_z`，坐标接收 `f32` DIP（负值可用，非有限值归 `0`），`ZIndex` 接收 `i32` 并夹到官方 `±1,000,000` 范围。子元素经相对 `left` / `top` / `z-index` 与 `self_start` 放入一个绝对定位的单格 `max-content` 内部网格层，从而获得无限测量、保持期望尺寸，Canvas 根视图保持 `0 × 0` 期望尺寸且不裁剪；内部层设置 `justify-items-start`，不改写子元素自身 app class。RTL 下 `Left` / `Top` 仍是物理左上角偏移；NSH 为内部层与 Canvas 生成覆盖越界子元素的 `Overflow` 范围。
- **上游与动效核对（独立验收项）**：对照 WinUI `canvas.cpp`（`144a053ce9cff0862b425a468cf5621a22bc598c` 的 `dxaml/xcp/core/core/elements/canvas.cpp`）：`MeasureOverride` 将期望尺寸置 `(0, 0)` 后以 `(∞, ∞)` 测量每个子元素；`ArrangeOverride` 按 `(GetOffsetX(), GetOffsetY())` 与子元素自身期望尺寸排列并原样返回 `finalSize`；Canvas 不施加布局裁剪。官方 `Canvas` 继承 `Panel` 而非 `Control`，没有模板、`VisualStateGroup`、`Storyboard`、`ThemeTransition`、`AnimatedIcon` 或 Composition 关键帧；官方 Gallery 样例 `CanvasPage.xaml` / `CanvasPage.xaml.cs`（`6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a`）也没有过渡。本库不添加任何动画：无窗口测试在首次挂载和响应式更新（含按钮按压触发的偏移 / `ZIndex` / 背景变化及外观切换）后检查 `MountBatch`，断言没有 `LayoutAnimation`、`Animation` 或 `AnimationBindings` 项。按用户不启动窗口、不占用鼠标的要求，本轮未做原生窗口逐帧采样或帧序列验收。
- **无窗口单测**：[`src/controls/canvas.rs`](../src/controls/canvas.rs) 的六项测试全部通过：`settings_and_clamping_follow_winui`（默认背景、有限 / 负 / 非有限坐标、`ZIndex` 夹取）；`places_children_at_left_top_and_measures_them_unconstrained`（原点 / 正负偏移 / 嵌套 Canvas / 非有限坐标、140 DIP Canvas 内长文本以 >300 DIP 自然单行宽度测量、子元素 `opacity-50` app class 保留、无动画项）；`reports_zero_desired_size_and_never_clips_children`（自动尺寸 Canvas `0 × 0`、越界子元素保持尺寸且不裁剪、`Overflow` 范围覆盖 160 × 160 以上）；`z_index_orders_children_and_equal_values_keep_declaration_order`（负值、同值声明顺序、不同尺寸不拉伸、默认透明背景）；`reactive_offsets_z_index_and_background_update_without_animation`（偏移 / `ZIndex` / 浅色与深色 `AdaptiveColor` 背景响应式更新且全程无动画项）；`left_and_top_stay_physical_in_rtl_layout`（RTL 下物理坐标）。
- **命令与结果**（按要求只构建当前库与 Canvas 样张，未运行会编译其他 Showcase 二进制的全工作区检查，未启动任何原生窗口、探针或可执行样张）：`cargo fmt --all -- --check` 退出 0；`cargo test -p fluent-nsh --lib --locked` **470 项通过**（含 Canvas 6 项）；`cargo clippy -p fluent-nsh --all-targets --locked -- -D warnings` 退出 0；`cargo clippy -p fluent-nsh-showcase --bin canvas --locked -- -D warnings` 退出 0；`RUSTDOCFLAGS="-D warnings" CARGO_PROFILE_DEV_DEBUG=0 cargo doc -p fluent-nsh --no-deps --locked -j 1` 退出 0；`cargo build -p fluent-nsh-showcase --bin canvas --locked` 退出 0。`cargo deny --locked check` 未运行。
- **样张修正（后续）**：根据用户截图反馈，`Canvas.Top` 垂直滑块只显示表头与圆点、没有竖向轨道。根因是样张把 `.h(px(110.0))` 直接加在垂直 `fluent_slider` 上；滑块根视图自身使用 `h_full`，在未定高父级下高度塌陷，轨道 `flex_grow` 高度为 0。现把 110 DIP 高度移到外层容器（与 slider 样张的 `framed` 用法一致），滑块 `h_full` 填满容器后轨道恢复。仅修改 [`showcase/src/bin/canvas.rs`](../showcase/src/bin/canvas.rs) 的样张布局，未改滑块或 Canvas 库代码；`cargo fmt --all -- --check`、`cargo build -p fluent-nsh-showcase --bin canvas --locked`、`cargo clippy -p fluent-nsh-showcase --bin canvas --locked -- -D warnings` 退出 0；按要求未启动原生窗口，最终视觉由用户运行样张确认。
- **未验证与偏差**：坐标使用 `f32` 而非官方 `double`；非有限坐标归 `0`；`ZIndex` 夹到 `±1,000,000`；不可变 `Children` 列表（位置 / `ZIndex` / 背景响应式，增删子元素需重建）；内部多一层无标签 `max-content` 网格视图。按用户要求本轮未启动原生窗口或交互式探针（仓库也无 Canvas 原生探针），因此未验证真实窗口渲染、截图 / 逐帧动画、原生 UIA 树与焦点、越界子元素的原生命中测试、DPI / 文本缩放、真实系统高对比度或减少动效开关、触摸、RTL 系统、窄窗口滚动与 macOS；未做与真实 WinUI 运行的并排对照。详见 [Canvas 规范](controls/canvas.md)。


<a id="grid"></a>

## 2026-12-30 · Grid

新增 WinUI `Grid` 行列布局面板：用 `RowDefinitions` / `ColumnDefinitions` 的 `Pixel`、`Star`、`Auto` `GridLength` 轨道、`RowSpacing` / `ColumnSpacing`、`Padding`、`BorderBrush` / `BorderThickness`、`CornerRadius`、`Background` 与子元素的 `Grid.Row` / `Grid.Column` / `Grid.RowSpan` / `Grid.ColumnSpan` / `ZIndex` 排列子元素。分支 `Grid`（worktree `.agents/worktrees/Grid`，基线 `576de8d`，即 main 合并 Canvas 后）；Windows 11 x64 10.0.26300、NSH 0.11.1、rustc 1.98.0（`88d9e12ae 2026-08-18`）、cargo 1.102.0。

新增 [`src/controls/grid.rs`](../src/controls/grid.rs)、[`showcase/src/bin/grid.rs`](../showcase/src/bin/grid.rs)、[`docs/controls/grid.md`](controls/grid.md)；[`src/controls.rs`](../src/controls.rs) 导出 `GridLength`、`GridSettings`、`GridBuilder`、`fluent_grid`；README（中英）、子系统导航、WinUI 样式规范与本文档已同步，未改其他控件行为。

- **API 与实现**：`fluent_grid(settings, |grid| ...)` 返回 `impl Styled + Accessible`（`Accessible` 的父 trait 为 `Element`，可用 `.w()` / `.h()` / `.label()` 等）。`GridSettings` 提供静态的 `row_definitions` / `column_definitions: Vec<GridLength>`（`GridLength::Auto` / `Star(weight)` / `Pixel(value)`，默认 `Star(1.0)`），以及响应式的 `row_spacing` / `column_spacing: Prop<f32>`、`padding: Prop<Edges<f32>>`、`border_brush: Option<Prop<AdaptiveColor>>`、`border_thickness: Prop<Edges<f32>>`、`corner_radius: Prop<Corners<f32>>`、`background: Option<Prop<AdaptiveColor>>`，均带链式设置方法与 `*_all` 便捷方法。`GridBuilder` 提供 `new()`、`child`、`child_at`、`child_spanning`、`child_with_z`；行 / 列索引、跨度与 `ZIndex` 全部响应式（`Prop<i32>`），负索引按 `0`、越界索引夹到末行 / 末列、跨度最小 `1` 并夹到剩余轨道，`ZIndex` 夹到 `±1,000,000`。轨道映射为 CSS grid 模板（`Pixel` → `<n>px`、`Auto` → `max-content`、正 `Star` 权重按同轴正权重总和归一化后写成 `fr` 且保留 `0*` → `0fr`，空定义轴 → 单条 `1fr`）；每个子元素由单格 `1fr / 1fr`、`overflow_hidden` 的无标签容器包裹，显式写入 `col_start` / `col_end` / `row_start` / `row_end` 与 `z_index` 到该容器，子元素大于单元格时裁剪到单元格边界（对应 WinUI 子元素超过自身单元格槽时的布局裁剪）。间距、内边距、描边、圆角、背景与外观响应式更新，Grid 根视图也设置 `overflow: hidden` 将超出 Grid 边界的内容裁剪到 Grid 布局框（对应 WinUI 期望尺寸超过布局槽时的 `ArrangeCore` 布局裁剪；核对 `framework.cpp` 的 `needsClipBounds` / `UpdateLayoutClip`）。
- **上游与动效核对（独立验收项）**：对照 WinUI `Grid.cpp`、`GridDefinitions.cpp`、`GridLength.cpp`、`Grid.h`、`Grid.g.cpp`（`144a053ce9cff0862b425a468cf5621a22bc598c`）：两轴定义都为空时走无定义捷径，每个子元素按内部可用尺寸测量、期望尺寸取逐轴最大值并重叠在单格；否则空定义集合补单个默认 `1*` 定义，`GridLength` 区分 `Pixel` / `Auto` / `Star`，行 / 列索引与跨度按有效轨道夹取，间距为 `spacing × (轨道数 - 1)`，固定轨道、间距与 `padding + border` 共同计入期望尺寸；`ResolveStar` / `DistributeStarSpace` 按 `starValue / 所有正星号权重之和` 分完全部剩余空间（权重总和小于 `1` 也按比例分完，与 CSS `fr` 总和小于 `1` 只占部分空间不同），本库通过正权重归一化对齐；`MeasureOverride` / `ArrangeOverride` 与 `GetRowIndex` / `GetRowSpan` 等实现印证上述规则。官方 `Grid` 继承 `Panel` 而非 `Control`，没有模板、`VisualStateGroup`、`Storyboard`、`ThemeTransition`、`AnimatedIcon` 或 Composition 关键帧；对上述上游文件及官方 Gallery 样例 `GridPage.xaml` / `GridPage.xaml.cs`（`6da9e3ab57e4bdfd00082d47b151ac96b5d7ce9a`）检索 `Storyboard` / `Transition` / `Animation` / `VisualState` / `AnimatedIcon` / `Composition` 均为零命中，样例滑块通过 `{x:Bind}` 直接改 `ColumnSpacing` / `RowSpacing` / `Grid.Column` / `Grid.Row`。本库不添加任何动画：无窗口测试在首次挂载与响应式更新（含按钮按压触发的多信号位置 / 跨度 / `ZIndex` / 间距 / 内边距 / 描边 / 圆角 / 背景变化及浅色到深色外观切换）后检查 `MountBatch`，断言没有 `LayoutAnimation`、`Animation` 或 `AnimationBindings` 项。按用户不启动窗口、不占用鼠标的要求，本轮未做原生窗口逐帧采样或帧序列验收。
- **无窗口单测**：[`src/controls/grid.rs`](../src/controls/grid.rs) 的 **18 项**测试全部通过：`settings_defaults_and_length_sanitization_follow_winui`（默认值、`1*` 默认定义、模板与非法值清理、索引 / 跨度夹取、`ZIndex` 夹取、链式设置）；`gallery_pixel_grid_places_cells_with_spacing`（Gallery 3 × 3 像素网格与 8 DIP 间距、Gray 背景、Grid 边界裁剪、无动画项）；`fixed_tracks_and_spacing_beyond_the_grid_are_clipped_at_the_grid_bounds`（三行 `50px` 加行距 `16` 共 `182` 放进 `160` 高 Grid，第 3 行仍排列在 `y = 132`、高 `50` 并设置 Grid 边界裁剪，覆盖 Gallery 滑块拖动时红块超出 Gray 背景的回归）；`spans_add_gaps_between_the_tracks_they_cover`（跨三列 / 三行尺寸包含间距）；`star_tracks_distribute_space_by_weight_and_span_the_gap_area`（`1* / 2* / 50px` 分配与跨两列星号）；`auto_tracks_size_to_content_and_star_tracks_take_the_rest`（Auto 列 / 行、星号列 / 行与 Auto 列长换行文本自然单行宽度）；`empty_grid_reports_fixed_track_and_spacing_size_but_star_tracks_size_to_zero`（空 Grid 固定轨道与间距期望 `110 × 55`、仅列 `110 × 0`、纯星号 / 无定义为 `0 × 0`）；`empty_definitions_shortcut_overlaps_children_and_sizes_to_the_largest`（无定义捷径逐轴最大 `100 × 80` 与重叠单格）；`padding_border_background_and_corner_radius_apply_around_the_grid`（内边距 + 描边内部单元格、四角圆角、描边颜色、浅 / 深自适应背景、Grid 边界裁剪）；`null_border_brush_paints_nothing_but_still_reserves_layout_space`（空描边刷透明但保留 3 DIP 布局空间）；`out_of_range_placement_clamps_to_the_effective_tracks`（负索引归 `0`、越界索引 / 跨度夹取、`5 × 5` 跨满与 `ZIndex` 排序）；`reactive_placement_and_z_index_update_without_animation`（按钮触发位置 / `ZIndex` 响应式更新与层叠顺序，全程无动画项）；`reactive_spacing_padding_border_corner_and_background_update_without_animation`（列距 / 行距 / 内边距 / 描边 / 圆角 / 背景响应式与深色外观切换，全程无动画项）；`rtl_layout_mirrors_columns`（RTL 列镜像到 `270` / `200`）；`a_missing_axis_is_one_implicit_star_track_and_zero_star_takes_no_share`（隐式 `1*` 轴填满与 `0*` 不占份额）；`nested_grid_lays_out_in_its_cell_and_outer_overflow_is_clipped`（嵌套 Grid；星号内容 200 DIP 保留排列尺寸并裁剪到 100 DIP Grid 边界）；`star_weights_below_one_fill_the_available_space_like_winui`（`0.25* / 50px / 0.25*` 在 300 DIP 宽中按 125 / 125 分完剩余 250 DIP，两个 `0.25*` 行在 200 DIP 高中各得 100 DIP）；`children_larger_than_their_cells_are_clipped_to_the_cell_bounds`（80 × 20 子元素放进 50 × 20 单元格、50 × 40 子元素放进 50 × 20 单元格时保留排列尺寸，无标签单格容器为单元格尺寸并设置 `overflow_hidden`）。
- **命令与结果**（按要求只构建当前库与 Grid 样张，未运行会编译其他 Showcase 二进制的全工作区检查，未启动任何原生窗口、探针或可执行样张；完整日志保存在 worktree 的 `target/grid-logs/`）：`cargo fmt --all -- --check` 退出 0；`cargo test --locked -p fluent-nsh --lib controls::grid::tests::` **18 项通过**（482 过滤）；`cargo test --locked -p fluent-nsh --lib` **500 项通过**（基线 482 + Grid 18）；`cargo clippy --locked -p fluent-nsh --all-targets -- -D warnings` 退出 0；`cargo clippy --locked -p fluent-nsh-showcase --bin grid -- -D warnings` 退出 0；`RUSTDOCFLAGS="-D warnings" CARGO_PROFILE_DEV_DEBUG=0 cargo doc -p fluent-nsh --no-deps --locked -j 1` 退出 0；`cargo build --locked -p fluent-nsh-showcase --bin grid` 退出 0（日志 `fmt.log`、`grid-tests.log`、`lib-tests.log`、`clippy-lib.log`、`clippy-showcase-grid.log`、`build-showcase-grid.log`、`doc-lib.log`、`toolchain.log`）。`cargo deny --locked check` 未运行。
- **溢出修正（后续）**：根据用户截图反馈，Gallery 240 × 160 Grid 在 `RowSpacing = 16` 且红块位于第 3 行时，240 × 160 Gray 背景之外仍绘制红块。核对 WinUI `Grid::ArrangeOverride`（第 3 行仍排列在 `y = 132`、高 `50`）与 `CFrameworkElement::ArrangeCore` / `UpdateLayoutClip`：固定轨道加间距使 Grid 未裁剪期望尺寸达到 `182` DIP，超过 `160` DIP 布局槽时设置 `needsClipBounds` 并裁剪到布局槽边界。NSH CSS grid 默认不裁剪越界网格项，因此给 Grid 根视图加上 `overflow_hidden`，补充第 3 项回归测试并同步规范、子系统与样式规范；当时测试总数为 16，随后审核修正再增加 2 项测试至 18（见下）。
- **审核修正（P1-1 / P1-2）**：星号权重总和小于 `1` 时，CSS `fr` 只占部分剩余空间而 WinUI `DistributeStarSpace` 始终按权重比例分完；现对同轴正 `Star` 权重按总和归一化（结果和略大于 `1`），`0*` 继续输出 `0fr`，新增 `star_weights_below_one_fill_the_available_space_like_winui` 并更新模板断言。根视图 `overflow_hidden` 之外，为每个子元素增加单格 `1fr / 1fr`、`overflow_hidden` 的裁剪容器，行列线与 `ZIndex` 施加在容器而非子元素本身，子元素大于自身单元格时按原排列尺寸裁剪到单元格边界；新增 `children_larger_than_their_cells_are_clipped_to_the_cell_bounds`，测试框架按最近有标签祖先累计无标签容器帧。同步更新 Grid 规范、子系统说明与样式规范；Grid 测试 **18 项通过**，全库单测 **500 项通过**，`cargo fmt --all -- --check`、库 Clippy、Grid 样张 Clippy / 构建与库文档均退出 0（日志同上 `target/grid-logs/`）。
- **未验证与偏差**：逐定义 `MinWidth` / `MaxWidth` / `MinHeight` / `MaxHeight` 未实现；`BackgroundSizing` 未实现（背景按 NSH `border-box` 绘在描边下方，而非默认 `InnerBorderEdge`）；WinUI 仅在期望尺寸超过布局槽或子元素超过单元格时施加布局裁剪，本库为每个子元素加单格裁剪容器并始终把内容裁剪到单元格与 Grid 根视图边界，每个子元素在逻辑 / 无障碍树多一层无标签 `view` 节点，裁剪为矩形不随 `corner_radius` 变化；定尺寸子元素按 CSS 起点对齐而非 WinUI `Stretch` 居中（可用 `.self_center()` 等调整）；负索引按 `0`、负跨度按 `1`、负 / 非有限 `GridLength` 与长度归 `0`；定义与子元素列表不可变（位置 / 跨度 / `ZIndex` / 间距 / 内边距 / 描边 / 圆角 / 背景响应式）；设置定义但无子元素时 Grid 根视图多一个不可见 `0 × 0` 内部项以计算固定轨道与间距期望尺寸；多轴 Auto + Star 循环依赖按 NSH / CSS grid 算法，布局取整到整点。按用户要求本轮未启动原生窗口或交互式探针（仓库也无 Grid 原生探针），因此未验证真实窗口渲染、截图 / 逐帧动画、原生 UIA 树与焦点（含空 Grid 内部项与每子元素裁剪容器）、DPI / 文本缩放、真实系统高对比度或减少动效开关、触摸、RTL 系统、窄窗口滚动与 macOS；未做与真实 WinUI 运行的并排对照。详见 [Grid 规范](controls/grid.md)。
