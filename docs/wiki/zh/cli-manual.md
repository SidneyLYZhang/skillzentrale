# skillzentrale 命令手册

## NAME

`skillzentrale` — 管理本地 Agent 技能、共享实体和目录链接。

## SYNOPSIS

```text
skillzentrale [--json] <COMMAND> [OPTIONS]
skillzentrale agent scan|list|show|add|remove|redirect ...
skillzentrale skill list|show|add|adopt|update|remove|clean ...
skillzentrale sync --global|--project [--yes|--plan-hash HASH]
skillzentrale doctor [--global|--project]
```

## DESCRIPTION

保留 `--json` 机器接口；普通输出是英文 ASCII 表格或字段摘要。修改操作先产生计划，交互终端确认，非交互需 `--yes`；`--plan-hash` 可绑定已审阅的计划。修改必须显式指定 `--global` 或 `--project`；读取默认覆盖两者。CLI 不创建技能，也不做全局搜索或推荐；`skill add --list` 只列出显式来源中的可用技能。

## OPTIONS

`--json` 输出单份机器可读 JSON。`--dry-run` 只显示计划。`--yes`（短形式 `-y`）批准执行。`--plan-hash <sha256>` 仅执行匹配计划。`-h, --help` 显示帮助；`-V, --version` 显示版本。scope 为互斥的 `--global`/`--project`（短形式 `-g`/`-p`）。`--exclude`、`--skip-existing` 与 `--list` 是 `skill add` 专用参数；`--all` 用于 `agent scan` 与 `skill add`。

## COMMANDS

- `agent list`：列出完整受支持 Agent 目录（Vercel 最新目录、DSH 与自定义项），显示 ID、名称、状态、程序和用户级根；仅项目级项标记不适用。它始终是完整 Supported Agent 目录，不受 `agent scan` 过滤影响。
- `agent scan [--all]`：默认及 JSON 只列出 `detection_status` 为 `installed` 的记录，含 Scope、程序、检测状态、技能数与根路径；`--all` 额外列出 `configuration_only`、`command_only` 等实际检测到的状态，但不列出完全没有证据的 Supported Agent。项目级记录仅在当前工作目录的项目 Skills Root 存在且至少有一个直接条目时显示；断链、无效技能目录和未受管条目也算条目，空目录不算，`--all` 不绕过此规则。
- `agent show <id>`：默认显示 global/project 两段并标注 Scope；可用 `--global`/`--project` 缩小。项目段同样只在当前目录的项目 Skills Root 存在且有直接条目时显示；显式 `--project` 无内容时仍成功，返回 `scopes: []`，人类输出提示 `No project-scope content in this directory.`。别名受支持，未知 ID 报错。
- `agent add <id> --name NAME --global-root PATH [--project-root PATH] [--command NAME]... [--config PATH]...`：持久化自定义 Agent；拒绝覆盖内置或重复项。`agent remove <id>` 在仍有受管链接时拒绝。
- `agent redirect <agent> <target>`：仅 CLI 用户可执行的根目录改址，预检、备份并切换。
- `skill list [--agent ID] [--updatable]`：列出 (Scope, Skill, Agent, Kind, Valid, Path)；`--updatable` 联网，仅列本地哈希与锁一致且远端选中技能内容不同的 Git 管理项，显示 Skill、Scope、Repository、Current、Latest；失败非零退出。
- `skill show <skill>`：显示各 Scope/Agent 的规范实体或链接位置。
- `skill add <source> [--skill NAME...|--all] --agent ID... [--skip-existing] [--exclude PATTERN...] [--subdir PATH] [--ref REF] [--global|--project] [--dry-run|--yes|--plan-hash SHA256]`：从本地目录或 Git 来源安装技能并建立链接。`-s/--skill` 与 `-a/--agent` 可重复或一次给出多个值；`--all` 选择来源中所有可发现技能，与 `--skill` 互斥。Agent、scope 仍必填，确认规则不变。没有 `--skip-existing` 时，`--all` 覆盖 Canonical Store 中同名普通目录（包括本地修改；哈希相同不重写），失败时事务性回滚，成功后不保留旧内容备份；普通 `--skill` 内容不同仍冲突。符号链接/Junction 实体、非目录规范路径与非受管 Agent 目标仍被拒绝。`--skip-existing` 可搭配 `--all` 或 `--skill`；当同名项存在于 Canonical Store 或任一目标 Agent 根（含断链、无效或未受管项）时跳过整个技能，不覆盖、不补链、不改锁。大小、文件数、链接和路径受检查。
- `skill add <source> --list [--subdir PATH] [--ref REF] [--exclude PATTERN...] [--json]`：只读列出来源中的可用技能，不写实体、链接或锁。只接受来源、`--subdir`、`--ref`、`--exclude` 与 `--json`（短形式 `-l`），不接受 Agent、scope、技能选择、确认参数或 `--skip-existing`。返回 `available` 数组，元素含 `name`、`description`、`path`；人类输出为 `NAME`/`PATH`/`DESCRIPTION` 表。`--exclude` 接受精确名称和 `*`、`?` 通配符，可重复、空格分隔或逗号分隔；未匹配项忽略；显式 `--skill` 被排除时返回 `SELECTION_CONFLICT`，全部排除时列表为空并成功；来源无可发现技能返回 `SKILL_NOT_FOUND`。`--list` 与 `--all` 遇到任一无效 `SKILL.md` 或重名技能时整个预检失败。
- 命名规则：技能安装标识取来源目录 basename；frontmatter `name` 只需存在且非空，可不同于目录名或使用中文，不用于 `--skill`/`--exclude` 匹配、安全命名校验、安装目录名或锁键。来源目录名本身仍受 ASCII 字母、数字、`-`、`_` 限制；重名按目录 basename 判定。
- `skill adopt <skill> --from-agent ID` / `skill adopt --all --from-agent ID`：接管 Agent 根中已有技能到 Canonical Store 并记录锁归属。单技能要求 `<skill>` 且与 `--all` 互斥；`--all` 只处理该 Agent 当前 scope 根目录的直接子目录。单个不存在、第三方链接或异内容冲突会报错；`--all` 对已受管链接幂等补锁，对同哈希库实体只补链，对异内容、无效 `SKILL.md`/不合规目录名和第三方链接记为 `skipped` 并继续，隐藏项、普通文件和无 `SKILL.md` 目录计入 `ignored_count`。根等于 Canonical Store 时成功空操作（`root_is_canonical_store`），根不存在报 `AGENT_ROOT_NOT_FOUND`。计划包含迁移/复制、建链、锁更新和跳过项；实际写入事务失败时回滚本批次，成功结果含 `adopted`、`already_managed`、`skipped` 及原因和 `ignored_count`。单技能与批量均补全锁归属：新条目以 Canonical 绝对路径为 `source`，不伪造 Git 元数据；已有条目保留来源信息，只更新当前 Agent 与必要哈希；冲突跳过不改锁。
- `skill update [skill] --global|--project`：刷新锁中 Git 来源；本地修改与无变化项受保护，计划列出所有读者。
- `skill remove <skill> --agent ID`：移除受管链接；`--purge` 仅 CLI 用户可删除实体，仍被引用时拒绝。
- `skill clean [--agent ID] --global|--project [--dry-run|--yes|--plan-hash SHA256]`：只协调 Skillzentrale 受管的目录链接与锁引用。清理资格仅按是否找到可执行程序判定，配置、Skills Root 或项目残留不算已安装证据：未安装 Agent 的受管链接若所在物理根未被任何已安装 Agent 使用，则移除链接并删除对应锁引用；物理根仍被已安装 Agent 使用时保留链接与锁引用。已安装 Agent 在规范实体存在时离线补齐锁记录中缺失的链接，不改锁，也不推送其他中央技能。移除指向缺失实体的受管断链；若已安装 Agent 的锁仍引用缺失实体，保留锁引用并在 `unresolved` 报告 `MISSING_ENTITY`，命令以 0 退出并给出警告；恢复位置被非受管目标阻塞时报告 `TARGET_CONFLICT`。不删除规范实体、非受管目录或副本，不做 adoption/purge；物理根等于 Canonical Store 时跳过。结果含 `actions`、`removed_links`、`restored_links`、`removed_lock_references`、`unresolved`；`--dry-run` 只显示计划与未解决项。
- `sync --global|--project`：按锁恢复固定提交和链接；非 Git 来源无提交时明确报错。
- `doctor`：只读检查坏链、未管链接、漂移、无效技能及损坏锁；发现问题退出 2。

