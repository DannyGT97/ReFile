<p align="center"><a href="../../README.md">Castellano</a> · <b>English</b> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.it.md">Italiano</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ja.md">日本語</a></p>

<p align="center"><img src="../logo.png" width="128" alt="ReFile"></p>

<h1 align="center">ReFile</h1>

<p align="center"><b>An explorer that tidies your folders and knows how to put everything back.</b><br>Tabs, two panes, archives that open like folders and a preview on <kbd>Space</kbd>.<br>For Windows 11, written in Rust.</p>

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>8×</h3>faster copying of 10,000 small files<br><sub>1.37 s; File Explorer: 11.3 s</sub></td>
    <td align="center" width="25%"><h3>1.3 s</h3>to file a download in its folder<br><sub>after the browser finishes</sub></td>
    <td align="center" width="25%"><h3>9 MB</h3>of memory next to the clock, with no window<br><sub>while it watches your folders</sub></td>
    <td align="center" width="25%"><h3>0</h3>files deleted without you asking<br><sub>quarantine, Recycle Bin and undo</sub></td>
  </tr>
</table>

![The explorer with the Downloads folder open](../explorer.png)

- **Tidies by your rules.** Each folder has its own, and new files can be filed as they arrive.
- **Everything can be undone.** Every clean-up leaves a restore point, and ReFile never deletes or overwrites your files on its own.
- **Copies up to 8 times faster than Windows** when there are many small files.
- **Your files stay on your PC.** No accounts, no cloud, no telemetry. It only uses the Internet to check GitHub for new versions, and you can turn that off.

