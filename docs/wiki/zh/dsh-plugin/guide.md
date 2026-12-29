# 使用说明

## 工具

| 工具 | 行为与边界 |
| --- | --- |
| `skillzentrale_query` | `agent.scan/list/show`、`skill.list/show`、`doctor`；只读，不创建文件。 |
| `skillzentrale_mutate` | 先 `action="plan"` 指定允许的操作与参数，查看计划并与用户审阅；再 `action="apply"`、相同参数、`expectedPlanHash` 和 `confirm=true`。 |

修改工具只允许 `skill.add/adopt/update/remove`。`agent redirect` 与 `--purge` 永远不暴露；它们是 CLI 用户操作。插件直接以参数数组运行 Rust 二进制，不经过 shell，并验证计划在批准后未变化。

## 技能与链接

用户级共享实体放在 `~/.agents/skills`，Agent 以目录链接读取；普通 `add` 不复制实体。`adopt` 同哈希去重、异内容停止；`update` 不覆盖本地修改；`remove` 默认仅移除链接。只有 `doctor` 报告和明确 `--purge` 才触及实体。

## 命令与语言

`/skillzentrale-create` 总是尝试最新上游；`/skillzentrale-create-cached` 明确允许使用上次校验的缓存。两者都只创建 Session，不自动发 prompt。命令菜单、结果与未知语言回退随当前 DSH 语言更新；CLI 输出保持英文。

创建回执包含 Session ID、完整 commit、内容摘要及 `promptSent: false`。队列/HTTP 成功不等于技能已创建或已发送消息；请从 Sessions 打开。创建阶段保存在当前 Host 进程内，重启后需重新创建。