清理补充：受管链接资格由对应技能的锁条目 `agents` 证明，无锁关联的用户链接保留；`--agent` 只移除选中 Agent 的锁引用。读取已存在 Agent 根或条目失败返回 `PARTIAL_FAILURE`，受管断链均报告 `MISSING_ENTITY`。

## EXAMPLES

```sh
skillzentrale agent list
skillzentrale agent scan
skillzentrale agent scan --all
skillzentrale agent show dsh --project
skillzentrale agent add my-agent --name "My Agent" --global-root .my-agent/skills --command my-agent
skillzentrale skill list
skillzentrale skill list --updatable
skillzentrale skill add ./skills --list --json --exclude 'draft-*'
skillzentrale skill add ./skills --skill example --agent dsh --global --dry-run
skillzentrale skill add ./skills --skill example --agent dsh --global --yes
skillzentrale skill add ./skills --all --agent dsh --global --dry-run
skillzentrale skill add ./skills --all --skip-existing --agent dsh --global --yes
skillzentrale skill remove example --agent dsh --global --dry-run
skillzentrale skill clean --global --dry-run
skillzentrale skill clean --project --agent dsh --json --yes
skillzentrale doctor --json
```

## EXIT STATUS

`0` 成功；`1` 参数、冲突、I/O、网络/来源或安全检查失败；`2` `doctor` 发现需要处理的问题。`skill clean` 的 `unresolved` 项（如 `MISSING_ENTITY`）是带警告的成功结果，退出码为 0。以 JSON `ok/error.code` 或 `doctor.result.healthy` 配合退出码判断。

## ENVIRONMENT

`SKILLZENTRALE_HOME` 覆盖用户 home（隔离测试/自定义环境）；Windows 默认 `USERPROFILE`，Unix 默认 `HOME`；`PATH`/`PATHEXT` 用于只读程序探测。

## FILES

`~/.agents/skills` 用户级共享实体；`<project>/.agents/skills` 项目级共享实体；`~/.skillzentrale/config.json` 自定义 Agent；`~/.skillzentrale/lock.json` 全局锁；`<project>/skillzentrale-lock.json` 项目锁；`~/.skillzentrale/creation-skills` 创建缓存；`~/.skillzentrale/backups` 改址备份。

## SEE ALSO

[安装](installation.md) · [DSH 插件](dsh-plugin/installation.md) · [排障](troubleshooting.md) · [架构与决策](../../SPEC-v0.3.md)
