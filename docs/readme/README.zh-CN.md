<p align="center"><a href="../../README.md">Castellano</a> · <a href="README.en.md">English</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.it.md">Italiano</a> · <b>简体中文</b> · <a href="README.ja.md">日本語</a></p>

<p align="center"><img src="../logo.png" width="128" alt="ReFile"></p>

<h1 align="center">ReFile</h1>

<p align="center"><b>帮你整理文件夹，也能把一切恢复原样的文件管理器。</b><br>标签页、双窗格、像文件夹一样打开压缩包，按 <kbd>空格</kbd> 即可预览。<br>适用于 Windows 11，使用 Rust 编写。</p>

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>8×</h3>复制 10,000 个小文件的速度提升<br><sub>1.37 秒；文件资源管理器：11.3 秒</sub></td>
    <td align="center" width="25%"><h3>1.3 秒</h3>即可把下载的文件归入对应文件夹<br><sub>从浏览器下载完成算起</sub></td>
    <td align="center" width="25%"><h3>9 MB</h3>内存占用，无窗口常驻时钟旁<br><sub>同时监视你的文件夹</sub></td>
    <td align="center" width="25%"><h3>0</h3>个文件会在未经你允许时被删除<br><sub>隔离区、回收站与撤销</sub></td>
  </tr>
</table>

![打开“下载”文件夹的界面](../explorer.png)

- **按你的规则整理。** 每个文件夹都有自己的规则，新文件可以一到达就自动归位。
- **一切都能撤销。** 每次整理都会留下还原点，ReFile 绝不会擅自删除或覆盖你的文件。
- **小文件很多时，复制速度最高可达 Windows 的 8 倍。**
- **文件始终留在你的电脑上。** 无需账号，没有云端，没有遥测。只在检查 GitHub 上的新版本时使用网络，而且可以关闭。

