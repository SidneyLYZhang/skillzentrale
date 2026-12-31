# 深入说明

## 职责边界

Host 拥有工具、计划哈希、认证 HTTP 路由、上游缓存和 Session 创建；薄 Client 只注册本地化命令并展示回执。没有独立管理页面，公开工具仍只有 `skillzentrale_query` 与 `skillzentrale_mutate`。Host 侧工具调用使用调用 Agent 的工作目录，项目级操作落在当前项目；支持 scope 的查询会把调用方提供的 scope 传给 CLI。

## 查询、批量安装与清理

- 查询：`agent.scan` 的 `all` 只扩展检测状态；`skill.available` 通过 `skill add --list` 读取显式来源，是只读操作，但会访问本地或 Git 来源，远程可能需要网络，不能当作修改。`agent.scan`、`agent.list`、`agent.show`、`skill.list`、`skill.show`、`doctor` 接受可选 scope；`skill.available` 不接受 scope。
- 修改：新增 `skill.clean`；`skill.add` 支持 `all`、`skipExisting`、`exclude`、`subdir`、`gitRef`。`all` 与 `skills` 互斥，`agents` 与显式 scope 仍必填；`skill.clean` 的 scope 必填，`agent` 可选。所有操作仍先 plan，再以精确 `expectedPlanHash` 与 `confirm=true` apply；`--yes`、redirect 与 purge 不暴露。
- 边界不变：`skill.clean` 只协调受管链接与锁引用，不删除实体或非受管内容；`skill.add --all` 只在明确选择全部技能时覆盖规范库中的同名普通目录，失败回滚，成功后不保留旧内容备份。

## 创建流程与安全

Client 的 `/skillzentrale-create` 向同源 `/skillzentrale/create` 发送带专用 header 的 JSON。路由要求 owner、同源、允许的 Content-Type、请求体不超过 4096 字节；它解析调用 Session，短暂注册内部传输命令，完成后清理。它不调用 `sessionController.prompt`，也不伪造 skill-invocation。

上游来自 `mattpocock/skills`。每次创建解析最新完整提交，按该 SHA 下载 tar.gz，在内存/临时 staging 中拒绝路径穿越、链接、重复项和超限文件，校验 UTF-8/frontmatter/调用语义及内容摘要，再原子发布到按提交/digest 区分的不可变缓存。网络失败不自动回退旧缓存。

阶段门控：初始仅 `grill-with-docs` 用户面；观察到真正 grill 指令调用且回合 completed 后才开放 `implement` 用户面；真正 implement 指令调用后才开放 `writing-for-agents` 模型面。取消、错误、普通回合或单独提交不等于阶段完成；开放前检查实际 winner 是否被其他技能遮蔽。

## 状态、故障与扩展

Agent 目录包括 Vercel 最新集合、DSH 与 `~/.skillzentrale/config.json` 自定义定义；旧 ID 为兼容别名。自定义配置只声明元数据，不执行命令。涉及高风险根改址或实体清除仍在 CLI 中执行。

插件状态不是持久会话日志；重启 Host 后内存阶段丢失。插件无 npm 依赖。Agent 工具不提供 `--yes`、redirect 或 purge。不同平台目录链接由 Rust 核心处理：Windows 使用 Junction，Unix 使用符号链接，不静默复制。
