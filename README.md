# Skillzentrale

Skillzentrale 是一个用 Rust 编写的本地技能与 Agent 管理工具，并提供 DSH 插件。它复用现有的共享技能实体库，用目录链接把技能暴露给不同 Agent，避免在每个 Agent 目录中重复保存副本。

English: [README.en.md](README.en.md)

## 当前能力

- 只读识别本机已知 Agent、配置目录和技能根目录，区分 Installed、仅配置、仅命令和未探测等检测状态。`agent scan` 默认只显示 Installed Agent，`--all` 才显示其他实际检测到的状态；`agent list` 始终列出完整的 Supported Agent 目录。
- 管理用户级与项目级技能：列出显式来源中的可用技能、安装或批量安装、接管已有技能、更新、卸载、清理受管链接与锁归属、恢复和诊断。
- 用户级实体的唯一权威位置是 `~/.agents/skills`；项目级是项目内的 `.agents/skills`。
- `skill clean` 只协调 Skillzentrale 受管的目录链接与锁引用：移除不再需要的受管链接和锁引用、为已安装 Agent 补齐锁记录链接，并报告无法解析的缺失实体；它不删除规范实体、非受管目录或副本。
- DSH 插件仍只提供 `skillzentrale_query` 与 `skillzentrale_mutate` 两个工具，没有独立管理页；提供查询、带计划哈希确认的修改（包括清理与批量安装）、双语命令界面和分阶段技能创建流程。
- **CLI 不创建技能，也不做全局搜索、发现或推荐；`skill add --list` 只列出显式给定来源中的技能。**

完整设计见 [docs/SPEC-v0.3.md](docs/SPEC-v0.3.md)。

## 完整手册

[中文 Wiki](docs/wiki/zh/installation.md) · [English Wiki](docs/wiki/en/installation.md)。安装指南从 Release 下载开始；命令行参考、插件安装、入门、详解和排障均提供中英文对应页面。

## 先决条件

- Rust 工具链；本项目在 Rust `1.101.0` 上开发和验证，`rustc` 与 `cargo` 需可用。
- Git 可执行文件：使用本地目录之外的 Git 来源时需要。
- Node.js 22 或更高版本仅用于运行插件测试和静态校验，运行已构建的 CLI 不需要 Node.js。
- DSH 插件目标版本为 DSH `0.4.0-rc.1`，manifest 声明 `engines.dsh: ^0.4.0-rc.1`；其他 DSH 版本请先核对兼容性。
- macOS / Linux 构建需要对应平台的标准 C 工具链（Rust 安装说明中列出）。

## 安装

### 从源码构建

```sh
git clone https://github.com/SidneyLYZhang/skillzentrale.git
cd skillzentrale
cargo build --release
cargo test --all-targets
```

构建成功后，Windows 可执行文件位于 `target/release/skillzentrale.exe`，Unix 位于 `target/release/skillzentrale`。可以直接运行该绝对路径：

```sh
./target/release/skillzentrale --help
```

Windows PowerShell：

```powershell
.\target\release\skillzentrale.exe --help
```

### 安装到 PATH

```sh
cargo install --path .
skillzentrale --version
```

`skillzentrale --version` 应显示 `skillzentrale 0.3.5`。

DSH 插件通过可执行文件名 `skillzentrale` 调用 CLI，不经过 shell。默认从 `PATH` 查找该程序；若不是用 `cargo install` 安装，请把 `target/release` 加入 `PATH`，或按插件配置中提供的二进制路径选项指向可执行文件。

### 预构建版本

GitHub Releases 为目标平台提供压缩包及 `SHA256SUMS`。下载与平台匹配的归档，核对校验和，解压后将 `skillzentrale`（Windows 为 `skillzentrale.exe`）放到 `PATH` 中的目录。平台支持以当前仓库的 CI 和 Release 结果为准；本机开发环境只实际运行了 Windows。

## 存储模型

