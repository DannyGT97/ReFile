# Changelog

## 0.3.2

- The portable ReFile says it is the portable one, hides the options that only work installed, and offers to switch to the installed ReFile if there is one.
- The portable ReFile no longer starts with Windows: nothing in Windows should depend on a file that can be moved or deleted. If you had it turned on, you can still turn it off.
- The installed one takes back "Open with ReFile" in the right-click menu.

## 0.3.1

- Folders left empty by a clean-up are removed. Undoing the clean-up brings them back.
- Opening the installed ReFile while the portable one is running now switches to the installed one. Settings also says where the portable one was opened from.
- When there is nothing to move, ReFile says so and offers to look inside subfolders, which is what you need after changing a rule.

## 0.3.0

- Format a drive, internal or external, as NTFS, exFAT or FAT32. ReFile asks you to type the name of the drive, never offers the Windows drive, and checks again that it is the same one right before starting. It also warns you if something is using the drive.
- Before formatting, ReFile can back up the whole drive to another one and check it file by file. If a single file fails, nothing is formatted. Bring it back from Restore points, where only these backups are kept now.
- Undoing what was tidied in a folder is now in its Rules: one button puts the whole folder back as it was, or only the last time.
- Two update channels in Settings, Updates: Stable, and Experimental for those who want the latest before it is finished.
- Drives show up in ReFile as soon as you plug them in, and go away when you unplug them.
- If you click another place while one is still loading, ReFile stays where you clicked last.
- In English, backups are kept in a folder with an English name, `ReFile-backups`. The ones you already have still work.
- The window lets you see what is behind it. Choose how much, or none, in Settings, Appearance.
- A closer look at the details: glass-like tabs and selection, sort and view lists in the toolbar, and pages that use the full width of the window.

## 0.2.1

- Opening a folder with ReFile fully closed no longer adds an extra Home tab.

## 0.2.0

- ReFile can open your folders, Win+E, the Recycle Bin and This PC instead of File Explorer. Off by default, only in the installed version, and undone when you turn it off or uninstall.
- Opens faster: the folder you asked for comes first, tabs from last time load when you click them, and with ReFile in place of File Explorer a window is kept ready.
- Buttons and notices no longer overlap, also in small windows.
- Big folders show up faster, and icons no longer make you wait.
- The window no longer shows up see-through while it loads.
- "Open with ReFile" in File Explorer's right-click menu, optional.
- "Show in folder" from browsers and other apps opens ReFile with the file selected.
- ReFile accepts a folder on the command line and opens it in a tab.
- Undo also brings files back from the Recycle Bin when a folder is reached through its old short name.
- Disk usage opens at once with the last measurement and updates in the background. It also keeps up while other programs are writing to the disk.

## 0.1.0

First version.

- Tidies your folders with rules, by hand or on its own, and everything can be put back.
- Explorer with tabs, two panes, preview and search in subfolders.
- Very fast copying, with keep, replace or skip when a name already exists.
- ZIP and 7z open and change like folders; RAR and TAR can be opened and extracted.
- Disk usage as a colored map, duplicate files and Recycle Bin.
- In Spanish and English, with light and dark themes.
