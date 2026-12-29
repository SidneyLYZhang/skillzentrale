# Skillzentrale

Skillzentrale 是一个用 Rust 编写的本地技能与 Agent 管理工具，并提供 DSH 插件。它复用现有的共享技能实体库，用目录链接把技能暴露给不同 Agent，避免在每个 Agent 目录中重复保存副本。

English: [README.en.md](README.en.md)

## 当前能力

- 只读识别本机已知 Agent、配置目录和技能根目录，区分“命令存在”“配置存在”“技能目录存在”和“状态未知”。
- 管理用户级与项目级技能：安装、接管已有技能、更新、卸载、恢复和诊断。
- 用户级实体的唯一权威位置是 `~/.agents/skills`；项目级是项目内的 `.agents/skills`。
- DSH 插件提供查询工具、带计划哈希确认的修改工具、双语命令界面和分阶段技能创建流程。
- **CLI 不创建技能，也不搜索、发现或推荐技能。**

完整设计见 [docs/SPEC.md](docs/SPEC.md)。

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
skillzentrale agent list
skillzentrale agent show dsh
skillzentrale skill list
skillzentrale skill show example
skillzentrale doctor
```

只读扫描不会创建目录或链接，也不会读取 Agent 凭证文件。`doctor` 检查断链、重复实体、来源漂移、内容修改、不受管目录等问题。

### 安装新技能

```sh
skillzentrale skill add ./path/to/skill --skill example --agent dsh --global --dry-run
skillzentrale skill add ./path/to/skill --skill example --agent dsh --global --yes