| 对象 | 默认位置 | 说明 |
| --- | --- | --- |
| 用户级规范实体 | `~/.agents/skills/<skill>/` | 已有的共享技能库，不在别处重复保存实体 |
| 项目级规范实体 | `<project>/.agents/skills/<skill>/` | 随项目保存，项目自行决定是否提交 |
| 全局状态 | `~/.skillzentrale/` | 首次写操作才创建；配置、全局锁、不可变创建技能缓存与改址备份按需出现 |
| 项目锁 | `<project>/skillzentrale-lock.json` | 记录项目技能来源、固定提交与内容哈希，可由项目提交到版本控制 |
| 临时下载与 staging | 系统临时目录 | 安装结束或失败后清理 |
| Agent 技能根目录 | 各 Agent 的已知目录 | 由 Skillzentrale 创建受管目录链接，实体仍在规范库 |

“用户级”和“项目级”是技能的可见范围；每次修改都要用 `--global` 或 `--project` 明确指定，读命令默认汇总两种范围。

## 开始使用

以下命令统一使用英文帮助、英文自然语言输出和稳定 JSON 字段。所有命令支持 `--json`；具体参数以 `skillzentrale <command> --help` 为准。

### 扫描与查询

```sh
skillzentrale agent scan
skillzentrale agent scan --all
skillzentrale agent list
skillzentrale agent show dsh
skillzentrale agent show dsh --project
skillzentrale skill list
skillzentrale skill show example
skillzentrale doctor
```

只读扫描不会创建目录或链接，也不会读取 Agent 凭证文件。`agent scan` 默认只显示 Installed Agent，人类与 JSON 输出一致；`--all` 额外显示 `configuration_only`、`command_only` 等实际检测到的状态，仍不列出完全没有证据的 Supported Agent。`agent list` 不受此过滤影响。

项目级记录只有在当前工作目录的项目 Skills Root 存在且至少包含一个直接条目时才显示；断链、无效技能和不属于 Skillzentrale 的条目也算，空目录不算。该规则同样约束 `agent scan --all` 与 `agent show`；在空项目中执行 `agent show dsh --project` 会成功返回 `scopes: []`，人类输出提示 `No project-scope content in this directory.`。DSH 插件查询遵循同一规则。

`doctor` 检查断链、重复实体、来源漂移、内容修改、不受管目录等问题。

### 列出、安装新技能

先查看来源中有哪些技能（只读，不写入实体、链接或锁）：

```sh
skillzentrale skill add ./skills --list
skillzentrale skill add owner/repo --list --json --exclude 'draft-*'
```

`--list` 只接受来源、`--subdir`、`--ref`、`--exclude` 与 `--json`（另有短形式 `-l`）；不需要也不接受 Agent、scope、技能选择、确认参数或 `--skip-existing`。它返回 `available` 数组，元素为 `{name, description, path}`；人类输出是 `NAME`、`PATH`、`DESCRIPTION` 表。与上游不同，这里的 `--list --json` 可用。来源没有可发现技能时返回 `SKILL_NOT_FOUND`。

技能标识始终取来源技能目录的 basename。`SKILL.md` frontmatter 中的 `name` 必须存在且非空，但只作为技能内容与展示元数据，可以不同于目录名或使用中文，不参与 `--skill`/`--exclude` 匹配、安全命名校验、安装目录名或锁键。目录名本身仍必须满足 ASCII 字母、数字、`-`、`_` 的命名规则。

```sh
skillzentrale skill add ./path/to/skill --skill example --agent dsh --global --dry-run
skillzentrale skill add ./path/to/skill --skill example --agent dsh --global --yes

skillzentrale skill add https://github.com/owner/repo.git --skill example --agent claude-code --global --yes
skillzentrale skill add owner/repo --skill example --agent codex --project --yes

skillzentrale skill add ./skills --all --agent dsh --global --dry-run
skillzentrale skill add ./skills --all --exclude 'draft-*' --skip-existing --agent dsh --global --yes
skillzentrale skill add ./skills -s example -s other -a dsh -a codex -g -y
```

