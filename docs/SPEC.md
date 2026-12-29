# Skillzentrale 实现规范

状态：**首版实现已完成，正在整合验证与发布**。Q1–Q19（含 Q14a）均已确认，三个公共 seam 已获确认；Windows 已完成构建、行为测试和 DSH 安装调用验证，其他平台由 GitHub Actions 验证。

## 1. 目标

交付一个名为 `skillzentrale` 的 Rust CLI 和 DSH Host 核心加薄 Client 插件，用于识别本地 Agent、管理技能实体与技能目录、以最小文件占用共享技能，并在 DSH 中提供经过需求探索的技能创建流程。

参考 `vercel-labs/skills` 的规范存储、技能级链接、提交固定、内容哈希与锁文件机制，但冲突处理必须更显式、更安全。

## 2. 非目标

- CLI 不创建技能，不提供 `create`、`init`、`find`、`search` 或 `recommend`。
- 不建设技能市场、推荐、遥测或远程安全评分。
- 首版不开发独立 DSH 管理页面。
- 开发测试不迁移或修改真实 Agent 的目录。
- 不把未实际运行的平台标记为已人工验证。

## 3. 范围与存储

- 同时支持用户级和项目级技能；读操作默认汇总两种范围。
- 修改操作必须明确 `--global` 或 `--project`，以及操作所需的 Agent、Skill 和目标。
- 用户级规范实体默认复用 `~/.agents/skills`，不另建重复实体库。
- 项目级规范实体使用项目内的 `.agents/skills`。
- skillzentrale 自身默认仅在首次写入时创建 `~/.skillzentrale/`。
- 状态根下保存全局配置与全局锁；创建技能缓存和重定向备份只在首次需要时创建。
- 项目级锁文件为项目根目录的 `skillzentrale-lock.json`，由项目决定是否提交版本控制。
- 下载与安装 staging 使用系统临时目录，结束后清理。

## 4. Agent 识别

内置适配器：DSH、Claude Code、Codex、Cursor、Gemini、GitHub Copilot、OpenCode、Kimi/Kimi Code、Qoder/Qoder CN、Qwen、Aider Desk、通用 `.agents/skills`，并支持自定义 Agent 路径。

只探测已知配置位置、相关环境变量与 PATH，不扫描整盘。结果分别报告：

- 命令是否存在；
- 配置是否存在；
- Skills Root 是否存在；
- 链接类型、目标和可达性；
- 无权限或无法确定的状态。

配置痕迹不等于可运行安装，命令未进入 PATH 不等于未安装。扫描默认只读，不读取凭证。

## 5. 链接与修改安全

- 日常安装使用技能级目录链接；Windows 默认 Junction，Unix 默认符号链接。
- 不用逐文件硬链接替代目录链接，不在链接失败时静默复制。
- `agent redirect` 单独处理整个 Skills Root 改址，先预检、备份、验证，再完成切换。
- 所有修改先输出计划；TTY 下由用户确认，非交互实际执行要求 `--yes`。
- 冲突默认停止；原子写入状态文件，失败时报告无法回滚的部分。
- 卸载默认只移除受管链接；实体删除必须单独 `--purge`。
- 重定向备份保留到用户显式清理，不做定时删除。

## 6. Adoption 与去重

`adopt` 先计算内容哈希：

1. Canonical Store 无同名技能时，移动实体，或跨卷复制并校验后删除源，再创建受管链接。
2. 已有同哈希实体时，只补充受管链接。
3. 同名但内容不同时停止并展示冲突，不自动合并或覆盖。
4. 未明确选择的目录和链接保持原状。
5. 跨卷源删除必须发生在完整校验之后。

## 7. CLI 命令面

```text
skillzentrale agent scan
skillzentrale agent list
skillzentrale agent show <agent>

skillzentrale skill list
skillzentrale skill show <skill>
skillzentrale skill adopt <skill> --from-agent <agent>
skillzentrale skill add <source> --skill <name> --agent <agent>
skillzentrale skill update [skill...]
skillzentrale skill remove <skill> --agent <agent> [--purge]

skillzentrale agent redirect <agent> <target>
skillzentrale sync
skillzentrale doctor
```

- Agent 与 Skill 选择参数可重复，以支持一次计划处理多个明确目标。
- 所有命令支持 `--json`；计划支持 `--dry-run`；实际执行使用 TTY 确认或 `--yes`。
- 更新中央实体的计划必须列出所有会受影响的链接和 Agent，不能假装只更新某一个读取者。
- JSON 输出具有稳定结构；错误具有稳定机器可读代码。

## 8. 来源、锁与同步

支持本地目录、GitHub 仓库/子目录和通用 Git URL。远程来源在临时目录获取，只安装显式选择的技能。

安装前检查路径穿越、绝对路径、重复项、链接逃逸、异常文件类型、总大小和文件数。不得执行下载内容中的脚本。

记录来源、完整提交 SHA、安装路径与内容哈希。`sync` 按锁文件恢复，`update` 显式推进提交，`doctor` 检查断链、重复实体、来源漂移、内容修改和不受管目录。修改过的本地内容不能被静默覆盖。

## 9. DSH 插件边界

