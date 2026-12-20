# GPUI 迁移档案

旧主线归档在 `archive/gpui`，指向 `0bbf5eb7c5be09f80f1bd3eba82055cb99a451d8`。它保留旧版公开 API、运行时、组件规范、原生验证记录和 43 张 Windows 视觉基线。NSH 主线也保留该提交的 Git 祖先关系。

```sh
git show archive/gpui:README.zh-CN.md
git show archive/gpui:docs/subsystems/README.md
git worktree add --detach ../fluent-gpui-archive archive/gpui
```

若本地没有归档标签，用上面的完整提交 SHA 替换命令中的标签名。旧基线记录 GPUI 的输出，供 NSH 迁移核对样式与状态时参考。

当前组件及验证入口见[子系统导航](subsystems/README.md)，可用[独立样张](../showcase/src/bin)对照旧版视觉基线。后续迁移仍需逐项核对旧版的组件变体、状态与原生交互。例如 Sheet、Tabs、Accordion、Card 仍缺对应入口。

保留 [Fluent token 数据](../design/fluent-tokens.json)及[快照脚本](../scripts/snapshot-tokens.mjs)供新组件查阅。图标使用 [NSH 资产生成器](../scripts/generate_icons.py)和同一固定版本的 Microsoft 上游快照。旧 Rust token 类型和旧版图标 API 可按归档中的组件行为追溯。
