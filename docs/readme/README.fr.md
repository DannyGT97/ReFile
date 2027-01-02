<p align="center"><a href="../../README.md">Castellano</a> · <a href="README.en.md">English</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <b>Français</b> · <a href="README.de.md">Deutsch</a> · <a href="README.it.md">Italiano</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ja.md">日本語</a></p>

<p align="center"><img src="../logo.png" width="128" alt="ReFile"></p>

<h1 align="center">ReFile</h1>

<p align="center"><b>Un explorateur qui range vos dossiers et sait tout remettre comme avant.</b><br>Onglets, deux volets, archives qui s'ouvrent comme des dossiers et aperçu avec <kbd>Espace</kbd>.<br>Pour Windows 11, écrit en Rust.</p>

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>8×</h3>plus rapide pour copier 10 000 petits fichiers<br><sub>1,37 s ; Explorateur de fichiers : 11,3 s</sub></td>
    <td align="center" width="25%"><h3>1,3 s</h3>pour ranger un téléchargement dans son dossier<br><sub>une fois le navigateur terminé</sub></td>
    <td align="center" width="25%"><h3>9 Mo</h3>de mémoire près de l'horloge, sans fenêtre<br><sub>pendant qu'il surveille vos dossiers</sub></td>
    <td align="center" width="25%"><h3>0</h3>fichier supprimé sans votre accord<br><sub>quarantaine, Corbeille et annulation</sub></td>
  </tr>
</table>