> **First version.** It is new: if something does not work as expected, please open an [issue](https://github.com/DannyGT97/ReFile/issues).

ReFile is in English unless your Windows is in Spanish, and you can change it in Settings › Appearance.

## Download

From [Releases](https://github.com/DannyGT97/ReFile/releases/latest), for 64-bit Windows 11:

| File | Who it is for |
|---|---|
| `ReFile-installer.exe` | Recommended. The installer: only for your user, no administrator rights needed |
| `ReFile-portable.exe` | A single file that runs without installing. It cannot start with Windows or open its folders: use the installer for that |

Both update the same way and keep settings, rules and restore points in `%LOCALAPPDATA%\ReFile-datos`. Uninstalling ReFile does not delete that folder, because your files may be in its quarantine.

The program is not signed with a paid certificate, so Windows may warn about an unknown publisher the first time.

## Compared with File Explorer

### Copy speed

| Copy | File Explorer | robocopy (8 threads) | ReFile | Against File Explorer |
|---|---:|---:|---:|---:|
| 10,000 files of 4 KB | 11.3 s | 3.6 s | **1.37 s** | 8.2 times faster |
| One 4.3 GB file | 2.11 s | 1.56 s | **1.44 s** | 1.5 times faster |

Measured on an Intel i5-13500, from one NVMe drive to another. For File Explorer, the Windows copy function that shows its same progress window was used. These are results from a single computer: on a hard disk or a USB stick the difference may be much smaller. Opening folders, searching, deleting and extracting have not been compared.

### Features

| | File Explorer | ReFile |
|---|:---:|:---:|
| Tabs, undo, Recycle Bin, thumbnails | Yes | Yes |
| Two panes in the same tab | No | Yes |
| Tidy a folder with rules | No | Yes |
| File downloads automatically | No | Yes |
| Go back to before a clean-up | No | Yes |
| Format a drive with a checked backup first | No | Yes |
| Map of what uses space | No | Yes |
| Find duplicate files | No | Yes |
| Folder sizes in the list | No | Yes, on request |
| Rename many files with a preview | No | Yes |
| Add, remove and rename inside a ZIP | Yes | Yes, and it can be undone |
| The same inside a 7z | No | Yes |
| Network folders, OneDrive and phones | Yes | No integration of its own |
| Drag files to other programs | Yes | Yes |
| Open Windows folders and Win+E | Yes | Yes, if you turn it on |
| List and column views | Yes | Not yet |

## What it does

![Proposal for tidying a folder](../proposal.png)

- **Tidy folders.** You see a proposal first: what moves, where to, and what stays. Nothing is touched until you accept.
- **Rules per folder**, by extension, text in the name, age or size, with destinations such as `Pictures/{year}`.
- **Automatic tidying.** A finished download is filed about a second later. If you are not looking at ReFile, a Windows notification tells you, with a button to undo.
- **Go back from the rules of each folder.** One button puts it back as it was before it was ever tidied, or only before the last time. An optional verified backup on another drive can be made before anything moves.
- **Projects and programs are left alone.** A folder with `.git`, `package.json` or `.dll` files, for example, is never taken apart.
- **Explorer** with tabs, two panes, preview with the space bar, search in subfolders and batch rename.
- **Name conflicts:** keep both, replace or skip. Whatever is replaced goes to the Recycle Bin.
- **Recycle Bin** inside ReFile: see it, restore, delete permanently or empty it.
- **Archives as folders:** ZIP, 7z, RAR and TAR. ZIP and 7z can be changed without extracting them.
- **Disk usage** as a colored map, and duplicate files.
- **Updates** from this repository's releases, accepted only if they carry the author's signature.
- **Instead of File Explorer**, if you want: folders, Win+E, the Recycle Bin and This PC open in ReFile. It is off by default, only for the installed version, and is undone when you turn it off or uninstall. To open them at once, ReFile keeps a window ready, which takes about 70 MB instead of 9.

![Rules of a folder, with Auto tidy and the button that puts it back as it was](../rules.png)

![Grid with thumbnails and the details panel](../grid.png)

![Colored map of what each folder uses](../disk-usage.png)

## Format a drive

- **Format drives**, internal or external, as NTFS, exFAT or FAT32. You have to type the name of the drive, and the Windows drive can never be chosen.
- **Back up the whole drive first** to another one, checked file by file. If one fails, nothing is formatted. Bring it back from Restore points.
- **Formatting cannot be undone.** It erases the whole drive and skips the Recycle Bin. Make the backup if in doubt.

<table>
  <tr><td width="50%"><img src="../format.png" alt="Format a drive"><br><sub>Format a drive</sub></td><td width="50%"><img src="../restore-points.png" alt="Drive backups in Restore points"><br><sub>Drive backups in Restore points</sub></td></tr>
</table>

## Appearance and channels

- **See-through window**, with as much transparency as you like, or none.
- **Two update channels**, in Settings › Updates. Stable only brings fully tested versions. Experimental brings new things earlier, unfinished: they may fail. Those versions are in [Releases](https://github.com/DannyGT97/ReFile/releases), marked "Pre-release".

<table>
  <tr><td width="50%"><img src="../appearance.png" alt="Transparency and theme in Appearance"><br><sub>Transparency and theme in Appearance</sub></td><td width="50%"><img src="../updates.png" alt="Channels in Updates"><br><sub>Channels in Updates</sub></td></tr>
</table>

## Limits

- It only tidies folders on local **NTFS** drives, because going back depends on it. Elsewhere it works as an explorer.
- It refuses to tidy Windows folders, program folders and the root of your user folder.
- `{year}` and `{month}` come from the date modified, not the date a photo was taken.
- A restore point is not a backup: if the drive fails and you did not make the previous copy on another one, there is nothing to recover from.

## Security

- An archive cannot write outside its folder, sneak in links or take more space than it declares.
- Extracted files, and files copied from a downloaded ISO, keep the "downloaded from the Internet" mark that makes Windows warn before opening them.
- ReFile only loads Windows libraries and programs by their full path, even if its folder has others with the same name.
- A shortcut's icon is not drawn if showing it means contacting another computer.
- Updates are only accepted with the author's signature.

If you find a security problem, open an [issue](https://github.com/DannyGT97/ReFile/issues) saying only that you found one, without details, and I will tell you how to report it privately.

## If something goes wrong

ReFile keeps an error log on your PC only. Open it in Settings › About › "Open log". It may contain names of your files: check it before attaching it to an [issue](https://github.com/DannyGT97/ReFile/issues).

If Windows ever stops opening folders, for example because an antivirus deleted ReFile while it was replacing File Explorer, this PowerShell command gives them back:

```powershell
Remove-Item -Recurse -ErrorAction SilentlyContinue "HKCU:\Software\Classes\Folder\shell\open", "HKCU:\Software\Classes\Folder\shell\explore", "HKCU:\Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow", "HKCU:\Software\Classes\CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\shell\open", "HKCU:\Software\Classes\CLSID\{20D04FE0-3AEA-1069-A2D8-08002B30309D}\shell\open"
```

## Build

You need Windows 11, [Rust](https://rustup.rs) and the Visual Studio C++ tools.

```powershell
cargo build --release -p refile --features tauri/custom-protocol
```

The program ends up in `target\release\refile.exe`. Building takes several GB; `.\limpiar.ps1` deletes everything except the program. To run the tests:

```powershell
cargo test --workspace
```

The code and its comments are in Spanish. The interface is inspired by [RustyFiles](https://github.com/gelenmedya/rustyfiles). ReFile is a separate project.

## License

© 2026 [DannyGT97](https://github.com/DannyGT97). ReFile is free software under the [GPL v3](../../LICENSE) and the additional terms in [NOTICE](../../NOTICE).

You may use, modify and share it. If you share ReFile or something based on it, you must publish the code under the same license, say that it is a modified version if you changed it, and keep this notice in the code and in the legal notices the program shows:

> Based on ReFile by DannyGT97 (https://github.com/DannyGT97/ReFile)