`-s/--skill` 与 `-a/--agent` 都可重复或在一次参数中给出多个值；`-g/--global`、`-p/--project`、`-y/--yes` 是现有长参数的短形式。Agent 与 scope 仍必须明确，默认仍先显示计划并要求确认（`--yes` 才跳过确认）。`--all` 选择来源中所有可发现技能，与 `--skill` 互斥。`--exclude` 接受精确名称和 `*`、`?` 通配符，可重复、空格分隔或逗号分隔，未匹配任何技能的排除项会被忽略。显式 `--skill` 被排除会返回 `SELECTION_CONFLICT`；`--all` 或 `--list` 被全部排除则成功返回空结果。`--list` 与 `--all` 在预检阶段遇到任一无效 `SKILL.md` 或重名技能都会整体失败，不列出或安装任何项。

`--skip-existing` 可搭配 `--all` 或 `--skill`：只要同名技能已存在于 Canonical Store 或任一选中的 Agent 根（包括断链、无效技能和不受管条目），就跳过整个技能，不覆盖、不补链、不改锁，并在结果中报告跳过项。没有 `--skip-existing` 时，`--all` 会覆盖 Canonical Store 中同名普通目录，包括本地修改过的内容；哈希相同时不重写。`--skill` 仍只在不存在或哈希相同时继续，内容不同即冲突。覆盖与建链是事务性的，失败时回滚本次改动；成功后不保留旧内容备份，所以应先用 `--dry-run` 审阅计划中的 `old_sha256`、`new_sha256` 与跳过行。符号链接或 Junction 形式的规范实体、非目录规范路径，以及已存在的非受管 Agent 目标（目录、文件或链接）仍会冲突并被拒绝。

远程来源先在临时目录获取，只把 `--skill` 明确选中或由 `--all` 选中的技能写入规范库；本地目录也可以包含技能集合。来源中的脚本不会执行。安装会检查路径穿越、符号链接逃逸、重复路径、异常文件类型、文件数及大小。成功后在锁文件中记录来源、完整提交 SHA 与内容哈希。

日常安装采用**技能级目录链接**：Windows 使用 Junction，Unix 使用符号链接。链接创建失败会明确报告，不会静默复制一份到 Agent 目录。每个选中的 Agent 都需要明确的 `--agent`。

批量安装与来源列表参考 `vercel-labs/skills` v1.13.1，但为保护共享规范库，**不采用**上游的 `--copy`、`--symlink`、`--rename`，不采用自动选择全部 Agent 且跳过确认的 `--all`，也不做链接失败时的复制回退；上游没有 `--skip-existing` 和 `--dry-run`。

### 接管已有技能

当 DSH 或其他 Agent 中已有普通技能目录，可以接管单个技能：

```sh
skillzentrale skill adopt example --from-agent dsh --global --dry-run
skillzentrale skill adopt example --from-agent dsh --global --yes
```

也可以一次性接管该 Agent 当前 scope 下的全部可接管技能：

```sh
skillzentrale skill adopt --from-agent dsh --all --global --dry-run
skillzentrale skill adopt --from-agent dsh --all --global --yes
```

`adopt` 先计算内容哈希：

- 规范库没有同名实体时，移动到规范库；跨卷时复制并完成完整校验后才删除源。
- 规范库已有同哈希实体时，只补充受管链接。
- 同名但内容不同：单技能接管停止并报 `CONFLICT`；`--all` 跳过该技能、报告 `skipped` 并继续其他技能，不合并或覆盖。
- 已是受管链接：幂等无操作；会补全缺失的锁归属。
- 第三方链接：单技能报错；`--all` 记为 `skipped`/`UNMANAGED_LINK`，不跟随、不删除。

`--all` 与单个 `<skill>` 互斥，一次只处理一个 Agent，scope 必须明确。它只扫描技能根的直接子目录；隐藏条目、普通文件和无 `SKILL.md` 的目录忽略并计入 `ignored_count`；有 `SKILL.md` 但元数据无效或目录名不合规的项报告为 `skipped`。Agent 根就是 Canonical Store 时返回成功空操作及 `root_is_canonical_store`；根不存在时报错。

