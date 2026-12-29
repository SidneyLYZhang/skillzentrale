# Skillzentrale v0.2.0 实现规范

状态：Q1–Q11 已确认，等待用户最终确认设计共识并正式启动实现。本文覆盖 `v0.1.0` 的 [SPEC.md](SPEC.md)；两者冲突时以本文为准。

## 1. 目标

在已发布的 `v0.1.0` 基础上，修复 CLI 和 DSH 插件缺陷，完成此前遗留功能，补齐中英文完整 Wiki，并按 DSH 官方契约优化插件信息。所有版本信息统一为 `0.2.0`，发布 `v0.2.0` 且保留 `v0.1.0`。

## 2. Agent 目录与自定义 Agent（Q1、Q7、Q9、Q10）

### 受支持 Agent 目录

- 以 `vercel-labs/skills` 最新 `docs/agents.md` 为主要参考，收录其完整 Agent 集合，使用对应的规范项目级/用户级路径和可用探测线索。
- 额外保留 DSH（DeepSeek Harness）适配器。
- 新输出使用上游客制 ID；为 v0.1 已使用的 ID 保留兼容别名，例如 `kimi-code` 与 `gemini-cli`。
- 正确表达仅项目级 Agent，不能为其虚构用户级根目录。
- Kiro 等有额外资源配置说明的 Agent 在 Wiki 中保留注意事项，不自动修改其配置文件。

### 自定义 Agent

```text
skillzentrale agent add <id> --name <name> --global-root <path>
  [--project-root <path>] [--command <name>] [--config <path>]
skillzentrale agent remove <id>
```

- 保存到 `~/.skillzentrale/config.json`，使用显式版本与结构校验。
- 拒绝覆盖内置 Agent、重复 ID、非法 ID 和空/危险路径。
- 自定义定义进入 `agent list/scan/show` 及 add/adopt/remove/sync/redirect/doctor 的解析路径。
- `agent remove` 在仍有受管链接或技能引用时默认拒绝；确认清理方式后再移除定义，不静默破坏链接。

### `agent list`、`agent scan`、`agent show`

- `agent list`：展示完整受支持 Agent 目录（内置 + 自定义），包括 ID、名称、程序可用性、检测状态、用户级根目录；仅项目级 Agent 明确显示不适用。
- `agent scan`：只展示当前机器实际探测到证据的 Agent，包括程序、配置或技能根证据；展示 Agent、Scope、状态、程序、配置、技能根。相同物理根与相同 Scope 的重复记录去重，不伪造不同位置。
- `agent show <agent>`：默认展示 global 和 project 两段并明确标注 Scope；`--global` / `--project` 仅保留一段。每条包含名称、状态、程序与路径、配置证据、技能根、链接类型/目标/可达性、技能数量。
- 未知 Agent ID 必须返回稳定错误，不得返回空集并成功退出。
- 识别状态分开说明命令、配置和技能根证据；“程序存在”不等于已配置，“配置存在”不等于当前可运行。

## 3. CLI 人类可读输出（Q2）

- 默认人类输出统一为对齐的 ASCII 表格与简洁摘要，不依赖 ANSI 颜色或 Unicode 边框。
- 读命令：Agent 目录、扫描结果、技能列表、技能详情、诊断均有明确列名、字段区和空状态摘要。
- 修改命令：计划以动作表展示目标、变化和影响范围，显示计划哈希；执行成功摘要列出实际动作；空计划不得误报需要确认。
- 错误：稳定格式 `error[CODE]: message`，退出码保持可脚本判断。
- `--json` 保持机器可读 schema，不混入表格文案；JSON 结构变化需版本化并覆盖测试。
- CLI 帮助及自然语言保持英文。

## 4. Skill 列表、详情与缺陷修复（Q3、Q11）

- `skill list` / `skill show` 不得因相同技能名丢失不同 Agent、路径或 Scope 的位置；按 (scope, skill, agent/path) 正确组织。
- 提供指定 Agent 过滤；未知 Agent 报错。
- 修复项目级规范库与 Agent 根相同的场景：add/remove/adopt 不创建自引用链接，按共享根语义正确计划、去重和卸载。
- 锁中跨平台相对路径统一用 `/`；保留对旧 Windows 分隔符锁的读取兼容。
- `doctor` 遇到不可解析锁必须报告问题，不静默忽略。
- `sync` 空锁/无动作计划不误报待确认；本地非 Git 来源无法按提交恢复时清晰报告原因。
- `update` 在执行前识别无变化项，不无意义重写实体或计划。
- 修改计划与执行仍要求明确 scope、TTY 确认或 `--yes` / 计划哈希。

### `skill list --updatable`

