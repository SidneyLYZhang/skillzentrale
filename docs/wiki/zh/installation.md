# 安装命令行工具

## 从 Release 下载

不需要安装 Rust，也不要从源码构建。打开 [v0.3.0 Release](https://github.com/SidneyLYZhang/skillzentrale/releases/tag/v0.3.0)，按系统选择：

| 系统/架构 | 归档 |
| --- | --- |
| Windows x64 | `skillzentrale-x86_64-pc-windows-msvc.tar.gz` |
| Windows ARM64 | `skillzentrale-aarch64-pc-windows-msvc.tar.gz` |
| Linux x64 | `skillzentrale-x86_64-unknown-linux-gnu.tar.gz` |
| Linux ARM64 | `skillzentrale-aarch64-unknown-linux-gnu.tar.gz` |
| macOS Intel | `skillzentrale-x86_64-apple-darwin.tar.gz` |
| macOS Apple Silicon | `skillzentrale-aarch64-apple-darwin.tar.gz` |

同时下载 `SHA256SUMS`。Linux 可用 `sha256sum -c SHA256SUMS --ignore-missing`；macOS 用 `shasum -a 256 -c SHA256SUMS`；Windows PowerShell 在下载目录运行 `Get-FileHash .\skillzentrale-x86_64-pc-windows-msvc.tar.gz -Algorithm SHA256`，与清单对应值比较。校验不一致时不要执行。

## 解压并加入 PATH

```powershell
mkdir "$HOME\.local\bin" -Force
tar -xzf .\skillzentrale-x86_64-pc-windows-msvc.tar.gz
Copy-Item .\skillzentrale-x86_64-pc-windows-msvc\skillzentrale.exe "$HOME\.local\bin\skillzentrale.exe"
```

确认 `%USERPROFILE%\.local\bin` 已在用户 PATH 中，重新打开终端。Unix 解压后执行 `install -m 755 skillzentrale-<target>/skillzentrale ~/.local/bin/skillzentrale`（macOS 可直接用 `install`；没有该命令时 `cp` 后 `chmod +x`），并确认 `~/.local/bin` 在 PATH 中。

## 验证、升级与卸载

运行 `skillzentrale --version`，应显示 `skillzentrale 0.3.0`；再运行 `skillzentrale --help` 与 `skillzentrale agent scan`。查询不会修改 Agent 目录。

升级时从较新的 Release 下载对应归档、校验后覆盖旧文件并重新打开终端。卸载只需删除 `~/.local/bin/skillzentrale`（Windows 删除 `skillzentrale.exe`）。技能实体与 `~/.skillzentrale` 状态不会由删除二进制自动清除，按需单独清理。