![L'explorateur avec le dossier Téléchargements ouvert](../explorer.png)

- **Range selon vos règles.** Chaque dossier a les siennes, et les nouveaux fichiers peuvent être rangés dès leur arrivée.
- **Tout peut être annulé.** Chaque rangement laisse un point de restauration, et ReFile ne supprime ni n'écrase jamais vos fichiers de lui-même.
- **Copie jusqu'à 8 fois plus vite que Windows** quand il y a beaucoup de petits fichiers.
- **Vos fichiers restent sur votre PC.** Ni compte, ni cloud, ni télémétrie. Internet ne sert qu'à chercher de nouvelles versions sur GitHub, et cela peut être désactivé.

> **Première version.** Elle est récente : si quelque chose ne fonctionne pas comme prévu, ouvrez une [issue](https://github.com/DannyGT97/ReFile/issues).

Le programme est en anglais et en espagnol ; il n'existe pas encore en français.

## Télécharger

Depuis les [Releases](https://github.com/DannyGT97/ReFile/releases/latest), pour Windows 11 64 bits :

| Fichier | Pour qui |
|---|---|
| `ReFile-installer.exe` | Recommandé. L'installateur : uniquement pour votre compte, sans droits d'administrateur |
| `ReFile-portable.exe` | Un seul fichier qui fonctionne sans installation. Il ne peut ni démarrer avec Windows ni ouvrir ses dossiers : pour cela, utilisez l'installateur |

Les deux se mettent à jour de la même façon et gardent réglages, règles et points de restauration dans `%LOCALAPPDATA%\ReFile-datos`. Désinstaller ReFile ne supprime pas ce dossier, car sa quarantaine peut contenir vos fichiers.

Le programme n'est pas signé avec un certificat payant : la première fois, Windows peut signaler un éditeur inconnu.

## Comparé à l'Explorateur de fichiers

### Vitesse de copie

| Copie | Explorateur de fichiers | robocopy (8 threads) | ReFile | Par rapport à l'Explorateur |
|---|---:|---:|---:|---:|
| 10 000 fichiers de 4 Ko | 11,3 s | 3,6 s | **1,37 s** | 8,2 fois plus rapide |
| Un fichier de 4,3 Go | 2,11 s | 1,56 s | **1,44 s** | 1,5 fois plus rapide |

Mesuré sur un Intel i5-13500, d'un disque NVMe à un autre. Pour l'Explorateur, on a utilisé la copie de Windows qui affiche la même fenêtre de progression. Ces résultats viennent d'un seul ordinateur : sur un disque dur ou une clé USB, l'écart peut être bien plus faible. L'ouverture de dossiers, la recherche, la suppression et l'extraction n'ont pas été comparées.

### Fonctions

| | Explorateur de fichiers | ReFile |
|---|:---:|:---:|
| Onglets, annulation, Corbeille, miniatures | Oui | Oui |
| Deux volets dans le même onglet | Non | Oui |
| Ranger un dossier avec des règles | Non | Oui |
| Ranger les téléchargements automatiquement | Non | Oui |
| Revenir à l'état d'avant un rangement | Non | Oui |
| Formater un disque après une copie vérifiée | Non | Oui |
| Carte de ce qui occupe l'espace | Non | Oui |
| Trouver les fichiers en double | Non | Oui |
| Taille des dossiers dans la liste | Non | Oui, à la demande |
| Renommer beaucoup de fichiers avec aperçu | Non | Oui |
| Ajouter, retirer et renommer dans un ZIP | Oui | Oui, avec annulation |
| La même chose dans un 7z | Non | Oui |
| Dossiers réseau, OneDrive et téléphones | Oui | Pas d'intégration propre |
| Glisser des fichiers vers d'autres programmes | Oui | Oui |
| Ouvrir les dossiers de Windows et Win+E | Oui | Oui, si vous l'activez |
| Affichages en liste et en colonnes | Oui | Pas encore |

## Ce qu'il fait

![Proposition de rangement d'un dossier](../proposal.png)

- **Ranger les dossiers.** Vous voyez d'abord une proposition : ce qui bouge, où, et ce qui reste. Rien n'est touché avant votre accord.
- **Des règles par dossier**, selon l'extension, le texte du nom, l'âge ou la taille, avec des destinations comme `Pictures/{year}`.
- **Rangement automatique.** Un téléchargement terminé est rangé environ une seconde plus tard. Si vous ne regardez pas ReFile, une notification Windows vous prévient, avec un bouton pour annuler.
- **Revenir en arrière depuis les règles de chaque dossier.** Un bouton le remet comme avant tout rangement, ou seulement comme avant le dernier. Une sauvegarde vérifiée sur un autre disque est possible avant tout déplacement.
- **Projets et programmes restent intacts.** Un dossier contenant `.git`, `package.json` ou des fichiers `.dll`, par exemple, n'est jamais démonté.
- **Explorateur** avec onglets, deux volets, aperçu avec la barre d'espace, recherche dans les sous-dossiers et renommage par lot.
- **Noms en conflit :** garder les deux, remplacer ou ignorer. Ce qui est remplacé va à la Corbeille.
- **Corbeille** dans ReFile : la voir, restaurer, supprimer définitivement ou la vider.
- **Archives comme des dossiers :** ZIP, 7z, RAR et TAR. ZIP et 7z se modifient sans les extraire.
- **Utilisation du disque** sous forme de carte en couleurs, et fichiers en double.
- **Mises à jour** depuis les releases de ce dépôt, acceptées seulement avec la signature de l'auteur.
- **À la place de l'Explorateur**, si vous le souhaitez : dossiers, Win+E, Corbeille et Ce PC s'ouvrent dans ReFile. Désactivé par défaut, réservé à la version installée, et annulé dès que vous le désactivez ou désinstallez. Pour une ouverture immédiate, ReFile garde une fenêtre prête, qui occupe environ 70 Mo au lieu de 9.

![Règles d'un dossier, avec le rangement automatique et le bouton pour le remettre comme avant](../rules.png)

![Grille avec miniatures et panneau de détails](../grid.png)

![Carte en couleurs de ce qu'occupe chaque dossier](../disk-usage.png)

## Formater un disque

- **Formater des disques** internes ou externes en NTFS, exFAT ou FAT32. Il faut saisir le nom du disque, et celui de Windows ne peut jamais être choisi.
- **Copie préalable du disque entier** sur un autre, vérifiée fichier par fichier. Si un seul échoue, rien n'est formaté. On la récupère dans Restore points.
- **Un formatage est définitif.** Il efface tout le disque sans passer par la Corbeille. Dans le doute, faites la copie préalable.

<table>
  <tr><td width="50%"><img src="../format.png" alt="Formater un disque"><br><sub>Formater un disque</sub></td><td width="50%"><img src="../restore-points.png" alt="Copies de disques dans Restore points"><br><sub>Copies de disques dans Restore points</sub></td></tr>
</table>

## Apparence et canaux

- **Fenêtre translucide**, avec la transparence de votre choix, ou aucune.
- **Deux canaux de mise à jour**, dans Settings › Updates. Le canal stable n'apporte que des versions entièrement testées. Le canal expérimental apporte les nouveautés plus tôt, inachevées : elles peuvent échouer. Ces versions se trouvent dans [Releases](https://github.com/DannyGT97/ReFile/releases) avec la mention « Pre-release ».

<table>
  <tr><td width="50%"><img src="../appearance.png" alt="Transparence et thème dans Appearance"><br><sub>Transparence et thème dans Appearance</sub></td><td width="50%"><img src="../updates.png" alt="Canaux dans Updates"><br><sub>Canaux dans Updates</sub></td></tr>
</table>

## Limites

- Il ne range que les dossiers des disques locaux **NTFS**, car le retour en arrière en dépend. Ailleurs, il fonctionne comme explorateur.
- Il refuse de ranger les dossiers de Windows, ceux des programmes et la racine de votre dossier utilisateur.
- `{year}` et `{month}` viennent de la date de modification, pas de la date de prise de vue.
- Un point de restauration n'est pas une sauvegarde : si le disque tombe en panne sans copie préalable sur un autre, rien ne peut être récupéré.

## Sécurité

- Une archive ne peut pas écrire hors de son dossier, glisser des liens ni occuper plus de place qu'elle n'en déclare.
- Ce qui est extrait, ou copié depuis une image ISO téléchargée, garde la marque « téléchargé depuis Internet » grâce à laquelle Windows prévient avant l'ouverture.
- ReFile ne charge les bibliothèques et programmes de Windows que par leur chemin complet, même si son dossier en contient d'autres du même nom.
- L'icône d'un raccourci n'est pas affichée s'il faut pour cela contacter un autre ordinateur.
- Les mises à jour ne sont acceptées qu'avec la signature de l'auteur.

Si vous trouvez une faille de sécurité, ouvrez une [issue](https://github.com/DannyGT97/ReFile/issues) indiquant seulement que vous en avez trouvé une, sans détails, et je vous dirai comment me les transmettre en privé.

## En cas de problème

ReFile garde un journal d'erreurs uniquement sur votre PC. Ouvrez-le dans Settings › About › « Open log ». Il peut contenir des noms de vos fichiers : vérifiez-le avant de le joindre à une [issue](https://github.com/DannyGT97/ReFile/issues).

Si Windows n'ouvre plus les dossiers, par exemple parce qu'un antivirus a supprimé ReFile alors qu'il remplaçait l'Explorateur, cette commande PowerShell les lui rend :

```powershell
Remove-Item -Recurse -ErrorAction SilentlyContinue "HKCU:\Software\Classes\Folder\shell\open", "HKCU:\Software\Classes\Folder\shell\explore", "HKCU:\Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow", "HKCU:\Software\Classes\CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\shell\open", "HKCU:\Software\Classes\CLSID\{20D04FE0-3AEA-1069-A2D8-08002B30309D}\shell\open"
```

## Compiler

Il faut Windows 11, [Rust](https://rustup.rs) et les outils C++ de Visual Studio.

```powershell
cargo build --release -p refile --features tauri/custom-protocol
```

Le programme se trouve dans `target\release\refile.exe`. La compilation occupe plusieurs Go ; `.\limpiar.ps1` efface tout sauf le programme. Pour lancer les tests :

```powershell
cargo test --workspace
```

Le code et ses commentaires sont en espagnol. L'interface s'inspire de [RustyFiles](https://github.com/gelenmedya/rustyfiles). ReFile est un projet distinct.

## Licence

© 2026 [DannyGT97](https://github.com/DannyGT97). ReFile est un logiciel libre sous [GPL v3](../../LICENSE) avec les conditions supplémentaires de [NOTICE](../../NOTICE).

Vous pouvez l'utiliser, le modifier et le partager. Si vous distribuez ReFile ou un programme qui en dérive, vous devez publier le code sous la même licence, indiquer qu'il s'agit d'une version modifiée si vous l'avez changé, et conserver cette mention dans le code et dans les mentions légales affichées par le programme :

> Based on ReFile by DannyGT97 (https://github.com/DannyGT97/ReFile)
