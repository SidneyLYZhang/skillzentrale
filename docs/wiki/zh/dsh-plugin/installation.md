# 安装 DSH 插件

## 前置条件

需要能运行插件的 DSH `0.4.0-rc.1`（manifest `engines.dsh` 为 `^0.4.0-rc.1`），以及按 [CLI 安装说明](../installation.md) 放到 PATH 的 `skillzentrale` 0.3.2。本版本插件为 0.3.2；插件没有 npm 依赖或安装脚本。

## 从官方界面安装

1. 从 [v0.3.2 Release](https://github.com/SidneyLYZhang/skillzentrale/releases/tag/v0.3.2) 下载并解压 `skillzentrale-dsh-plugin.zip`，或使用仓库的 `plugin/` 目录。
2. 打开 **Plugins**，选择添加本地插件/本地目录，选到包含 `package.json` 的目录（不是它的上级或内部 `lib`）。
3. 启用名为 `local.skillzentrale.dsh` 的行，检查中英文标题、描述、图标和详情，确认无版本/清单诊断。
4. 重新加载或在新会话中验证工具。安装第三方插件会执行 Host 代码，应仅安装已校验来源。

自动化会话可使用官方 `plugin_manager(action="install_bundle", target="<绝对路径>/plugin")`；结果 `application: "applied"` 才是已生效。若值为 override/failed/restart-required，按返回提示处理。不要手改 profile 配置。

## 配置

插件行 `config` 支持 `binaryPath`（默认 `skillzentrale`）、`cacheRoot`（默认 `~/.skillzentrale/creation-skills`）、`timeoutMs`（默认 `120000`）。可只设置需要覆盖的字段。创建命令需要 Web/HTTP carrier；无 `webServer` 的 Host 仍有管理工具。

## 验证

在新会话调用 `skillzentrale_query` 的 `agent.list`，应返回 `ok: true`；用 `agent.scan`（可带 `all: true`）核对扫描范围，用 `skill.available` 指定已知来源核对只读列表。调用 `skillzentrale_mutate` 的 `plan` 应得到计划哈希；`skill.clean` 与带 `all` 的 `skill.add` 也必须先 plan 再按哈希 apply。切换 DSH 语言，下一次命令菜单应显示对应语言。执行创建动作后应从 Sessions 打开回执中的 Session，并亲自发送 `/grill-with-docs`。

## 升级与卸载

升级 CLI 后，用新的插件目录重新安装或重建该插件行；在 Plugins 禁用并移除 bundle 可停止其代码。卸载插件不会删除共享技能或 `~/.skillzentrale` 缓存。