实际要迁移、补链或更新锁的项目会进入同一个确认计划和事务，写入失败会回滚本批次已做改动并报告 `PARTIAL_FAILURE`，无法恢复的旧副本保留并报告路径。成功结果逐个列出 `adopted`、`already_managed`、`skipped` 及原因，并给出 `ignored_count`；冲突跳过不算执行失败。单技能与批量接管都会记录或补全锁归属：新条目以本地 Canonical 实体绝对路径为来源，`commit`、`git_ref`、`skill_path` 为空；已有条目的来源元数据保留，仅补齐 Agent 与必要哈希；被跳过的技能不改锁。

### 更新

```sh
skillzentrale skill update example --global --yes
```

更新前先运行 `--dry-run` 查看计划。计划列出所有受影响的链接和 Agent，因为用户级规范实体被多个 Agent 共享，更新实体也会改变其他读取者看到的内容。内容已被本地修改时默认停止，不能静默覆盖。

### 卸载

```sh
skillzentrale skill remove example --agent dsh --global --yes
skillzentrale skill remove example --agent dsh --global --purge --yes
```

默认只移除指定 Agent 的受管链接。`--purge` 是单独的实体删除操作，只能由用户直接使用 CLI；它不通过 DSH Agent 工具开放。删除前先确认没有其他受管链接仍依赖该实体。

### 清理受管链接与锁引用

```sh
skillzentrale skill clean --global --dry-run
skillzentrale skill clean --global --yes
skillzentrale skill clean --project --agent dsh --dry-run --json
```

`skill clean` 只协调 Skillzentrale 自己创建的受管目录链接与锁引用，必须明确 `--global` 或 `--project`；`--agent <id>` 可把处理范围限制到一个 Agent。`-g`、`-p`、`-y` 短形式以及 `--dry-run`、`--yes`、`--plan-hash`、`--json` 与其他修改命令一致。它不删除规范实体、非受管目录、技能副本或未受管的 Agent 条目，也不执行接管或清除。

清理资格只看能否找到 Agent 的可执行程序：配置、Skills Root 或项目内容中的残留都不能证明 Agent 已安装；旧版 `vercel-labs/skills --all` 留下的配置或目录也不会让 Agent 失去清理资格。受管链接必须由锁记录证明：正在检查的 Agent 必须出现在对应技能的锁条目 `agents` 中；没有锁关联的用户自建链接即使指向规范实体也会保留。具体规则：

- Agent 未安装（找不到程序）时，如果受管链接所在的物理根没有被任何已安装 Agent 使用，则移除该链接，并从锁中删除选中 Agent 对该技能的引用；未选中的 Agent 不改其锁引用。
- 物理根仍被已安装 Agent 使用：保留链接与锁引用，即使发起清理的 Agent 未安装。
- Agent 已安装：当规范实体存在而锁记录的受管链接缺失时补建链接；此过程离线进行，不改锁，也不会把其他中央技能推给该 Agent。
- 指向缺失规范实体的受管断链会被移除，无论 Agent 状态都会在 `unresolved` 中报告 `MISSING_ENTITY`；如果已安装 Agent 的锁仍引用缺失实体，额外保留其锁引用。命令仍以退出码 0 完成并报告未解决项，而不是假装已经清理完成。恢复位置被非受管目标占用时也作为 `unresolved` 报告（`TARGET_CONFLICT`）。
- 物理根等于 Canonical Store 时不会把它当作受管链接删除。

动作类结果包含 `actions`、`removed_links`、`restored_links`、`removed_lock_references` 和 `unresolved`；`--dry-run` 只显示计划与未解决项。执行前先确认 `PATH` 能找到仍在使用技能根的 Agent 程序，否则它会被按未安装处理。如果无法读取已存在的 Agent 根或条目，命令以 `PARTIAL_FAILURE` 失败，不把未知状态当作已清理。

### 改址整个 Agent 技能根目录

```sh
skillzentrale agent redirect dsh D:/shared/dsh-skills --global --dry-run
skillzentrale agent redirect dsh D:/shared/dsh-skills --global --yes
```

