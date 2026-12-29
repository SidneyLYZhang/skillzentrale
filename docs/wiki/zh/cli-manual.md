# skillzentrale 命令手册

## NAME

`skillzentrale` — 管理本地 Agent 技能、共享实体和目录链接。

## SYNOPSIS

```text
skillzentrale [--json] <COMMAND> [OPTIONS]
skillzentrale agent scan|list|show|add|remove|redirect ...
skillzentrale skill list|show|add|adopt|update|remove ...
skillzentrale sync --global|--project [--yes|--plan-hash HASH]
skillzentrale doctor [--global|--project]
```

## DESCRIPTION

保留 `--json` 机器接口；普通输出是英文 ASCII 表格或字段摘要。修改操作先产生计划，交互终端确认，非交互需 `--yes`；`--plan-hash` 可绑定已审阅的计划。修改必须显式指定 `--global` 或 `--project`；读取默认覆盖两者。CLI 不创建、搜索或推荐技能。

## OPTIONS

`--json` 输出单份机器可读 JSON。`--dry-run` 只显示计划。`--yes` 批准执行。`--plan-hash <sha256>` 仅执行匹配计划。`-h, --help` 显示帮助；`-V, --version` 显示版本。scope 为互斥的 `--global`/`--project`。

## COMMANDS

- `agent list`：列出完整受支持 Agent 目录（Vercel 最新目录、DSH 与自定义项），显示 ID、名称、状态、程序和用户级根；仅项目级项标记不适用。
- `agent scan`：只列出本机有程序、配置或技能根证据的项，含 Scope、程序、技能数与根路径。
- `agent show <id>`：默认显示 global/project 两段并标注 Scope；可用 `--global`/`--project` 缩小。别名受支持，未知 ID 报错。
- `agent add <id> --name NAME --global-root PATH [--project-root PATH] [--command NAME]... [--config PATH]...`：持久化自定义 Agent；拒绝覆盖内置或重复项。`agent remove <id>` 在仍有受管链接时拒绝。
- `agent redirect <agent> <target>`：仅 CLI 用户可执行的根目录改址，预检、备份并切换。
- `skill list [--agent ID] [--updatable]`：列出 (Scope, Skill, Agent, Kind, Valid, Path)；`--updatable` 联网，仅列本地哈希与锁一致且远端选中技能内容不同的 Git 管理项，显示 Skill、Scope、Repository、Current、Latest；失败非零退出。
- `skill show <skill>`：显示各 Scope/Agent 的规范实体或链接位置。
- `skill add <source> --skill NAME --agent ID [--agent ID] [--subdir PATH] [--ref REF] [--global|--project]`：从本地目录或 Git 来源安装并建立链接；大小、文件数、链接和路径受检查。
- `skill adopt <skill> --from-agent ID`：移动/校验已有实体到共享库、同哈希补链、异内容冲突。
- `skill update [skill] --global|--project`：刷新锁中 Git 来源；本地修改与无变化项受保护，计划列出所有读者。
- `skill remove <skill> --agent ID`：移除受管链接；`--purge` 仅 CLI 用户可删除实体，仍被引用时拒绝。
- `sync --global|--project`：按锁恢复固定提交和链接；非 Git 来源无提交时明确报错。
- `doctor`：只读检查坏链、未管链接、漂移、无效技能及损坏锁；发现问题退出 2。

## EXAMPLES

```sh
skillzentrale agent list
skillzentrale agent scan
skillzentrale agent show dsh --project
skillzentrale agent add my-agent --name "My Agent" --global-root .my-agent/skills --command my-agent
skillzentrale skill list
skillzentrale skill list --updatable
skillzentrale skill add ./skills --skill example --agent dsh --global --dry-run
skillzentrale skill add ./skills --skill example --agent dsh --global --yes
skillzentrale skill remove example --agent dsh --global --dry-run
skillzentrale doctor --json
```

## EXIT STATUS

`0` 成功；`1` 参数、冲突、I/O、网络/来源或安全检查失败；`2` `doctor` 发现需要处理的问题。以 JSON `ok/error.code` 或 `doctor.result.healthy` 配合退出码判断。

## ENVIRONMENT

`SKILLZENTRALE_HOME` 覆盖用户 home（隔离测试/自定义环境）；Windows 默认 `USERPROFILE`，Unix 默认 `HOME`；`PATH`/`PATHEXT` 用于只读程序探测。

## FILES

`~/.agents/skills` 用户级共享实体；`<project>/.agents/skills` 项目级共享实体；`~/.skillzentrale/config.json` 自定义 Agent；`~/.skillzentrale/lock.json` 全局锁；`<project>/skillzentrale-lock.json` 项目锁；`~/.skillzentrale/creation-skills` 创建缓存；`~/.skillzentrale/backups` 改址备份。

## SEE ALSO

[安装](installation.md) · [DSH 插件](dsh-plugin/installation.md) · [排障](troubleshooting.md) · [架构与决策](../SPEC-v0.2.md)
