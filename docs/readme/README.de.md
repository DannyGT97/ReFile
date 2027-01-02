<p align="center"><a href="../../README.md">Castellano</a> · <a href="README.en.md">English</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.fr.md">Français</a> · <b>Deutsch</b> · <a href="README.it.md">Italiano</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ja.md">日本語</a></p>

<p align="center"><img src="../logo.png" width="128" alt="ReFile"></p>

<h1 align="center">ReFile</h1>

<p align="center"><b>Ein Explorer, der deine Ordner aufräumt und alles wieder zurückstellen kann.</b><br>Tabs, zwei Bereiche, Archive, die sich wie Ordner öffnen, und Vorschau mit der <kbd>Leertaste</kbd>.<br>Für Windows 11, geschrieben in Rust.</p>

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>8×</h3>schneller beim Kopieren von 10.000 kleinen Dateien<br><sub>1,37 s; Datei-Explorer: 11,3 s</sub></td>
    <td align="center" width="25%"><h3>1,3 s</h3>bis ein Download in seinem Ordner liegt<br><sub>nachdem der Browser fertig ist</sub></td>
    <td align="center" width="25%"><h3>9 MB</h3>Speicher neben der Uhr, ohne Fenster<br><sub>während deine Ordner überwacht werden</sub></td>
    <td align="center" width="25%"><h3>0</h3>Dateien ohne deinen Auftrag gelöscht<br><sub>Quarantäne, Papierkorb und Rückgängig</sub></td>
  </tr>
</table>

![Der Explorer mit dem geöffneten Download-Ordner](../explorer.png)

- **Räumt nach deinen Regeln auf.** Jeder Ordner hat eigene, und neue Dateien können gleich beim Eintreffen einsortiert werden.
- **Alles lässt sich rückgängig machen.** Jedes Aufräumen hinterlässt einen Wiederherstellungspunkt, und ReFile löscht oder überschreibt deine Dateien nie von sich aus.
- **Kopiert bis zu 8-mal schneller als Windows**, wenn es viele kleine Dateien sind.
- **Deine Dateien bleiben auf deinem PC.** Kein Konto, keine Cloud, keine Telemetrie. Das Internet wird nur genutzt, um auf GitHub nach neuen Versionen zu suchen, und das lässt sich abschalten.