skillzentrale skill add https://github.com/owner/repo.git --skill example --agent claude-code --global --yes
skillzentrale skill add owner/repo --skill example --agent codex --project --yes
```

远程来源先在临时目录获取，只把明确选中的 `--skill` 写入规范库；本地目录也可以包含技能集合。来源中的脚本不会执行。安装会检查路径穿越、符号链接逃逸、重复路径、异常文件类型、文件数及大小。成功后在锁文件中记录来源、完整提交 SHA 与内容哈希。

日常安装采用**技能级目录链接**：Windows 使用 Junction，Unix 使用符号链接。链接创建失败会明确报告，不会静默复制一份到 Agent 目录。每个选中的 Agent 都需要明确的 `--agent`。

### 接管已有技能

当 DSH 或其他 Agent 中已有普通技能目录，可以把它纳入统一管理：

```sh
skillzentrale skill adopt example --from-agent dsh --global --dry-run
skillzentrale skill adopt example --from-agent dsh --global --yes
```

`adopt` 先计算内容哈希：

- 规范库没有同名实体时，移动到规范库；跨卷时复制并完成完整校验后才删除源。
- 规范库已有同哈希实体时，只补充受管链接。
- 同名但内容不同会停止并显示冲突，不会合并或覆盖。

未明确选择的目录和链接保持不变。已有第三方链接先作为外部内容识别，不会被自动删除或改写。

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

## 安装 DSH 插件

插件位于仓库的 `plugin/` 目录。最简单的方式是在当前 DSH 中打开 **Plugins**，选择添加本地插件/本地目录，指向该目录；也可以下载 Release 中的插件 ZIP，解压后选择解压目录。安装第三方插件会执行其 Host 代码，必须由您审查并批准。

在提供 `plugin_manager` 工具的会话中，官方安装路径是：

```text
plugin_manager(action="install_bundle", target="<绝对路径>/skillzentrale/plugin")
```

安装后检查插件标题、中文/英文描述、图标和诊断，并查看依赖版本是否兼容。插件不要求 Node.js 依赖安装或构建步骤。首次运行 CLI 前确保它已在 `PATH` 中。

### 插件能做什么

- 查询当前机器 Agent 与技能状态。
- 生成修改计划；执行修改时必须提交与计划匹配的确认信息，不能用一次确认执行不同参数。
- 通过 DSH 创建技能会话；Host 负责状态、权限与创建会话，薄 Client 模块负责命令菜单、提示和结果展示。
- 界面文案提供中文和英文并随 DSH 当前语言自动切换，未知语言回退英文。CLI 始终使用英文。
- Agent 工具不开放 `agent redirect` 和 `--purge`，它们只由用户在 CLI 中执行。
- 调用 Rust 二进制使用参数数组，不拼接 shell 命令。

### 通过 DSH 创建技能

CLI 没有创建命令；创建入口在 DSH 中。流程保留用户明确确认，不自动代替用户发消息：

1. 用户在已有会话中调用 `/skillzentrale-create`（不带参数；Create Skill 为无参数动作）。插件解析 `mattpocock/skills` 最新提交，下载并校验三个上游技能及其必要引用，然后创建一个继承当前 Workspace 与 preset 的新会话。回执返回 Session ID 与三个固定提交；**队列接受不等于创建完成，也不会自动聚焦新会话**。若需明确复用缓存，使用 `/skillzentrale-create-cached`。
2. 用户从现有 Sessions 列表打开新会话，亲自发送 `/grill-with-docs <需求>`。此时只开放 `grill-with-docs` 的用户调用面。
3. 需求访谈完成并审阅设计后，用户亲自发送 `/implement <已确认的范围>`；只有 grill 回合正常完成才开放 `implement`，取消或出错不会推进。
4. 检测到真实的 `/implement` 手势后，才开放 `writing-for-agents` 的模型调用面。Agent 用其编写技能说明并完成核对，再执行实现、校验与审查。

三个技能固定为同一次解析得到的完整提交，缓存不可变；半下载不会覆盖旧缓存。网络失败时不能把旧缓存冒充最新，必须由用户另外确认是否使用上次缓存。下载内容中的脚本不会执行，上游技能的调用权限不会被修改。

## 安全边界与已知限制

- Skillzentrale 不是技能市场，不做搜索发现、推荐、遥测或远程安全评分。
- 不扫描整盘，只检查已知路径、相关环境变量与 PATH；配置痕迹不代表程序当前可运行。
- Windows 不支持目录硬链接，因此使用 Junction；Junction 仅支持本地卷上的目录，不支持映射网络卷。Rust 的 Windows 目录符号链接也可能需要开发者模式或相应权限。
- 不自动把整个 Agent 根目录改为链接；只通过 `agent redirect` 显式执行。
- 默认卸载不删除规范实体；只有明确的 `--purge` 才删除。
- 插件创建技能依赖 GitHub 网络可用性和 DSH 当前版本的技能目录/会话接口；无法解析最新提交时不会假装成功。
- 开发和自动测试只使用隔离 fixture，不迁移真实 Agent。未实际运行的平台不会标记为人工验证。
- 创建流程的分阶段发布在与 DSH 新会话注册之间存在短暂窗口；实现必须验证同名技能的实际 winner，失败时停止而不是让用户输入一个只变成普通文本的斜杠命令。

## 故障排查

- **`skillzentrale` 未找到**：执行 `cargo install --path .` 后重新打开终端，或把 release 二进制目录加入 PATH。
- **Windows 链接创建失败**：确认目标为本地卷目录并检查权限。不要手工复制一份到 Agent 目录来掩盖错误；使用 `doctor` 检查状态后重试 `agent redirect` 或安装。
- **同名技能冲突**：先查看双方内容哈希和路径，明确选择保留项；工具不会自动合并。必要时用 `--dry-run --json` 导出计划检查。
- **文件被本地修改而拒绝更新**：保留并审阅修改后再决定，不会静默覆盖。备份和锁文件信息用于判断需要哪些操作。
- **插件没有出现**：检查 DSH 版本、bundle 安装结果、Plugins 页的诊断和本地插件目录绝对路径。
- **插件命令菜单未切换语言**：确认 DSH 当前语言设置；插件元数据由 DSH 语言资源解析，命令菜单由 Client 语言服务订阅更新。未知语言按设计回退英文。
- **技能创建显示网络或提交冲突**：查看返回的错误代码，确认 GitHub 可访问；不要绕过哈希或 TLS 检查。离线复用旧缓存必须另做明确确认。
- **自定义 Agent 路径**：用 `skillzentrale agent add my-agent --name "My Agent" --global-root .my-agent/skills --command my-agent` 添加定义；`agent remove my-agent` 在仍有受管链接时会拒绝。
- **创建会话成功但技能未开放**：读取回执中的 Session ID 与失败阶段。不要重复盲发 `/skillzentrale-create`；先检查当前会话的技能目录和诊断。

## 卸载

1. 在 DSH Plugins 中禁用并移除 Skillzentrale 插件。
2. 移除 CLI：`cargo uninstall skillzentrale`，并删除手动加入 PATH 的二进制。
3. 查看并移除受管技能链接：优先使用 `skillzentrale skill remove ... --global --yes`；只有确认实体不再需要时才单独使用 `--purge`。
4. `~/.skillzentrale/` 中的缓存和改址备份不会被自动删除，请检查后显式清理。不要删除仍被 Agent 使用的链接目标。

完整设计、术语与决策分别见 [docs/SPEC.md](docs/SPEC.md)、[GLOSSARY.md](GLOSSARY.md) 和 [docs/adr/](docs/adr/)。

## 开发与验证

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets --all-features
node scripts/validate-plugin.mjs
node --test plugin/test/client.test.js plugin/test/host.test.js plugin/test/plan.test.js plugin/test/state.test.js plugin/test/upstream.test.js
```

CI 在 Windows、Ubuntu、macOS 上运行这些检查。Release 工作在版本标签 `v*` 或手动触发时构建六个目标并附加插件 ZIP 与 `SHA256SUMS`。测试边界见 [docs/SEAMS.md](docs/SEAMS.md)。
