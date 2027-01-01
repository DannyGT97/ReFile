<p align="center"><a href="../../README.md">Castellano</a> · <a href="README.en.md">English</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.it.md">Italiano</a> · <a href="README.zh-CN.md">简体中文</a> · <b>日本語</b></p>

<p align="center"><img src="../logo.png" width="128" alt="ReFile"></p>

<h1 align="center">ReFile</h1>

<p align="center"><b>フォルダーを整理し、すべてを元どおりに戻せるエクスプローラー。</b><br>タブ、2 画面、フォルダーのように開ける圧縮ファイル、<kbd>スペース</kbd> でプレビュー。<br>Windows 11 向け、Rust 製。</p>

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>8×</h3>小さなファイル 10,000 個のコピーが高速<br><sub>1.37 秒（エクスプローラー: 11.3 秒）</sub></td>
    <td align="center" width="25%"><h3>1.3 秒</h3>でダウンロードしたファイルを所定のフォルダーへ<br><sub>ブラウザーの完了後</sub></td>
    <td align="center" width="25%"><h3>9 MB</h3>のメモリで、ウィンドウなしで時計の横に常駐<br><sub>フォルダーを見守りながら</sub></td>
    <td align="center" width="25%"><h3>0</h3>件。頼まれずに削除するファイルの数<br><sub>隔離、ごみ箱、元に戻す</sub></td>
  </tr>
</table>

![ダウンロードフォルダーを開いた画面](../explorer.png)

<sub>画像は実験版 0.3.0-beta.4 のものです。安定版とは細部が異なります。</sub>

- **あなたのルールで整理。** フォルダーごとにルールを持ち、新しいファイルは届いたそばから片づけられます。
- **すべて元に戻せます。** 整理のたびに復元ポイントが残り、ReFile が勝手にファイルを削除したり上書きしたりすることはありません。
- **小さなファイルが多いとき、Windows の最大 8 倍の速さでコピーします。**
- **ファイルは PC の外に出ません。** アカウントもクラウドもテレメトリもありません。インターネットは GitHub で新しいバージョンを確認するためだけに使い、オフにもできます。

