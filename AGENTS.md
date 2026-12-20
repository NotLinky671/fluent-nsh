# Fluent on Native Shell 工作入口

本项目是 Rust / Native Shell 原生组件库。所有工程规则统一维护在
[工程规范、组件清单与验证矩阵](docs/code-standards.md)，开工前阅读并遵循。

## 先识别任务，再选流程

1. 读[架构与当前限制](README.zh-CN.md)、[子系统导航](docs/subsystems/README.md)及相关专题。若存在本地 plan/task，按[工作入口规则](docs/code-standards.md#工作入口)读入口和索引。
2. 用户只说“做 X”或只给出明确的控件名时，按 WinUI 3 控件任务处理。先查组件表、[公开入口](src/lib.rs)、[控件导出](src/controls.rs)、源码和样张，查别名和不同拼写，不能只看文件名。区分本库控件、NSH 基础能力和仅有的示例。存在多种不兼容的目标且无法从仓库判断时，先澄清。
3. 按下表**实际读取**选中的流程再动手。先简述选择依据、参考控件和准备验证的动画，不要求用户重复说明常规步骤。只处理用户指定的范围。

| 需求和仓库现状 | 路径 |
| --- | --- |
| 本库没有对应实现，需要新增 | [新增控件](docs/workflows/new-control.md) |
| 已有实现或半成品，包括“做 Slider”、完善、修复、样式或动效调整 | [改进已有控件](docs/workflows/improve-control.md)；先建立基线，不另起一套 |
| 仅重构或仅文档 | 工程规范的验证矩阵与相关子系统；不顺带改控件行为 |
| 仅咨询、评审、比较、规划 | 按需查证并回答，不实现、不提交；明确要求写文档时按文档任务处理 |

两条控件流程都要读[动效核对方法](docs/winui-style-guide.md#动效核对方法)。**把动画作为独立验收项**，按[动画验收](docs/code-standards.md#动画验收)留证。最后按[结果与交付](docs/code-standards.md#结果与交付)和 [PR 模板](.github/pull_request_template.md)收尾。