> **Erste Version.** Sie ist neu: Wenn etwas nicht wie erwartet funktioniert, eröffne bitte ein [Issue](https://github.com/DannyGT97/ReFile/issues).

Das Programm gibt es auf Englisch und Spanisch, noch nicht auf Deutsch.

## Herunterladen

Unter [Releases](https://github.com/DannyGT97/ReFile/releases/latest), für Windows 11 mit 64 Bit:

| Datei | Für wen |
|---|---|
| `ReFile-installer.exe` | Empfohlen. Das Installationsprogramm: nur für dein Benutzerkonto, ohne Administratorrechte |
| `ReFile-portable.exe` | Eine einzelne Datei, die ohne Installation läuft. Sie kann nicht mit Windows starten oder dessen Ordner öffnen: Dafür gibt es das Installationsprogramm |

Beide aktualisieren sich gleich und speichern Einstellungen, Regeln und Wiederherstellungspunkte in `%LOCALAPPDATA%\ReFile-datos`. Beim Deinstallieren bleibt dieser Ordner erhalten, weil in der Quarantäne Dateien von dir liegen können.

Das Programm ist nicht mit einem kostenpflichtigen Zertifikat signiert, deshalb kann Windows beim ersten Mal vor einem unbekannten Herausgeber warnen.

## Vergleich mit dem Datei-Explorer

### Kopiergeschwindigkeit

| Kopie | Datei-Explorer | robocopy (8 Threads) | ReFile | Gegenüber dem Datei-Explorer |
|---|---:|---:|---:|---:|
| 10.000 Dateien mit 4 KB | 11,3 s | 3,6 s | **1,37 s** | 8,2-mal schneller |
| Eine Datei mit 4,3 GB | 2,11 s | 1,56 s | **1,44 s** | 1,5-mal schneller |

Gemessen auf einem Intel i5-13500, von einem NVMe-Laufwerk auf ein anderes. Für den Datei-Explorer wurde die Windows-Kopierfunktion mit demselben Fortschrittsfenster verwendet. Die Ergebnisse stammen von einem einzigen Computer: Auf einer Festplatte oder einem USB-Stick kann der Unterschied viel kleiner sein. Das Öffnen von Ordnern, Suchen, Löschen und Entpacken wurde nicht verglichen.

### Funktionen

| | Datei-Explorer | ReFile |
|---|:---:|:---:|
| Tabs, Rückgängig, Papierkorb, Miniaturansichten | Ja | Ja |
| Zwei Bereiche im selben Tab | Nein | Ja |
| Ordner nach Regeln aufräumen | Nein | Ja |
| Downloads automatisch einsortieren | Nein | Ja |
| Zurück zum Stand vor dem Aufräumen | Nein | Ja |
| Laufwerk formatieren, mit geprüfter Sicherung vorab | Nein | Ja |
| Karte der Speicherbelegung | Nein | Ja |
| Doppelte Dateien finden | Nein | Ja |
| Ordnergrößen in der Liste | Nein | Ja, auf Wunsch |
| Viele Dateien mit Vorschau umbenennen | Nein | Ja |
| In einem ZIP hinzufügen, entfernen und umbenennen | Ja | Ja, auch rückgängig |
| Dasselbe in einem 7z | Nein | Ja |
| Netzwerkordner, OneDrive und Handys | Ja | Keine eigene Integration |
| Dateien in andere Programme ziehen | Ja | Ja |
| Windows-Ordner und Win+E öffnen | Ja | Ja, wenn du es einschaltest |
| Listen- und Spaltenansicht | Ja | Noch nicht |

## Was es kann

![Vorschlag zum Aufräumen eines Ordners](../proposal.png)

- **Ordner aufräumen.** Zuerst siehst du einen Vorschlag: was wohin kommt und was bleibt. Nichts wird angefasst, bis du zustimmst.
- **Regeln pro Ordner**, nach Endung, Text im Namen, Alter oder Größe, mit Zielen wie `Pictures/{year}`.
- **Automatisches Aufräumen.** Ein fertiger Download wird etwa eine Sekunde später einsortiert. Wenn du ReFile gerade nicht vor dir hast, meldet es eine Windows-Benachrichtigung mit Knopf zum Rückgängigmachen.
- **Zurück über die Regeln jedes Ordners.** Eine Schaltfläche stellt den Zustand vor dem ersten Aufräumen wieder her oder nur den vor dem letzten. Auf Wunsch entsteht vor dem Verschieben eine geprüfte Sicherung auf einem anderen Laufwerk.
- **Projekte und Programme bleiben unberührt.** Ein Ordner mit `.git`, `package.json` oder `.dll`-Dateien wird zum Beispiel nie zerlegt.
- **Explorer** mit Tabs, zwei Bereichen, Vorschau mit der Leertaste, Suche in Unterordnern und Umbenennen im Stapel.
- **Namenskonflikte:** beide behalten, ersetzen oder überspringen. Ersetztes landet im Papierkorb.
- **Papierkorb** in ReFile: ansehen, wiederherstellen, endgültig löschen oder leeren.
- **Archive wie Ordner:** ZIP, 7z, RAR und TAR. ZIP und 7z lassen sich ohne Entpacken ändern.
- **Speicherbelegung** als farbige Karte und doppelte Dateien.
- **Updates** aus den Releases dieses Repositorys, nur mit der Signatur des Autors.
- **Anstelle des Datei-Explorers**, wenn du möchtest: Ordner, Win+E, Papierkorb und Dieser PC öffnen sich in ReFile. Standardmäßig aus, nur in der installierten Version, und beim Ausschalten oder Deinstallieren rückgängig gemacht. Damit sie sofort aufgehen, hält ReFile ein Fenster bereit, das etwa 70 MB statt 9 MB belegt.

![Regeln eines Ordners mit automatischem Aufräumen und der Schaltfläche, die ihn zurücksetzt](../rules.png)

![Raster mit Miniaturen und Detailbereich](../grid.png)

![Farbige Karte mit dem Platzbedarf jedes Ordners](../disk-usage.png)

## Ein Laufwerk formatieren

- **Laufwerke formatieren**, intern oder extern, mit NTFS, exFAT oder FAT32. Der Name des Laufwerks muss eingetippt werden, und das Windows-Laufwerk lässt sich nie auswählen.
- **Vorher das ganze Laufwerk sichern**, auf ein anderes und Datei für Datei geprüft. Schlägt eine fehl, wird nichts formatiert. Zurückholen lässt es sich unter Restore points.
- **Formatieren lässt sich nicht rückgängig machen.** Es löscht das ganze Laufwerk am Papierkorb vorbei. Im Zweifel vorher sichern.

<table>
  <tr><td width="50%"><img src="../format.png" alt="Ein Laufwerk formatieren"><br><sub>Ein Laufwerk formatieren</sub></td><td width="50%"><img src="../restore-points.png" alt="Laufwerkskopien unter Restore points"><br><sub>Laufwerkskopien unter Restore points</sub></td></tr>
</table>

## Aussehen und Kanäle

- **Durchscheinendes Fenster**, so transparent, wie du willst, oder gar nicht.
- **Zwei Update-Kanäle** unter Settings › Updates. Der stabile bringt nur vollständig getestete Versionen. Der experimentelle bringt Neues früher und unfertig: Es kann Fehler geben. Diese Versionen stehen unter [Releases](https://github.com/DannyGT97/ReFile/releases) mit dem Hinweis „Pre-release“.

<table>
  <tr><td width="50%"><img src="../appearance.png" alt="Transparenz und Design unter Appearance"><br><sub>Transparenz und Design unter Appearance</sub></td><td width="50%"><img src="../updates.png" alt="Kanäle unter Updates"><br><sub>Kanäle unter Updates</sub></td></tr>
</table>

## Grenzen

- Es räumt nur Ordner auf lokalen **NTFS**-Laufwerken auf, weil das Zurücksetzen davon abhängt. Sonst funktioniert es als Explorer.
- Es weigert sich, Windows-Ordner, Programmordner und das Stammverzeichnis deines Benutzerordners aufzuräumen.
- `{year}` und `{month}` stammen vom Änderungsdatum, nicht vom Aufnahmedatum eines Fotos.
- Ein Wiederherstellungspunkt ist keine Sicherung: Fällt das Laufwerk aus und es gibt keine vorherige Kopie auf einem anderen, lässt sich nichts zurückholen.

## Sicherheit

- Ein Archiv kann nicht außerhalb seines Ordners schreiben, keine Verknüpfungen einschmuggeln und nicht mehr Platz belegen, als es angibt.
- Entpacktes und aus einer heruntergeladenen ISO Kopiertes behält die Markierung „aus dem Internet heruntergeladen“, durch die Windows vor dem Öffnen warnt.
- ReFile lädt Bibliotheken und Programme von Windows nur über den vollständigen Pfad, auch wenn in seinem Ordner gleichnamige liegen.
- Das Symbol einer Verknüpfung wird nicht gezeichnet, wenn dafür ein anderer Computer kontaktiert werden müsste.
- Updates werden nur mit der Signatur des Autors angenommen.

Wenn du eine Sicherheitslücke findest, eröffne ein [Issue](https://github.com/DannyGT97/ReFile/issues), das nur das erwähnt, ohne Einzelheiten. Ich sage dir dann, wie du sie vertraulich melden kannst.

## Wenn etwas schiefgeht

ReFile führt ein Fehlerprotokoll nur auf deinem PC. Öffne es unter Settings › About › „Open log“. Es kann Namen deiner Dateien enthalten: Prüfe es, bevor du es an ein [Issue](https://github.com/DannyGT97/ReFile/issues) anhängst.

Falls Windows einmal keine Ordner mehr öffnet, etwa weil ein Virenscanner ReFile gelöscht hat, während es den Explorer ersetzte, gibt dieser PowerShell-Befehl sie zurück:

```powershell
Remove-Item -Recurse -ErrorAction SilentlyContinue "HKCU:\Software\Classes\Folder\shell\open", "HKCU:\Software\Classes\Folder\shell\explore", "HKCU:\Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow", "HKCU:\Software\Classes\CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\shell\open", "HKCU:\Software\Classes\CLSID\{20D04FE0-3AEA-1069-A2D8-08002B30309D}\shell\open"
```

## Kompilieren

Du brauchst Windows 11, [Rust](https://rustup.rs) und die C++-Werkzeuge von Visual Studio.

```powershell
cargo build --release -p refile --features tauri/custom-protocol
```

Das Programm liegt danach in `target\release\refile.exe`. Das Kompilieren belegt mehrere GB; `.\limpiar.ps1` löscht alles außer dem Programm. So startest du die Tests:

```powershell
cargo test --workspace
```

Code und Kommentare sind auf Spanisch. Die Oberfläche ist von [RustyFiles](https://github.com/gelenmedya/rustyfiles) inspiriert. ReFile ist ein eigenständiges Projekt.

## Lizenz

© 2026 [DannyGT97](https://github.com/DannyGT97). ReFile ist freie Software unter der [GPL v3](../../LICENSE) und den zusätzlichen Bedingungen in [NOTICE](../../NOTICE).

Du darfst es nutzen, ändern und weitergeben. Wenn du ReFile oder etwas darauf Basierendes weitergibst, musst du den Code unter derselben Lizenz veröffentlichen, eine geänderte Fassung als solche kennzeichnen und diesen Hinweis im Code und in den rechtlichen Hinweisen des Programms behalten:

> Based on ReFile by DannyGT97 (https://github.com/DannyGT97/ReFile)