> **首个版本。** 软件刚刚发布：如果有什么不符合预期，请提交 [issue](https://github.com/DannyGT97/ReFile/issues)。

程序界面目前只有英语和西班牙语，暂无中文。

## 下载

请从 [Releases](https://github.com/DannyGT97/ReFile/releases/latest) 下载，适用于 64 位 Windows 11：

| 文件 | 适合谁 |
|---|---|
| `ReFile-installer.exe` | 推荐。安装程序：仅为当前用户安装，无需管理员权限 |
| `ReFile-portable.exe` | 单个文件，无需安装即可运行。它不能随 Windows 启动，也不能打开 Windows 的文件夹；如有需要，请使用安装程序 |

两者的更新方式相同，设置、规则和还原点都保存在 `%LOCALAPPDATA%\ReFile-datos`。卸载 ReFile 不会删除该文件夹，因为隔离区里可能有你的文件。

程序没有使用付费证书签名，因此首次运行时 Windows 可能会提示发布者未知。

## 与文件资源管理器对比

### 复制速度

| 复制内容 | 文件资源管理器 | robocopy（8 线程） | ReFile | 相比文件资源管理器 |
|---|---:|---:|---:|---:|
| 10,000 个 4 KB 文件 | 11.3 秒 | 3.6 秒 | **1.37 秒** | 8.2 倍 |
| 一个 4.3 GB 文件 | 2.11 秒 | 1.56 秒 | **1.44 秒** | 1.5 倍 |

测试环境为 Intel i5-13500，从一块 NVMe 硬盘复制到另一块。文件资源管理器一栏使用的是会显示相同进度窗口的 Windows 复制功能。以上结果来自单台电脑：在机械硬盘或 U 盘上，差距可能小得多。打开文件夹、搜索、删除和解压的速度未作比较。

### 功能

| | 文件资源管理器 | ReFile |
|---|:---:|:---:|
| 标签页、撤销、回收站、缩略图 | 有 | 有 |
| 同一标签页内双窗格 | 无 | 有 |
| 按规则整理文件夹 | 无 | 有 |
| 自动归类下载的文件 | 无 | 有 |
| 恢复到整理之前 | 无 | 有 |
| 先做校验备份再格式化磁盘 | 否 | 是 |
| 空间占用图 | 无 | 有 |
| 查找重复文件 | 无 | 有 |
| 在列表中显示文件夹大小 | 无 | 有，按需计算 |
| 批量重命名并预览 | 无 | 有 |
| 在 ZIP 内添加、删除和重命名 | 有 | 有，且可撤销 |
| 在 7z 内进行同样操作 | 无 | 有 |
| 网络文件夹、OneDrive 和手机 | 有 | 无专门集成 |
| 把文件拖到其他程序 | 有 | 有 |
| 打开 Windows 文件夹和 Win+E | 有 | 有，需手动开启 |
| 列表视图和分栏视图 | 有 | 暂无 |

## 它能做什么

![整理文件夹的方案](../proposal.png)

- **整理文件夹。** 先给出方案：哪些文件移动、移到哪里、哪些保留。在你确认之前，什么都不会改动。
- **每个文件夹独立的规则**，可按扩展名、名称中的文字、存放时间或大小设置，目标可以写成 `Pictures/{year}`。
- **自动整理。** 下载完成约一秒后即归位。如果你没有在看 ReFile，Windows 通知会告诉你，并附带撤销按钮。
- **在每个文件夹的规则里恢复原状。** 按一个按钮即可回到整理之前，或只回到上一次整理之前。移动之前还可以先在另一块硬盘上做一份经过校验的备份。
- **不碰项目和程序。** 例如，含有 `.git`、`package.json` 或 `.dll` 文件的文件夹绝不会被拆散。
- **文件管理器**：标签页、双窗格、空格键预览、子文件夹搜索和批量重命名。
- **名称冲突：** 保留两者、替换或跳过。被替换的文件会进入回收站。
- **回收站**直接在 ReFile 中查看、还原、永久删除或清空。
- **像文件夹一样使用压缩包：** ZIP、7z、RAR 和 TAR。ZIP 和 7z 无需解压即可修改。
- **磁盘占用**彩色图，以及重复文件查找。
- **更新**来自本仓库的 Releases，只有带作者签名的才会被接受。
- **代替文件资源管理器**（可选）：文件夹、Win+E、回收站和“此电脑”都在 ReFile 中打开。默认关闭，仅限安装版；关闭选项或卸载后即恢复原状。为了能立即打开，ReFile 会保留一个备用窗口，内存占用约为 70 MB，而不是 9 MB。

![文件夹的规则，带自动整理开关和恢复原状的按钮](../rules.png)

![带缩略图的网格和详细信息面板](../grid.png)

![显示各文件夹占用空间的彩色图](../disk-usage.png)

## 格式化磁盘

- **格式化磁盘**：内置或外接，支持 NTFS、exFAT 和 FAT32。必须输入磁盘名称，而且永远无法选择 Windows 所在的磁盘。
- **格式化前备份整个磁盘**：保存到另一个磁盘并逐个文件校验。只要有一个文件失败，就不会格式化。可以从 Restore points 恢复。
- **格式化无法撤销。** 它会清空整个磁盘，且不经过回收站。如有疑虑，请先备份。

<table>
  <tr><td width="50%"><img src="../format.png" alt="格式化磁盘"><br><sub>格式化磁盘</sub></td><td width="50%"><img src="../restore-points.png" alt="Restore points 中的磁盘备份"><br><sub>Restore points 中的磁盘备份</sub></td></tr>
</table>

## 外观与更新通道

- **半透明窗口**：透明度可以自行调节，也可以关闭。
- **两个更新通道**，位于 Settings › Updates。稳定通道只提供经过充分测试的版本；实验通道更早提供尚未完成的新功能，可能会出错。这些版本在 [Releases](https://github.com/DannyGT97/ReFile/releases) 中标有“Pre-release”。

<table>
  <tr><td width="50%"><img src="../appearance.png" alt="Appearance 中的透明度和主题"><br><sub>Appearance 中的透明度和主题</sub></td><td width="50%"><img src="../updates.png" alt="Updates 中的更新通道"><br><sub>Updates 中的更新通道</sub></td></tr>
</table>

## 限制

- 只整理本地 **NTFS** 硬盘上的文件夹，因为还原功能依赖它。在其他磁盘上可作为普通文件管理器使用。
- 拒绝整理 Windows 文件夹、程序文件夹以及你的用户文件夹根目录。
- `{year}` 和 `{month}` 取自修改日期，而不是照片的拍摄日期。
- 还原点不是备份：如果硬盘损坏，而你事先没有在另一块硬盘上做副本，就无法恢复。

## 安全

- 压缩包无法写到自己的文件夹之外，不能夹带链接，也不能占用超过其声明的空间。
- 解压出的文件，以及从下载的 ISO 中复制的文件，都会保留“来自互联网”的标记，Windows 会据此在打开前发出警告。
- ReFile 只通过完整路径加载 Windows 的库和程序，即使它所在的文件夹里有同名文件。
- 如果显示快捷方式的图标需要连接另一台电脑，就不会显示该图标。
- 只接受带有作者签名的更新。

如果你发现安全问题，请提交一个 [issue](https://github.com/DannyGT97/ReFile/issues)，只说明发现了问题，不要写细节，我会告诉你如何私下提供。

## 遇到问题时

ReFile 的错误日志只保存在你的电脑上。可在 Settings › About › “Open log” 中打开。其中可能包含你的文件名：附加到 [issue](https://github.com/DannyGT97/ReFile/issues) 之前请先检查。

如果 Windows 无法再打开文件夹（例如 ReFile 正在代替文件资源管理器时被杀毒软件删除），可用以下 PowerShell 命令恢复：

```powershell
Remove-Item -Recurse -ErrorAction SilentlyContinue "HKCU:\Software\Classes\Folder\shell\open", "HKCU:\Software\Classes\Folder\shell\explore", "HKCU:\Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow", "HKCU:\Software\Classes\CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\shell\open", "HKCU:\Software\Classes\CLSID\{20D04FE0-3AEA-1069-A2D8-08002B30309D}\shell\open"
```

## 编译

需要 Windows 11、[Rust](https://rustup.rs) 和 Visual Studio 的 C++ 工具。

```powershell
cargo build --release -p refile --features tauri/custom-protocol
```

生成的程序位于 `target\release\refile.exe`。编译会占用数 GB 空间；`.\limpiar.ps1` 会删除除程序以外的所有内容。运行测试：

```powershell
cargo test --workspace
```

代码和注释使用西班牙语。界面灵感来自 [RustyFiles](https://github.com/gelenmedya/rustyfiles)。ReFile 是一个独立的项目。

## 许可证

© 2026 [DannyGT97](https://github.com/DannyGT97). ReFile 是自由软件，采用 [GPL v3](../../LICENSE) 以及 [NOTICE](../../NOTICE) 中的附加条款。

你可以使用、修改和分享它。如果你分发 ReFile 或基于它的作品，必须以相同的许可证公开代码；如有修改，须注明是修改版；并在代码和程序显示的法律声明中保留以下说明：

> Based on ReFile by DannyGT97 (https://github.com/DannyGT97/ReFile)