> **最初のバージョンです。** 公開したばかりなので、期待どおりに動かないことがあれば [issue](https://github.com/DannyGT97/ReFile/issues) でお知らせください。

アプリの表示は英語とスペイン語のみで、日本語にはまだ対応していません。

## ダウンロード

[Releases](https://github.com/DannyGT97/ReFile/releases/latest) から、64 ビット版 Windows 11 向け:

| ファイル | 対象 |
|---|---|
| `ReFile-installer.exe` | おすすめ。インストーラーです。自分のアカウントだけに入り、管理者権限は不要です |
| `ReFile-portable.exe` | インストールせずに使える単体のファイル。「Start with Windows」をオンにする前に、決まったフォルダーに置いてください |

更新の仕組みはどちらも同じで、設定、ルール、復元ポイントは `%LOCALAPPDATA%\ReFile-datos` に保存されます。隔離されたファイルが残っている場合があるため、ReFile をアンインストールしてもこのフォルダーは削除されません。

有料の証明書で署名していないため、初回は Windows が発行元不明と警告することがあります。

## エクスプローラーとの比較

### コピー速度

| コピー | エクスプローラー | robocopy（8 スレッド） | ReFile | エクスプローラー比 |
|---|---:|---:|---:|---:|
| 4 KB のファイル 10,000 個 | 11.3 秒 | 3.6 秒 | **1.37 秒** | 8.2 倍高速 |
| 4.3 GB のファイル 1 個 | 2.11 秒 | 1.56 秒 | **1.44 秒** | 1.5 倍高速 |

Intel i5-13500 で、NVMe ドライブから別の NVMe ドライブへコピーして計測しました。エクスプローラーの値は、同じ進行状況ウィンドウを表示する Windows のコピー機能によるものです。1 台の PC での結果であり、ハードディスクや USB メモリでは差がずっと小さくなることがあります。フォルダーを開く、検索、削除、展開の速度は比較していません。

### 機能

| | エクスプローラー | ReFile |
|---|:---:|:---:|
| タブ、元に戻す、ごみ箱、サムネイル | あり | あり |
| 同じタブ内の 2 画面 | なし | あり |
| ルールでフォルダーを整理 | なし | あり |
| ダウンロードの自動整理 | なし | あり |
| 整理前の状態に戻す | なし | あり |
| 使用容量のマップ | なし | あり |
| 重複ファイルの検索 | なし | あり |
| 一覧でのフォルダーサイズ表示 | なし | あり（必要なときに計算） |
| プレビュー付きの一括名前変更 | なし | あり |
| ZIP 内での追加、削除、名前変更 | あり | あり（元に戻せる） |
| 7z 内での同じ操作 | なし | あり |
| ネットワークフォルダー、OneDrive、スマートフォン | あり | 独自の連携なし |
| ほかのアプリへのドラッグ | あり | あり |
| Windows のフォルダーと Win+E を開く | あり | あり（オンにした場合） |
| 一覧表示とカラム表示 | あり | 未対応 |

## できること

![フォルダーを整理する提案](../proposal.png)

- **フォルダーの整理。** まず、何をどこへ動かし、何を残すかの提案が表示されます。承認するまで何も変わりません。
- **フォルダーごとのルール。** 拡張子、名前に含まれる文字、経過日数、サイズで指定でき、移動先には `Pictures/{year}` のような書き方が使えます。
- **自動整理。** ダウンロードが終わって約 1 秒で片づきます。ReFile を見ていないときは Windows の通知で知らせ、そこから元に戻せます。
- **復元ポイント。** 動かす前に、検証済みのバックアップを別のドライブに作ることもできます。
- **プロジェクトやプログラムには触れません。** たとえば `.git`、`package.json`、`.dll` を含むフォルダーがばらばらにされることはありません。
- **エクスプローラー**として、タブ、2 画面、スペースキーのプレビュー、サブフォルダーの検索、一括名前変更を備えています。
- **名前の重複:** 両方を残す、置き換える、スキップするから選べます。置き換えられたものはごみ箱に入ります。
- **ごみ箱**を ReFile の中で表示し、復元、完全削除、空にする操作ができます。
- **圧縮ファイルをフォルダーのように:** ZIP、7z、RAR、TAR。ZIP と 7z は展開せずに変更できます。
- **ディスク使用量**のカラーマップと、重複ファイルの検索。
- **更新**はこのリポジトリの Releases から届き、作者の署名があるものだけを受け入れます。
- **エクスプローラーの代わりに**（任意）: フォルダー、Win+E、ごみ箱、PC を ReFile で開けます。初期状態はオフで、インストール版のみの機能です。オフにするかアンインストールすると元に戻ります。すぐに開けるようウィンドウを 1 つ待機させるため、メモリ使用量は 9 MB ではなく約 70 MB になります。

![フォルダーのルール。自動整理のスイッチと元に戻すボタン](../rules.png)

![サムネイルのグリッドと詳細パネル](../grid.png)

![各フォルダーの使用量を示すカラーマップ](../disk-usage.png)

## 実験チャンネル

新機能はまずここで公開されます。未完成のテスト版なので、問題が起きることがあります。[Releases](https://github.com/DannyGT97/ReFile/releases) に「Pre-release」と表示されています。インストール後は Settings › Updates で安定チャンネルと実験チャンネルを選べます。0.3.0-beta.4 の内容：

- **ドライブのフォーマット**：内蔵・外付けを NTFS、exFAT、FAT32 で。ドライブ名の入力が必要で、Windows のドライブは選べません。
- **事前にドライブ全体をバックアップ**：別のドライブに保存し、ファイルごとに確認します。1 つでも失敗したらフォーマットしません。Restore points から戻せます。
- **フォルダーを元の状態に戻す**：ルールの画面からボタン 1 つで。
- **半透明のウィンドウ**：透明度は自由に調整でき、オフにもできます。

<table>
  <tr><td width="50%"><img src="../format.png" alt="ドライブのフォーマット"><br><sub>ドライブのフォーマット</sub></td><td width="50%"><img src="../restore-points.png" alt="Restore points にあるドライブのバックアップ"><br><sub>Restore points にあるドライブのバックアップ</sub></td></tr>
  <tr><td width="50%"><img src="../appearance.png" alt="Appearance の透明度とテーマ"><br><sub>Appearance の透明度とテーマ</sub></td><td width="50%"><img src="../updates.png" alt="Updates のチャンネル"><br><sub>Updates のチャンネル</sub></td></tr>
</table>

## 制限

- 整理できるのはローカルの **NTFS** ドライブのフォルダーだけです。元に戻す機能が NTFS に依存しているためです。それ以外ではエクスプローラーとして使えます。
- Windows のフォルダー、プログラムのフォルダー、ユーザーフォルダーの直下は整理しません。
- `{year}` と `{month}` は更新日時から決まり、写真の撮影日ではありません。
- 復元ポイントはバックアップではありません。ドライブが故障し、事前に別のドライブへコピーしていなければ、復旧できません。

## セキュリティ

- 圧縮ファイルは、自分のフォルダーの外への書き込み、リンクの混入、申告を超える容量の使用ができません。
- 展開したファイルや、ダウンロードした ISO からコピーしたファイルには「インターネットからダウンロード」の印が残り、開く前に Windows が警告します。
- ReFile は、自分のフォルダーに同名のファイルがあっても、Windows のライブラリとプログラムを必ず完全なパスで読み込みます。
- ショートカットのアイコンは、表示のために別のコンピューターへの接続が必要な場合は描画しません。
- 更新は作者の署名があるものだけを受け入れます。

セキュリティ上の問題を見つけたら、詳細は書かず、見つけたことだけを [issue](https://github.com/DannyGT97/ReFile/issues) でお知らせください。非公開で伝える方法をご案内します。

## うまく動かないとき

ReFile のエラーログは PC の中だけに保存されます。Settings › About ›「Open log」で開けます。ファイル名が含まれる場合があるので、[issue](https://github.com/DannyGT97/ReFile/issues) に添付する前に確認してください。

エクスプローラーの代わりに使っている最中にウイルス対策ソフトが ReFile を削除したなどの理由で、Windows がフォルダーを開けなくなった場合は、次の PowerShell コマンドで元に戻せます。

```powershell
Remove-Item -Recurse -ErrorAction SilentlyContinue "HKCU:\Software\Classes\Folder\shell\open", "HKCU:\Software\Classes\Folder\shell\explore", "HKCU:\Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow", "HKCU:\Software\Classes\CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\shell\open", "HKCU:\Software\Classes\CLSID\{20D04FE0-3AEA-1069-A2D8-08002B30309D}\shell\open"
```

## ビルド

Windows 11、[Rust](https://rustup.rs)、Visual Studio の C++ ツールが必要です。

```powershell
cargo build --release -p refile --features tauri/custom-protocol
```

プログラムは `target\release\refile.exe` にできます。ビルドには数 GB を使います。`.\limpiar.ps1` を実行すると、プログラム以外はすべて削除されます。テストの実行:

```powershell
cargo test --workspace
```

コードとコメントはスペイン語です。インターフェースは [RustyFiles](https://github.com/gelenmedya/rustyfiles) から着想を得ていますが、ReFile は独立したプロジェクトです。

## ライセンス

© 2026 [DannyGT97](https://github.com/DannyGT97). ReFile は [GPL v3](../../LICENSE) と [NOTICE](../../NOTICE) の追加条項に基づくフリーソフトウェアです。

使用、改変、共有は自由です。ReFile またはそれを基にしたものを配布する場合は、同じライセンスでコードを公開し、改変した場合はその旨を明記し、次の表示をコードとプログラムの法的表示に残してください:

> Based on ReFile by DannyGT97 (https://github.com/DannyGT97/ReFile)
