![Skillzentrale 技能创建会话与本地化命令引导](preview.zh.svg)

# Skillzentrale

在 DeepSeek Harness 中管理本地 Agent 技能，提供明确计划、共享目录链接与引导式技能创建工作流。

## 功能

- 列出受支持的 Agent，并展示本机实际探测到的证据。
- 只读查看本地技能、共享实体、链接和诊断信息。
- 为新增、接管、更新和移除技能生成计划；只有计划哈希精确匹配并得到明确确认后才执行。
- 使用刚拉取并固定提交的工作流启动引导式技能创建会话。

## 使用方式

使用只读工具 `skillzentrale_query` 查询状态或诊断。修改时，先以 `action: "plan"` 调用 `skillzentrale_mutate`，审阅返回的预览和哈希；得到用户批准后，再以相同参数、该哈希与 `confirm: true` 调用 `action: "apply"`。Agent 工具不开放技能根目录改址或共享实体清除。

使用 `/skillzentrale-create` 刷新上游最新工作流并创建会话，不会自动发送提示词。请从“会话”列表打开返回的会话，亲自发送 `/grill-with-docs`；审阅完成后亲自发送 `/implement`。插件先开放 `grill-with-docs`，只有真实 grill 调用且回合正常完成后才开放 `implement`，检测到真实 implement 调用后才向模型开放 `writing-for-agents`。仅当明确要离线复用上次已校验的提交时，使用 `/skillzentrale-create-cached`。

## 工作原理

Host 负责工具注册、动作白名单、子进程调用、认证创建路由、缓存校验和逐会话技能门控。薄 Client 负责随语言实时更新的命令菜单并展示 Host 回执。创建动作只发送同源、仅所有者可用的请求，不会冒充模型提示词或用户技能调用。

## 配置与限制

确保 Rust 可执行文件 `skillzentrale` 在 `PATH` 中，或在插件行配置 `binaryPath`；还可配置 `cacheRoot` 与 `timeoutMs`。插件没有独立管理页面。创建操作需要 Web/HTTP 载体与 GitHub 网络；缓存创建是需要用户明确选择的离线路径。阶段状态只存在于插件进程生命周期，失败或取消的回合不会推进。完整工具表、验证步骤和待实机验证项见包内 README。