`redirect` 和普通技能安装不同：它改变指定 Agent 的整棵技能根目录。执行前预检目标、保留原目录备份并验证链接可达；切换失败时报告状态。备份不会自动定时清理，需由用户显式处理。该操作不通过 DSH Agent 工具开放。

### 按锁恢复

```sh
skillzentrale sync --global
skillzentrale sync --project
```

`sync` 根据 `~/.skillzentrale/` 的全局锁或项目根目录的 `skillzentrale-lock.json` 恢复固定提交与文件。项目锁随项目共享，跨机器恢复时仍使用相同来源与提交。恢复同样遵循路径安全、哈希校验和不覆盖本地修改的规则。

## 修改确认与 JSON

所有修改命令先形成计划，默认打印计划而不直接落地：

```sh
skillzentrale skill remove example --agent dsh --global --dry-run --json
```

- 交互式终端中，实际执行会要求确认；取消不会修改磁盘。
- 非交互环境必须显式传 `--yes`；缺少时安全停止。
- `--json` 输出机器可读结果，错误带稳定代码。请依据退出码和 JSON 状态判断，不要解析自然语言文本。
- 冲突默认失败，不自动重试、合并或覆盖。
- 某些修改会在结果中返回 `unresolved` 待处理项（例如 `skill clean` 保留的缺失实体引用）；此时命令仍可能以 0 成功退出。除退出码外，还要检查 JSON 结果与警告。

## 安装 DSH 插件

插件位于仓库的 `plugin/` 目录。最简单的方式是在当前 DSH 中打开 **Plugins**，选择添加本地插件/本地目录，指向该目录；也可以下载 Release 中的插件 ZIP，解压后选择解压目录。安装第三方插件会执行其 Host 代码，必须由您审查并批准。

在提供 `plugin_manager` 工具的会话中，官方安装路径是：

```text
plugin_manager(action="install_bundle", target="<绝对路径>/skillzentrale/plugin")
```

安装后检查插件标题、中文/英文描述、图标和诊断，并查看依赖版本是否兼容。插件不要求 Node.js 依赖安装或构建步骤。首次运行 CLI 前确保它已在 `PATH` 中。

本版本插件为 `0.3.5`，需要 `skillzentrale` 0.3.5 CLI 才能使用查询、批量安装、批量接管与清理动作。

### 插件能做什么

- 插件仍只有 `skillzentrale_query` 与 `skillzentrale_mutate` 两个工具，不提供独立管理页。
- 查询当前机器 Agent 与技能状态。`agent.scan` 支持 `all`；`skill.available` 只读列出来源中的可用技能（通过 `skill add --list`），参数为 `source`、`subdir`、`gitRef`、`exclude`。它会访问本地或网络来源，但不是修改操作。查询会把 scope 传给支持 scope 的动作；项目级查询沿调用 Agent 的当前工作目录应用与 CLI 相同的“项目根有直接条目才显示”规则。
- 生成修改计划；执行修改时必须提交与计划匹配的确认信息，不能用一次确认执行不同参数。可用动作新增 `skill.clean`；`skill.add` 支持 `all`、`skills`、`skipExisting`、`exclude`、`subdir`、`gitRef`，其中 `all` 与 `skills` 互斥，`agents` 与显式 scope 仍必填。`skill.clean` 的 scope 必填，`agent` 可选。
- 通过 DSH 创建技能会话；Host 负责状态、权限与创建会话，薄 Client 模块负责命令菜单、提示和结果展示。
- 界面文案提供中文和英文并随 DSH 当前语言自动切换，未知语言回退英文。CLI 始终使用英文。
- Agent 工具不开放 `--yes`、`agent redirect` 和 `--purge`，它们只由用户在 CLI 中执行；清理只协调受管链接，不删除实体或非受管内容。
- 调用 Rust 二进制使用参数数组，不拼接 shell 命令，项目操作使用调用 Agent 的 cwd。

### 通过 DSH 创建技能

CLI 没有创建命令；创建入口在 DSH 中。流程保留用户明确确认，不自动代替用户发消息：

