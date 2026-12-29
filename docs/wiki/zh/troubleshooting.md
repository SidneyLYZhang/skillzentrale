# 故障排查

- **`skillzentrale` 找不到**：确认已把 Release 解压文件所在目录加入 PATH，并重开终端；插件也可设 `binaryPath`。
- **Agent 没有被 `scan` 发现**：先用 `agent list` 确认受支持，再检查程序、配置或技能根是否存在；`agent show <id>` 对比两个 Scope。自定义适配器用 `agent add`。
- **`UNKNOWN_AGENT`**：检查拼写或使用兼容别名；未知过滤现在直接失败，不再伪装为空列表。
- **`INVALID_CONFIG` / `CONFIG_*`**：检查 `~/.skillzentrale/config.json` 的 `version: 1` 与字段；损坏配置不会静默忽略。
- **`CONFLICT`**：共享库已有同名不同内容；审阅路径和哈希，不自动合并。
- **`MODIFIED` / `LOCK_MODIFIED`**：本地实体不同于锁；不要强制覆盖，先保留修改或用 doctor 诊断。
- **`AGENT_SCOPE_UNSUPPORTED`**：该 Agent 没有所请求 scope 的根；项目级专用 Agent 不应传 `--global`。
- **`LINK_CREATE_FAILED`**：检查目标为本地卷、权限和已有冲突；Windows Junction 不支持映射网络卷。不要手工复制掩盖错误。
- **`skill list --updatable` 非零退出**：远程或来源解析失败会明确告警；普通 `skill list` 不联网，可先确认本地状态。
- **`doctor` 退出 2**：表示发现断链/漂移/坏锁等问题，逐项读取 JSON `issues`；它不是运行崩溃。
- **插件工具不可用**：检查 DSH 版本、bundle applied、CLI PATH、插件行配置。创建菜单需要 Web carrier。
- **`/skillzentrale-create` 无结果或显示网络失败**：检查 Client 回执、GitHub 访问和 Home 权限；不要不断重试，先解决错误码。已有可用缓存时由用户明确调用 `/skillzentrale-create-cached`。
- **grill 后没有 implement**：必须是用户真正 `/grill-with-docs` 调用且回合正常 completed；取消/出错/普通消息不推进。检查 winner 冲突和回执。
- **创建后没自动发消息**：这是设计要求。从 Sessions 打开并亲自输入 `/grill-with-docs` 与 `/implement`。
- **版本仍旧**：`skillzentrale --version` 应为 0.2.0；下载对应平台/架构的 v0.2.0 归档并覆盖旧二进制，插件包也应重新安装/重建。
