# 新增 WinUI 3 控件

适用于本库尚无对应实现的控件。发现可补全的实现时转[改进流程](improve-control.md)。本页规定工作顺序，质量门槛以[工程规范](../code-standards.md)为准。

## 1. 确定控件与参考实现

- 记录 HEAD、暂存区和目标文件已有差异。核对[公开入口](../../src/lib.rs)、[控件表](../../README.zh-CN.md)、模块及样张。查[清单](../../Cargo.toml)和锁文件中的 NSH 版本，再核实该版本的基础控件、输入、动画及平台能力。
- 选一个行为最接近的本库控件，沿公开函数 → 内部实现 → 独立样张 → 探针读一遍。查[共享能力索引](../subsystems/README.md#共享能力索引)，说明哪些能直接用、哪些行为不同。
- 查 Microsoft Learn 的语义与无障碍文档、微软官方 WinUI Gallery 示例，以及 `microsoft-ui-xaml` 对应版本的控件源码、默认 XAML 模板和主题资源。记录链接、版本和实测条件。官方示例说明用法，不单独证明底层行为。资料不可得时列出缺口，不把推测写成规范。

## 2. 先设计状态和动画

在组件专题草稿列出公开参数、默认值、受控归属、回调顺序和可观察终态。按适用范围覆盖指针、键盘、触摸、禁用、焦点与 UIA。分别写明 NSH、Fluent 和调用方负责什么。

**单独安排动画工作。** 读[样式规范](../winui-style-guide.md)并填写[动效转换表](../winui-style-guide.md#动效核对方法)。逐层核对悬停进入和离开、按下和松开、选中和取消、展开和收起等实际存在的路径。先确定能测量什么，再写动画；有原版环境时保留同操作的参考帧。找不到依据不等于原版无动画。

## 3. 分步实现和留证

1. 先让状态、布局、语义和静止外观成立。常规控件在 `src/controls/<name>.rs` 实现，经[控件入口](../../src/controls.rs)导出；表单、窗口等按实际子系统归属处理。补充 API 注释、调用示例及边界测试。
2. 在 `showcase/src/bin/<name>.rs` 只通过公开 API 构造独立 Showcase 场景，提供可观察的回调计数或状态。用真实窗口核对尺寸、颜色、主题、长文本、缩放与焦点，不将业务示例逻辑移入库。
3. 逐层接入动效。先跑一条正反路径，比较参考和实际轨迹，再补中断、快速重入和减少动效。按[动画验收](../code-standards.md#动画验收)保存结果，不能把动画留到提交后再补。
4. 在 `scripts/windows/` 增加对应探针，优先沿用[样张执行入口](../../scripts/windows/specimen_cli.py)和[超时清理](../../scripts/windows/smoke_session.py)。例见[菜单样张](../../showcase/src/bin/menu_state.rs)与[探针](../../scripts/windows/smoke_menu_state.py)。按实际脚本参数运行；明确可执行文件来源。用错误方向、跳过中间帧或重复回调等定向反例证明断言能发现回归，隔离反例并重跑最终版本。

## 4. 交付

按[验证矩阵](../code-standards.md#验证矩阵)执行，覆盖共享改动的其他调用方。同步 `docs/controls/<name>.md`、[英文](../../README.md)和[中文](../../README.zh-CN.md)组件表、[子系统导航](../subsystems/README.md)、[Windows 记录](../validation-windows.md)。仅通用设计依据变动时更新样式规范。核对链接及示例，用 [PR 模板](../../.github/pull_request_template.md)报告实现、动画证据、差异与未验证项，按[交付规则](../code-standards.md#结果与交付)审阅并提交。
