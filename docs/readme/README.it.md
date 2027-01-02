<p align="center"><a href="../../README.md">Castellano</a> · <a href="README.en.md">English</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <b>Italiano</b> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ja.md">日本語</a></p>

<p align="center"><img src="../logo.png" width="128" alt="ReFile"></p>

<h1 align="center">ReFile</h1>

<p align="center"><b>Un esploratore che riordina le tue cartelle e sa rimettere tutto com'era.</b><br>Schede, due riquadri, archivi che si aprono come cartelle e anteprima con <kbd>Spazio</kbd>.<br>Per Windows 11, scritto in Rust.</p>

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>8×</h3>più veloce nel copiare 10.000 file piccoli<br><sub>1,37 s; Esplora file: 11,3 s</sub></td>
    <td align="center" width="25%"><h3>1,3 s</h3>per mettere un download nella sua cartella<br><sub>da quando il browser ha finito</sub></td>
    <td align="center" width="25%"><h3>9 MB</h3>di memoria accanto all'orologio, senza finestra<br><sub>mentre sorveglia le tue cartelle</sub></td>
    <td align="center" width="25%"><h3>0</h3>file eliminati senza che tu lo chieda<br><sub>quarantena, Cestino e annulla</sub></td>
  </tr>
</table>

![L'esploratore con la cartella Download aperta](../explorer.png)

- **Riordina secondo le tue regole.** Ogni cartella ha le sue, e i file nuovi possono andare al loro posto appena arrivano.
- **Tutto si può annullare.** Ogni riordino lascia un punto di ripristino, e ReFile non elimina né sovrascrive mai i tuoi file di sua iniziativa.
- **Copia fino a 8 volte più veloce di Windows** quando ci sono molti file piccoli.
- **I tuoi file restano sul tuo PC.** Niente account, niente cloud, niente telemetria. Usa Internet solo per cercare nuove versioni su GitHub, e si può disattivare.

> **Prima versione.** È nuova: se qualcosa non funziona come ti aspetti, apri una [issue](https://github.com/DannyGT97/ReFile/issues).

Il programma è in inglese e spagnolo; non è ancora disponibile in italiano.

## Scaricare

Da [Releases](https://github.com/DannyGT97/ReFile/releases/latest), per Windows 11 a 64 bit:

| File | Per chi |
|---|---|
| `ReFile-installer.exe` | Consigliato. Il programma di installazione: solo per il tuo utente, senza diritti di amministratore |
| `ReFile-portable.exe` | Un unico file che funziona senza installazione. Non può avviarsi con Windows né aprirne le cartelle: per questo serve il programma di installazione |

Entrambi si aggiornano allo stesso modo e conservano impostazioni, regole e punti di ripristino in `%LOCALAPPDATA%\ReFile-datos`. Disinstallare ReFile non elimina quella cartella, perché in quarantena potrebbero esserci file tuoi.

Il programma non è firmato con un certificato a pagamento, quindi la prima volta Windows può avvisare che l'autore è sconosciuto.

## Confronto con Esplora file

### Velocità di copia

| Copia | Esplora file | robocopy (8 thread) | ReFile | Rispetto a Esplora file |
|---|---:|---:|---:|---:|
| 10.000 file da 4 KB | 11,3 s | 3,6 s | **1,37 s** | 8,2 volte più veloce |
| Un file da 4,3 GB | 2,11 s | 1,56 s | **1,44 s** | 1,5 volte più veloce |

Misurato su un Intel i5-13500, da un'unità NVMe a un'altra. Per Esplora file è stata usata la copia di Windows che mostra la stessa finestra di avanzamento. Sono risultati di un solo computer: su un disco rigido o una chiavetta USB la differenza può essere molto minore. Non sono stati confrontati l'apertura delle cartelle, la ricerca, l'eliminazione e l'estrazione.

### Funzioni

| | Esplora file | ReFile |
|---|:---:|:---:|
| Schede, annulla, Cestino, miniature | Sì | Sì |
| Due riquadri nella stessa scheda | No | Sì |
| Riordinare una cartella con regole | No | Sì |
| Sistemare i download automaticamente | No | Sì |
| Tornare a prima di un riordino | No | Sì |
| Formattare un disco con copia preventiva verificata | No | Sì |
| Mappa di ciò che occupa spazio | No | Sì |
| Trovare i file duplicati | No | Sì |
| Dimensione delle cartelle nell'elenco | No | Sì, su richiesta |
| Rinominare molti file con anteprima | No | Sì |
| Aggiungere, togliere e rinominare in uno ZIP | Sì | Sì, e si può annullare |
| Lo stesso in un 7z | No | Sì |
| Cartelle di rete, OneDrive e telefoni | Sì | Nessuna integrazione propria |
| Trascinare file verso altri programmi | Sì | Sì |
| Aprire le cartelle di Windows e Win+E | Sì | Sì, se lo attivi |
| Viste a elenco e a colonne | Sì | Non ancora |

## Che cosa fa

![Proposta per riordinare una cartella](../proposal.png)

- **Riordinare le cartelle.** Prima vedi una proposta: che cosa si sposta, dove, e che cosa resta. Nulla viene toccato finché non accetti.
- **Regole per cartella**, per estensione, testo nel nome, età o dimensione, con destinazioni come `Pictures/{year}`.
- **Riordino automatico.** Un download finito va al suo posto circa un secondo dopo. Se non stai guardando ReFile, ti avvisa una notifica di Windows con un pulsante per annullare.
- **Tornare indietro dalle regole di ogni cartella.** Un pulsante la riporta a prima di ogni riordino, o solo a prima dell'ultimo. Prima di spostare qualcosa si può fare una copia verificata su un'altra unità.
- **Progetti e programmi restano intatti.** Una cartella con `.git`, `package.json` o file `.dll`, per esempio, non viene mai smontata.
- **Esploratore** con schede, due riquadri, anteprima con la barra spaziatrice, ricerca nelle sottocartelle e rinomina in blocco.
- **Nomi in conflitto:** tenere entrambi, sostituire o saltare. Ciò che viene sostituito va nel Cestino.
- **Cestino** dentro ReFile: vederlo, ripristinare, eliminare per sempre o svuotarlo.
- **Archivi come cartelle:** ZIP, 7z, RAR e TAR. ZIP e 7z si modificano senza estrarli.
- **Uso del disco** in una mappa a colori, e file duplicati.
- **Aggiornamenti** dalle release di questo repository, accettati solo con la firma dell'autore.
- **Al posto di Esplora file**, se vuoi: cartelle, Win+E, Cestino e Questo PC si aprono in ReFile. È disattivato all'inizio, vale solo per la versione installata e si annulla quando lo disattivi o disinstalli. Per aprirle subito, ReFile tiene pronta una finestra, che occupa circa 70 MB invece di 9.

![Regole di una cartella, con il riordino automatico e il pulsante per riportarla com'era](../rules.png)

![Griglia con miniature e pannello dei dettagli](../grid.png)

![Mappa a colori di quanto occupa ogni cartella](../disk-usage.png)

## Formattare un disco

- **Formattare dischi** interni ed esterni in NTFS, exFAT o FAT32. Bisogna scrivere il nome del disco, e quello di Windows non si può mai scegliere.
- **Copia preventiva dell'intero disco** su un altro, verificata file per file. Se uno fallisce, non si formatta nulla. Si recupera da Restore points.
- **La formattazione non si può annullare.** Cancella l'intero disco senza passare dal Cestino. Nel dubbio, fai la copia preventiva.

<table>
  <tr><td width="50%"><img src="../format.png" alt="Formattare un disco"><br><sub>Formattare un disco</sub></td><td width="50%"><img src="../restore-points.png" alt="Copie dei dischi in Restore points"><br><sub>Copie dei dischi in Restore points</sub></td></tr>
</table>

## Aspetto e canali

- **Finestra traslucida**, con la trasparenza che preferisci, o nessuna.
- **Due canali di aggiornamento**, in Settings › Updates. Quello stabile porta solo versioni provate a fondo. Quello sperimentale porta prima le novità, non finite: possono avere errori. Quelle versioni sono in [Releases](https://github.com/DannyGT97/ReFile/releases) con l'etichetta "Pre-release".

<table>
  <tr><td width="50%"><img src="../appearance.png" alt="Trasparenza e tema in Appearance"><br><sub>Trasparenza e tema in Appearance</sub></td><td width="50%"><img src="../updates.png" alt="Canali in Updates"><br><sub>Canali in Updates</sub></td></tr>
</table>

## Limiti

- Riordina solo cartelle su unità locali **NTFS**, perché da questo dipende il ritorno indietro. Altrove funziona come esploratore.
- Si rifiuta di riordinare le cartelle di Windows, quelle dei programmi e la radice della tua cartella utente.
- `{year}` e `{month}` vengono dalla data di modifica, non da quella in cui è stata scattata la foto.
- Un punto di ripristino non è un backup: se l'unità si guasta e non avevi fatto la copia preventiva su un'altra, non c'è da dove recuperare.

## Sicurezza

- Un archivio non può scrivere fuori dalla sua cartella, introdurre collegamenti né occupare più di quanto dichiara.
- Ciò che viene estratto, o copiato da una ISO scaricata, conserva il contrassegno "scaricato da Internet" con cui Windows avvisa prima di aprirlo.
- ReFile carica librerie e programmi di Windows solo dal percorso completo, anche se nella sua cartella ce ne sono altri con lo stesso nome.
- L'icona di un collegamento non viene disegnata se per farlo bisogna contattare un altro computer.
- Gli aggiornamenti si accettano solo con la firma dell'autore.

Se trovi un problema di sicurezza, apri una [issue](https://github.com/DannyGT97/ReFile/issues) che dica solo che l'hai trovato, senza dettagli, e ti dirò come inviarli in privato.

## Se qualcosa va storto

ReFile tiene un registro degli errori solo sul tuo PC. Aprilo in Settings › About › "Open log". Può contenere nomi dei tuoi file: controllalo prima di allegarlo a una [issue](https://github.com/DannyGT97/ReFile/issues).

Se un giorno Windows non aprisse più le cartelle, per esempio perché un antivirus ha eliminato ReFile mentre sostituiva Esplora file, questo comando PowerShell gliele restituisce:

```powershell
Remove-Item -Recurse -ErrorAction SilentlyContinue "HKCU:\Software\Classes\Folder\shell\open", "HKCU:\Software\Classes\Folder\shell\explore", "HKCU:\Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow", "HKCU:\Software\Classes\CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\shell\open", "HKCU:\Software\Classes\CLSID\{20D04FE0-3AEA-1069-A2D8-08002B30309D}\shell\open"
```

## Compilare

Servono Windows 11, [Rust](https://rustup.rs) e gli strumenti C++ di Visual Studio.

```powershell
cargo build --release -p refile --features tauri/custom-protocol
```

Il programma si trova in `target\release\refile.exe`. La compilazione occupa diversi GB; `.\limpiar.ps1` cancella tutto tranne il programma. Per eseguire i test:

```powershell
cargo test --workspace
```

Il codice e i commenti sono in spagnolo. L'interfaccia è ispirata a [RustyFiles](https://github.com/gelenmedya/rustyfiles). ReFile è un progetto a sé.

## Licenza

© 2026 [DannyGT97](https://github.com/DannyGT97). ReFile è software libero con licenza [GPL v3](../../LICENSE) e i termini aggiuntivi di [NOTICE](../../NOTICE).

Puoi usarlo, modificarlo e condividerlo. Se distribuisci ReFile o qualcosa basato su di esso, devi pubblicare il codice con la stessa licenza, dire che è una versione modificata se l'hai cambiata e conservare questa menzione nel codice e nelle note legali mostrate dal programma:

> Based on ReFile by DannyGT97 (https://github.com/DannyGT97/ReFile)