1. 用户在已有会话中调用 `/skillzentrale-create`（不带参数；Create Skill 为无参数动作）。插件解析 `mattpocock/skills` 最新提交，下载并校验三个上游技能及其必要引用，然后创建一个继承当前 Workspace 与 preset 的新会话。回执返回 Session ID 与三个固定提交；**队列接受不等于创建完成，也不会自动聚焦新会话**。若需明确复用缓存，使用 `/skillzentrale-create-cached`。
2. 用户从现有 Sessions 列表打开新会话，亲自发送 `/grill-with-docs <需求>`。此时只开放 `grill-with-docs` 的用户调用面。
3. 需求访谈完成并审阅设计后，用户亲自发送 `/implement <已确认的范围>`；只有 grill 回合正常完成才开放 `implement`，取消或出错不会推进。
4. 检测到真实的 `/implement` 手势后，才开放 `writing-for-agents` 的模型调用面。Agent 用其编写技能说明并完成核对，再执行实现、校验与审查。

三个技能固定为同一次解析得到的完整提交，缓存不可变；半下载不会覆盖旧缓存。网络失败时不能把旧缓存冒充最新，必须由用户另外确认是否使用上次缓存。下载内容中的脚本不会执行，上游技能的调用权限不会被修改。

## 安全边界与已知限制

- Skillzentrale 不是技能市场，不做跨来源技能搜索发现、推荐、遥测或远程安全评分。
- 不扫描整盘，只检查已知路径、相关环境变量与 PATH；配置痕迹不代表程序当前可运行。
- Windows 不支持目录硬链接，因此使用 Junction；Junction 仅支持本地卷上的目录，不支持映射网络卷。Rust 的 Windows 目录符号链接也可能需要开发者模式或相应权限。
- 不自动把整个 Agent 根目录改为链接；只通过 `agent redirect` 显式执行。
- 默认卸载不删除规范实体；只有明确的 `--purge` 才删除。
- `skill clean` 只协调受管链接与锁引用；清理资格只看可执行程序，配置、Skills Root 或项目残留不算已安装证据。它不删除规范实体、非受管目录或副本，不做 adoption 或 purge。
- `skill add --all` 只覆盖规范库中的同名普通目录，符号链接/Junction 实体和非受管 Agent 目标仍冲突；覆盖失败会回滚，成功后不保留旧内容备份。`--skip-existing` 在规范库或任一目标 Agent 根存在同名项（包括断链与未受管项）时跳过整个技能。
- 插件创建技能依赖 GitHub 网络可用性和 DSH 当前版本的技能目录/会话接口；无法解析最新提交时不会假装成功。
- 开发和自动测试只使用隔离 fixture，不迁移真实 Agent。未实际运行的平台不会标记为人工验证。
- 创建流程的分阶段发布在与 DSH 新会话注册之间存在短暂窗口；实现必须验证同名技能的实际 winner，失败时停止而不是让用户输入一个只变成普通文本的斜杠命令。

## 故障排查

