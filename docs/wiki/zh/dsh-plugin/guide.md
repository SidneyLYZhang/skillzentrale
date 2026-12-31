# 使用说明

## 工具

| 工具 | 行为与边界 |
| --- | --- |
| `skillzentrale_query` | 只读动作：`agent.scan`（可带 `all`）、`agent.list`、`agent.show`、`skill.list`、`skill.show`、`skill.available`、`doctor`；不创建或修改文件。支持 scope 的查询会把 scope 传给 CLI。 |
| `skillzentrale_mutate` | 先 `action="plan"` 指定允许的操作与参数，查看计划并与用户审阅；再 `action="apply"`、相同参数、`expectedPlanHash` 和 `confirm=true`。允许的操作：`skill.add`、`skill.adopt`、`skill.update`、`skill.remove`、`skill.clean`。 |

插件只有这两个工具，没有独立管理页。参数使用 camelCase：`skipExisting`、`gitRef`、`fromAgent`、`expectedPlanHash`、`confirm`。

| 动作 | 参数与语义 |
| --- | --- |
| `agent.scan` | 可选 `all: true`，额外列出其他实际检测到的状态；项目级记录仍只在调用 Agent 当前目录的项目 Skills Root 有直接条目时显示。 |
| `skill.available` | 必填 `source`；可选 `subdir`、`gitRef`、`exclude`。对应 `skill add --list`，只读列出来源中的技能；会访问本地或 Git 来源（远程可能需要网络），不是修改动作，也不接受 scope。 |
| `skill.add` | 必填 `source`、`agents` 与显式 `scope`；提供 `skills` 或 `all: true`（二者互斥）。可选 `skipExisting`、`exclude`、`subdir`、`gitRef`；`all` 的覆盖与 `skipExisting` 的跳过语义与 CLI 相同。 |
| `skill.clean` | 必填 `scope`，可选 `agent`。只协调受管链接与锁引用，不删除实体；缺失实体保留锁引用并在 `unresolved` 报告。 |

`skill.adopt` 使用 `fromAgent` 与 `scope`，并提供 `skill` 或 `all: true` 之一（互斥）；`skill.update` 使用 `skills`、`scope`；`skill.remove` 使用 `skill`、`agent`、`scope`；`skill.show` 使用 `skill`，`agent.show` 使用 `agent`。`agent.list`、`agent.scan`、`agent.show`、`skill.list`、`skill.show` 与 `doctor` 支持可选 `scope`。

修改工具只允许上述五个操作，且必须显式 scope；`skill.add` 还必须提供 Agent。`--yes`、`agent redirect` 与 `--purge` 永远不暴露，它们是 CLI 用户操作。插件直接以参数数组运行 Rust 二进制，不经过 shell，并验证计划在批准后未变化。项目级操作始终使用调用 Agent 的当前工作目录。

## 技能与链接

用户级共享实体放在 `~/.agents/skills`，Agent 以目录链接读取；普通 `add` 不复制实体。`adopt` 同哈希去重，`skill.adopt` 配合 `all: true` 一次性接管某个 Agent 根目录中全部可接管技能并逐个报告冲突跳过；`update` 不覆盖本地修改；`remove` 默认仅移除链接。单技能与批量接管都会记录或补全受管链接的锁归属。未使用 `skipExisting` 时，`skill add` 配合 `all` 可覆盖规范库中的同名普通目录，包括本地修改内容；计划会显示旧、新哈希。`skill.clean` 只协调受管链接与锁引用：移除未安装 Agent 不再需要的链接（物理根仍被已安装 Agent 使用时保留），为已安装 Agent 离线补链，并把已安装 Agent 仍引用的缺失实体报告为 `unresolved`；它不删除规范实体，也不删除已安装 Agent 的缺失实体锁引用。实体删除仍只通过用户 CLI 的 `--purge`。

## 命令与语言

`/skillzentrale-create` 总是尝试最新上游；`/skillzentrale-create-cached` 明确允许使用上次校验的缓存。两者都只创建 Session，不自动发 prompt。命令菜单、结果与未知语言回退随当前 DSH 语言更新；CLI 输出保持英文。

创建回执包含 Session ID、完整 commit、内容摘要及 `promptSent: false`。队列/HTTP 成功不等于技能已创建或已发送消息；请从 Sessions 打开。创建阶段保存在当前 Host 进程内，重启后需重新创建。
