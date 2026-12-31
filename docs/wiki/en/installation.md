# Install the command-line tool

## Download a Release

Rust is not required and there is no source-build installation procedure. Open the [v0.3.2 Release](https://github.com/SidneyLYZhang/skillzentrale/releases/tag/v0.3.2) and select the archive for your operating system and architecture:

| Platform | Archive |
| --- | --- |
| Windows x64 / ARM64 | `skillzentrale-x86_64-pc-windows-msvc.tar.gz` / `skillzentrale-aarch64-pc-windows-msvc.tar.gz` |
| Linux x64 / ARM64 | `skillzentrale-x86_64-unknown-linux-gnu.tar.gz` / `skillzentrale-aarch64-unknown-linux-gnu.tar.gz` |
| macOS Intel / Apple Silicon | `skillzentrale-x86_64-apple-darwin.tar.gz` / `skillzentrale-aarch64-apple-darwin.tar.gz` |

Download `SHA256SUMS` too. On Linux run `sha256sum -c SHA256SUMS --ignore-missing`; on macOS use `shasum -a 256 -c SHA256SUMS`; on Windows run `Get-FileHash .\skillzentrale-x86_64-pc-windows-msvc.tar.gz -Algorithm SHA256` and compare with the matching line. Do not run an archive whose digest differs.

## Extract and add to PATH

```powershell
mkdir "$HOME\.local\bin" -Force
tar -xzf .\skillzentrale-x86_64-pc-windows-msvc.tar.gz
Copy-Item .\skillzentrale-x86_64-pc-windows-msvc\skillzentrale.exe "$HOME\.local\bin\skillzentrale.exe"
```

Ensure `%USERPROFILE%\.local\bin` is on your user PATH, then open a new terminal. On Unix run `install -m 755 skillzentrale-<target>/skillzentrale ~/.local/bin/skillzentrale` (or `cp` then `chmod +x`) and ensure `~/.local/bin` is on PATH.

## Verify, upgrade and uninstall

`skillzentrale --version` must print `skillzentrale 0.3.2`. Run `skillzentrale --help` and the read-only `skillzentrale agent scan`. To upgrade, download and verify the newer Release archive, replace the binary and open a new terminal. To uninstall the program, remove `~/.local/bin/skillzentrale` (or `skillzentrale.exe`). Removing the binary does not delete shared skills, links or `~/.skillzentrale`; clean those separately with care.
