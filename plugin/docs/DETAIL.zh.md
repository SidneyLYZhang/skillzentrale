![Skillzentrale 技能创建会话与本地化命令引导](preview.zh.svg)

# Skillzentrale

在 DeepSeek Harness 中管理本地 Agent 技能，提供明确计划、共享目录链接与引导式技能创建工作流。

## 功能

- 列出受支持的 Agent，并展示本机实际探测到的证据。`agent.scan` 默认只列 Installed Agent，`all` 可显示其他实际检测到的状态。
- 只读查看本地技能、共享实体、链接和诊断信息，并用只读的 `skill.available` 列出来源中的可用技能。
- 为新增、接管、更新、移除和清理生成计划；只有计划哈希精确匹配并得到明确确认后才执行。`skill.add` 支持 `all`、`skipExisting`、`exclude`、`subdir` 与 `gitRef` 批量选择；`skill.adopt` 支持单技能接管，或用 `all: true` 接管某个 Agent 根目录中全部可接管技能；`skill.clean` 只协调受管链接与锁引用。
- 使用刚拉取并固定提交的工作流启动引导式技能创建会话。

## 使用方式

使用只读工具 `skillzentrale_query` 查询状态或诊断。`skill.available` 同样只读，但会读取显式本地或 Git 来源，可能使用网络。修改时，先以 `action: "plan"` 调用 `skillzentrale_mutate`，审阅返回的预览和哈希；得到用户批准后，再以相同参数、该哈希与 `confirm: true` 调用 `action: "apply"`。Agent 工具不开放 `--yes`、技能根目录改址或共享实体清除。`skill.clean` 只协调受管链接与锁引用：移除不再需要的链接和锁引用、补齐缺失的锁记录链接；不删除规范实体、非受管目录或副本。

使用 `/skillzentrale-create` 刷新上游最新工作流并创建会话，不会自动发送提示词。请从“会话”列表打开返回的会话，亲自发送 `/grill-with-docs`；审阅完成后亲自发送 `/implement`。插件先开放 `grill-with-docs`，只有真实 grill 调用且回合正常完成后才开放 `implement`，检测到真实 implement 调用后才向模型开放 `writing-for-agents`。仅当明确要离线复用上次已校验的提交时，使用 `/skillzentrale-create-cached`。

## 工作原理

Host 负责工具注册、动作白名单、子进程调用、认证创建路由、缓存校验和逐会话技能门控。薄 Client 负责随语言实时更新的命令菜单并展示 Host 回执。创建动作只发送同源、仅所有者可用的请求，不会冒充模型提示词或用户技能调用。

## 配置与限制

确保 Rust 可执行文件 `skillzentrale`（本插件版本需要 0.3.5）在 `PATH` 中，或在插件行配置 `binaryPath`；还可配置 `cacheRoot` 与 `timeoutMs`。插件没有独立管理页面。`skill.clean` 可能报告未解决的缺失实体且仍以 0 退出；它保留已安装 Agent 的锁引用，不删除实体。`skill.add` 配合 `all` 时，若未使用 `skipExisting`，可能覆盖规范库中的同名普通目录，且不保留持久备份；执行前先审阅计划。创建操作需要 Web/HTTP 载体与 GitHub 网络；缓存创建是需要用户明确选择的离线路径。阶段状态只存在于插件进程生命周期，失败或取消的回合不会推进。完整工具表、验证步骤和待实机验证项见包内 README。