- 当前目标版本为 DSH `0.4.0-rc.1`，声明 `engines.dsh: ^0.4.0-rc.1`。
- Host 核心加薄 Client 伴随模块；复用 Chat、工具卡和 Sessions 列表，不提供独立管理页面。
- 提供只读查询，以及“先计划、后按计划哈希确认”的修改工具。
- 插件可执行 add/adopt/update/remove；`agent redirect` 与 `--purge` 仅开放给用户 CLI。
- 插件用参数数组启动 Rust 二进制，不经过 shell。
- 技能创建会话继承当前 Workspace 和 preset；创建回执不冒充任务完成或自动聚焦。
- DSH 中所有面向用户的插件文本提供中英文，并随当前 DSH 语言自动切换；未知语言回退到英文。CLI 帮助、自然语言输出和 JSON 字段统一使用英文。
- 当前安装的 Client `ctx.locale` 提供活动语言、订阅和命名字典；Host 命令描述为固定字符串。因此增加无独立页面的薄 Client 伴随模块，本地化命令菜单、提示和结果展示；Host 继续负责实际操作与权限边界。
- bundle 包含合法 manifest、patch、中英文元数据与详情、原创图标、README、运行时与技能资源，并通过安装和新会话验证。

## 10. 上游创建技能

来源为 `mattpocock/skills`。每次启动创建流程时解析三个技能共同来源的最新提交，下载并校验 `grill-with-docs`、`implement`、`writing-for-agents` 及其必要引用。

- 一次创建运行固定完整提交 SHA 与内容 digest。
- 缓存不可变，staging 完成后原子发布，旧缓存不被半下载覆盖。
- 网络失败不得把旧缓存冒充最新；复用旧 SHA 需要独立用户确认。
- 不执行上游脚本，不修改技能的 invocation 语义。
- 当前开发基线已固定为 `a4351dd7ce7ab86cc94a183efb05abaccbae2470`，但运行时仍需刷新。
- 用户在原会话调用 `/skillzentrale-create` 后，插件刷新技能并创建专用会话，不代发技能调用；用户亲自发起 grill，审阅后亲自发起 implement，writing-for-agents 在实现与核定阶段加载。
- 启用严格阶段门控：初始只发布 grill 的用户面；grill 正常完成后才发布 implement 的用户面；检测到真实 `/implement` 手势后才发布 writing-for-agents 的模型面。取消或出错不推进，开放前验证同名技能的实际 winner。

## 11. 平台与交付

- Rust 核心按 Windows、macOS、Linux 编写。
- 当前 Windows 本机完成构建、单元测试与 fixture 集成测试，提供 Windows 可执行文件。
- GitHub Actions 在 Windows、Ubuntu、macOS 上运行格式检查、Clippy、Rust 测试、CLI 集成测试、插件语法/清单与打包检查。
- Release 构建 Windows x64/ARM64、Linux x64/ARM64、macOS x64/ARM64 和平台无关的 DSH 插件 ZIP，附 SHA-256 校验。
- 版本从 `v0.1.0` 开始，标签触发并支持手动运行；首版不自动发布 crates.io 或 npm。
- 完成实现后提交本地 Git，运行代码审查并叠加修复。
- 经批准后安装 DSH 插件并验证；真实 Agent 迁移不作为测试副作用。
- 完成测试与代码审查后，创建并推送 Public 仓库 `SidneyLYZhang/skillzentrale`，主分支为 `main`，不得强制覆盖已有仓库。
- 使用 MIT License；`README.md` 为完整中文说明，`README.en.md` 为对应英文说明。

## 12. 总体验收条件

- CLI 不提供创建或发现技能能力，所有约定命令具有可读帮助、JSON 输出和稳定退出行为。
- Agent 探测只读、有限范围、状态可区分，能识别本机已有共享链接。
- 选定技能安装不产生额外 Agent 目录或无关副本，冲突与断链可诊断。
- add/adopt/update/remove/sync/redirect 的成功、冲突、取消和失败路径均有 fixture 测试。
- DSH 插件满足当前官方打包要求，工具与技能在新会话可见，权限边界与回执语义经过验证。
- DSH 插件界面按当前语言自动显示中英文，未知语言回退英文；CLI 全程使用英文。
- 创建流程实际使用三个上游技能的固定 SHA，保留用户调用语义和 writing-for-agents 编排核定。
- README 包含先决条件、构建、安装、配置、全部命令、插件安装、创建流程、链接限制、故障排查与卸载。

## 13. 启动门

用户已于 2026-12-29 明确授权正式开始，Git 与远程仓库已绑定。已按最新版 `implement` 加载 `tdd` 并提出三个公共 seam；在用户确认这些 seam 前，不得编写行为测试或实现行为。确认后逐个垂直切片执行红、绿循环。

## 附录 A：调研依据

- 参考管理实现：`vercel-labs/skills` 提交 `cf40f6eb937e8ec9212250622e95d59b276f6802`，重点阅读 `src/agents/definitions.ts`、`src/agents/installer.ts`、`src/lock/local.ts`。
- 创建技能基线：`mattpocock/skills` 提交 `a4351dd7ce7ab86cc94a183efb05abaccbae2470`；三个主技能及必要依赖已下载到系统临时目录并逐文件校验 SHA-256。
- DSH：当前运行版本 `0.4.0-rc.1`；通过 Runtime Inspect、当前安装的技能注册源码、会话控制器源码和官方插件文档核实。
- Windows 链接：Microsoft 的 Hard Links and Junctions 文档确认硬链接仅支持同卷文件，Junction 支持本地目录；Rust `symlink_dir` 文档确认 Windows 符号链接的权限限制。
- 本机状态：已有 `~/.agents/skills` 共享中枢及多个 Agent Junction，DSH 的 `~/.dsh/skills` 当前独立；全程只读探测。
- GitHub：已认证账号 `SidneyLYZhang`，目标仓库 `SidneyLYZhang/skillzentrale` 在调研时不存在；未创建仓库或读取有效凭证。