- **`skillzentrale` 未找到**：执行 `cargo install --path .` 后重新打开终端，或把 release 二进制目录加入 PATH。
- **Windows 链接创建失败**：确认目标为本地卷目录并检查权限。不要手工复制一份到 Agent 目录来掩盖错误；使用 `doctor` 检查状态后重试 `agent redirect` 或安装。
- **`agent scan` 看不到某个 Agent**：默认只列 Installed Agent；用 `agent scan --all` 查看仅配置或仅命令的记录，并用 `agent list` 对照完整目录。项目级状态需要当前目录的项目 Skills Root 至少有一个直接条目；`agent show <id> --project` 的空结果不是错误。
- **同名技能冲突**：普通 `--skill` 遇到不同内容会停止，`--all` 在未使用 `--skip-existing` 时会覆盖规范库同名普通目录。先查看双方哈希和路径，并用 `--dry-run --json` 检查计划；符号链接/Junction 实体和非受管 Agent 目标不会被覆盖，也不会自动合并。
- **`skill add` 报 `Unmanaged target already exists`**：Agent 根中存在普通副本或第三方链接。先用 `skill adopt <skill> --from-agent <agent> --global|--project --yes` 处理单个技能，或用 `skill adopt --from-agent <agent> --all --global|--project --yes` 接管全部可接管技能，再重试安装；不要手工删除或绕过冲突。
- **`skill add --all` 覆盖了本地修改**：这是未使用 `--skip-existing` 时的明确语义。先用 `--dry-run --json` 检查 `old_sha256`/`new_sha256`，需要保留时加 `--skip-existing` 或改用 `--skill`。
- **`--list` 不接受 Agent、scope 或 `--skip-existing`**：它只接受来源、`--subdir`、`--ref`、`--exclude` 与 `--json`。`--all` 与 `--skill` 并用，或显式 `--skill` 同时被 `--exclude` 排除，都会返回 `SELECTION_CONFLICT`。
- **`--skip-existing` 跳过了技能**：只要规范库或任一目标 Agent 根存在同名条目（包括断链、无效或未受管项）就跳过整个技能；先检查并处理该路径。
- **`skill clean` 移除了仍需要的链接**：清理资格只看 PATH 中能否找到程序；先在正确环境中确认 Agent 程序的发现结果和 `agent scan` 输出。配置、Skills Root 或项目残留不会阻止清理。
- **`skill clean` 报告 `MISSING_ENTITY` 却退出 0**：缺失实体作为 `unresolved` 警告报告，已安装 Agent 的锁引用保留；clean 不会删除或重建实体，恢复交由其他流程处理。
- **文件被本地修改而拒绝更新**：保留并审阅修改后再决定，不会静默覆盖。备份和锁文件信息用于判断需要哪些操作。
- **插件没有出现**：检查 DSH 版本、bundle 安装结果、Plugins 页的诊断和本地插件目录绝对路径。
- **插件 `skill.available` 需要来源访问**：它是只读工具，但本地目录或 Git 来源仍可能联网；它不是修改操作。`skill.clean` 仍须先 `plan` 再按哈希 `apply`，插件不会暴露 `--yes`。
- **插件命令菜单未切换语言**：确认 DSH 当前语言设置；插件元数据由 DSH 语言资源解析，命令菜单由 Client 语言服务订阅更新。未知语言按设计回退英文。
- **技能创建显示网络或提交冲突**：查看返回的错误代码，确认 GitHub 可访问；不要绕过哈希或 TLS 检查。离线复用旧缓存必须另做明确确认。
- **自定义 Agent 路径**：用 `skillzentrale agent add my-agent --name "My Agent" --global-root .my-agent/skills --command my-agent` 添加定义；`agent remove my-agent` 在仍有受管链接时会拒绝。
- **创建会话成功但技能未开放**：读取回执中的 Session ID 与失败阶段。不要重复盲发 `/skillzentrale-create`；先检查当前会话的技能目录和诊断。

## 卸载

1. 在 DSH Plugins 中禁用并移除 Skillzentrale 插件。
2. 移除 CLI：`cargo uninstall skillzentrale`，并删除手动加入 PATH 的二进制。
3. 查看并移除受管技能链接：优先使用 `skillzentrale skill remove ... --global --yes`；旧版工具可能留下无主受管链接，可先用 `skillzentrale skill clean --global --dry-run` 查看清理计划。只有确认实体不再需要时才单独使用 `--purge`。
4. `~/.skillzentrale/` 中的缓存和改址备份不会被自动删除，请检查后显式清理。不要删除仍被 Agent 使用的链接目标。

完整设计、术语与决策分别见 [docs/SPEC-v0.3.md](docs/SPEC-v0.3.md)、[GLOSSARY.md](GLOSSARY.md) 和 [docs/adr/](docs/adr/)。

## 开发与验证

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets --all-features
node scripts/validate-plugin.mjs
node --test plugin/test/client.test.js plugin/test/host.test.js plugin/test/plan.test.js plugin/test/state.test.js plugin/test/upstream.test.js
```

CI 在 Windows、Ubuntu、macOS 上运行这些检查。Release 工作在版本标签 `v*` 或手动触发时构建六个目标并附加插件 ZIP 与 `SHA256SUMS`。测试边界见 [docs/SEAMS.md](docs/SEAMS.md)。