- 普通 `skill list` 保持只读本地、不联网。
- 只有受 Git 来源锁管理、本地实体内容与锁哈希一致、重新获取来源后选中技能内容哈希与锁不同的技能才列入。
- 比较技能内容哈希而不是仅比较仓库提交；仓库无关提交、其他目录变化不误报。
- 输出仅包含可更新技能，列为 Skill、Scope、Repository、Current、Latest。
- 多个技能共用仓库时按仓库去重获取。
- 远程获取、来源或解析失败必须明确诊断并以非零退出，不得静默当成最新或无更新。
- 测试只用本地 Git/HTTP fixture，且验证无变化、无关提交、实际技能变更、本地修改、来源缺失与失败。

## 5. 插件信息与界面（Q5、Q6）

- 以当前安装的 DSH 0.4 官方契约为准；落实 `dsh-pu.md` 的内容结构，不加入当前宿主不采纳的旧 TUI/历史字段。
- 中英文 `meta.title`、`meta.description` 简短准确。
- 本地化完整详情文档（`meta.detail`）包含：功能、使用、工作原理/能力接缝、Web UI 命令与交互、工具表及边界、安装与配置、验证步骤、已知限制。
- 根 README 完善为可独立阅读的安装与使用说明；详情预览保持最多一张有意义的图片。
- 工具调用、命令菜单、结果回执与未知语言回退继续保持中英文自动切换。
- 修正 Client 薄模块真正展示 Host 成功/失败回执；不把 HTTP 200 当作完成。
- 真实 DSH 安装、工具调用、双语资源/命令和创建流程需要端到端验证；不能自动确认的视觉部分如实记录。

## 6. Wiki（Q4）

在 `docs/wiki/` 同时提供结构和内容对应的完整中文与英文版：

```text
docs/wiki/
  README.md                 导航
  zh/installation.md        CLI Release 安装（不含源码构建）
  zh/cli-manual.md          man 风格全命令手册
  zh/dsh-plugin/installation.md
  zh/dsh-plugin/quickstart.md
  zh/dsh-plugin/guide.md
  zh/dsh-plugin/advanced.md
  zh/troubleshooting.md
  en/...                    对应英文完整版本
```

- CLI 安装只从 GitHub Releases 开始：识别平台与架构、下载归档、校验 SHA-256、解压、加入 PATH、验证版本与帮助；包含 Windows/macOS/Linux、权限、升级与卸载，不包含源码构建步骤。
- CLI 手册按常见 man 结构：NAME、SYNOPSIS、DESCRIPTION、OPTIONS、COMMANDS、EXAMPLES、EXIT STATUS、ENVIRONMENT、FILES、SEE ALSO；覆盖本次新增参数和自定义 Agent 命令。
- DSH 插件安装文档包含兼容版本、CLI 前置、从官方 Plugins 界面添加本地目录与从 Release ZIP 的完整步骤、启用与重建、配置 `binaryPath`/`cacheRoot`/`timeoutMs`、验证和卸载。
- 入门文档给出首次安装到第一次成功查询/安装技能的最短路径；使用说明解释修改计划、scope、链接、adopt/update/sync；详解说明存储拓扑、安全模型、Host/Client 权限、分阶段创建、最新上游缓存、故障恢复和设计限制。
- 主中英文 README 保留概览并链接到对应 Wiki，避免多份说明互相漂移。

## 7. 此前遗留项（Q6）

- 自定义 Agent 配置按本规范实现。
- 修正 DSH 工具调用项目级操作时使用调用 Agent 当前工作目录，而不是 Host/profile 进程目录；真实查询验证 project 路径。
- 真实 DSH 插件端到端验证：工具查询、项目修改计划、`/skillzentrale-create` 实际创建继承 Workspace/preset 的 Session、三技能固定 SHA/缓存、无自动 prompt、阶段门控、中英文回执展示。
- 不迁移或改写真实 Agent 既有技能作为测试副作用；实际插件重载与验证经用户已授权范围执行。
- 对照本轮代码审查发现再次复核锁原子写、来源限制、HTTP 限长和阶段门控、Client 回执。

## 8. 版本与发布（Q8）

- `Cargo.toml`、`Cargo.lock`、`plugin/package.json`、文档版本示例/徽章与 CLI `--version` 统一 `0.2.0`。
- 保留 `v0.1.0` tag/release；最终通过三平台 CI。
- 推送 `main` 与 `v0.2.0` tag，Release 六平台归档、插件 ZIP、SHA-256 校验和全部成功。
- 不自动发布 crates.io 或 npm；继续使用 MIT License。

## 9. 验收

- Rust 格式、Clippy、单元/进程级测试、Release 构建通过；新增表格/scope/updatable/自定义 Agent/锁兼容/重根测试通过。
- 插件 Node 行为测试、清单与双语资源验证通过；真实 DSH 安装与端到端结果留证。
- 中英文 Wiki 导航完整、命令与 `--help`/实际输出一致，无源码构建作为安装前置。
- 新版本 CI 绿、Release 资产完整、tag 指向最终提交；工作区提交并推送。

## 10. 启动门

需用户明确确认本轮设计共识并正式启动后，才加载最新版 implement/tdd、更新代码与运行测试。
