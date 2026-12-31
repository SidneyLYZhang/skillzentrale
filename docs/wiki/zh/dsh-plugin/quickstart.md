# DSH 插件入门

1. 安装 CLI，并在终端确认 `skillzentrale --version` 为 `0.3.2`。
2. 在 Plugins 安装并启用 `local.skillzentrale.dsh`，打开新会话。
3. 让 Agent 调用只读工具 `skillzentrale_query`，`action` 选 `agent.list`，检查支持的 Agent；用 `agent.scan`（可带 `all: true`）区分 Installed 与其他实际检测到的状态，用 `skill.available` 指定来源列出可用技能（只读，可能访问网络）；再选 `skill.list`。
4. 在会话调用 `/skillzentrale-create`。Client 显示已本地化的进度/结果；Host 获取最新上游提交、校验并创建新会话，不会代你发送提示词。
5. 从 Sessions 打开新会话，亲自发送 `/grill-with-docs <需求>`。只在 grill 真实调用且回合正常完成后才开放 `/implement`。
6. 审阅需求设计后亲自发送 `/implement`；检测到真实 implement 才能由模型加载 `writing-for-agents` 创建并核定技能。
7. 成功后用 `skillzentrale skill list` 查看新技能与链接。GitHub 不可用时不自动用旧缓存；须明确调用 `/skillzentrale-create-cached`。
