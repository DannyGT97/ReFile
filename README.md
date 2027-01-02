<p align="center"><b>Castellano</b> · <a href="docs/readme/README.en.md">English</a> · <a href="docs/readme/README.pt-BR.md">Português (Brasil)</a> · <a href="docs/readme/README.fr.md">Français</a> · <a href="docs/readme/README.de.md">Deutsch</a> · <a href="docs/readme/README.it.md">Italiano</a> · <a href="docs/readme/README.zh-CN.md">简体中文</a> · <a href="docs/readme/README.ja.md">日本語</a></p>

<p align="center"><img src="docs/logo.png" width="128" alt="ReFile"></p>

<h1 align="center">ReFile</h1>

<p align="center"><b>Un explorador que ordena tus carpetas y sabe dejarlo todo como estaba.</b><br>Pestañas, dos paneles, comprimidos que se abren como carpetas y vista previa con <kbd>Espacio</kbd>.<br>Para Windows 11, escrito en Rust.</p>

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>8×</h3>más rápido al copiar 10.000 archivos pequeños<br><sub>1,37 s; Explorador: 11,3 s</sub></td>
    <td align="center" width="25%"><h3>1,3 s</h3>para colocar una descarga en su carpeta<br><sub>desde que el navegador termina</sub></td>
    <td align="center" width="25%"><h3>9 MB</h3>de memoria junto al reloj, sin ventana<br><sub>mientras vigila tus carpetas</sub></td>
    <td align="center" width="25%"><h3>0</h3>archivos borrados sin que lo pidas<br><sub>cuarentena, papelera y vuelta atrás</sub></td>
  </tr>
</table>

![El explorador con la carpeta Descargas abierta](docs/explorer.png)

<sub>Las capturas están en inglés; ReFile también está en castellano.</sub>

- **Ordena con tus reglas.** Cada carpeta tiene las suyas, y lo nuevo puede colocarse solo al llegar.
- **Todo se puede deshacer.** Cada limpieza deja un punto de restauración, y ReFile nunca borra ni sobrescribe tus archivos por su cuenta.
- **Copia hasta 8 veces más rápido que Windows** cuando hay muchos archivos pequeños.
- **Tus archivos no salen de tu PC.** Sin cuentas, sin nube y sin telemetría. Solo usa Internet para buscar versiones nuevas en GitHub, y se puede apagar.

> **Primera versión.** Es nueva: si algo no va como esperas, cuéntalo en una [incidencia](https://github.com/DannyGT97/ReFile/issues).

## Descargar

Desde [Releases](https://github.com/DannyGT97/ReFile/releases/latest), para Windows 11 de 64 bits:

| Archivo | Para quién |
|---|---|
| `ReFile-installer.exe` | Lo recomendado. Se instala solo para tu usuario, sin permisos de administrador |
| `ReFile-portable.exe` | Un único archivo que se abre sin instalar. No puede iniciarse con Windows ni abrir sus carpetas: para eso, el instalador |

Los dos se actualizan igual y guardan los ajustes, las reglas y los puntos de restauración en `%LOCALAPPDATA%\ReFile-datos`. Desinstalar ReFile no borra esa carpeta, porque puede haber archivos tuyos en la cuarentena.

El programa no está firmado con un certificado de pago, así que Windows puede avisar de que el editor es desconocido la primera vez.

## Comparado con el Explorador de Windows

### Velocidad de copia

| Copia | Explorador | robocopy (8 hilos) | ReFile | Frente al Explorador |
|---|---:|---:|---:|---:|
| 10.000 archivos de 4 KB | 11,3 s | 3,6 s | **1,37 s** | 8,2 veces más rápido |
| Un archivo de 4,3 GB | 2,11 s | 1,56 s | **1,44 s** | 1,5 veces más rápido |

Medido en un Intel i5-13500, de un disco NVMe a otro. Para el Explorador se usó la copia de Windows que muestra su misma ventana de progreso. Son resultados de un solo equipo: en un disco mecánico o una memoria USB la diferencia puede ser mucho menor. No se ha comparado la velocidad al abrir carpetas, buscar, borrar o descomprimir.

Puedes repetir la prueba de ReFile con tus discos:

```powershell
cargo run --release -p refile-core --example copiar -- <carpeta de origen> <carpeta de destino>
```

### Funciones

| | Explorador | ReFile |
|---|:---:|:---:|
| Pestañas, deshacer, papelera, miniaturas | Sí | Sí |
| Dos paneles en la misma pestaña | No | Sí |
| Ordenar una carpeta con reglas | No | Sí |
| Colocar solo lo que se descarga | No | Sí |
| Volver al estado anterior a una limpieza | No | Sí |
| Formatear un disco con copia previa comprobada | No | Sí |
| Mapa de lo que ocupa espacio | No | Sí |
| Buscar archivos repetidos | No | Sí |
| Tamaño de las carpetas en la lista | No | Sí, al pedirlo |
| Cambiar muchos nombres con vista previa | No | Sí |
| Añadir, quitar y renombrar dentro de un ZIP | Sí | Sí, y se puede deshacer |
| Lo mismo dentro de un 7z | No | Sí |
| Carpetas de red, OneDrive y móviles | Sí | Sin integración propia |
| Ver y vaciar la papelera | Sí | Sí |
| Arrastrar archivos hacia otros programas | Sí | Sí |
| Abrir las carpetas de Windows y Win+E | Sí | Sí, si lo activas |
| Vistas de lista y de columnas | Sí | Todavía no |

## Qué hace

### Ordenar carpetas

![Propuesta de orden, con las carpetas de destino y la copia previa](docs/proposal.png)

Al pulsar «Ordenar esta carpeta» verás una propuesta: qué se mueve, adónde y qué se queda. Puedes desmarcar lo que quieras, y nada se toca hasta que aceptas.

- **Reglas por carpeta**, según extensión, texto en el nombre, antigüedad o tamaño. Si un archivo encaja en varias, manda la de más arriba.
- **Destinos con fecha o tipo**, usando `{año}`, `{mes}` y `{ext}`. Por ejemplo, `Imágenes/{año}`.
- **Reglas de fábrica** para imágenes, capturas, vídeos, documentos, instaladores, comprimidos y más. Se pueden cambiar, apagar o borrar.
- **Copias idénticas a la cuarentena**, comparando el contenido y no solo el nombre.
- **Proyectos y programas intactos.** Una carpeta con `.git`, `package.json` o archivos `.dll`, por ejemplo, no se desmonta.

### Orden automático

![Reglas de una carpeta, con el auto ordenado y el botón para dejarla como estaba](docs/rules.png)

Se activa carpeta a carpeta. ReFile sigue junto al reloj sin ventana, con unos 9 MB de memoria, y puede iniciarse con Windows.

| Qué ha llegado | Cuánto espera sin cambios |
|---|---|
| Una descarga que el navegador ha terminado | 1 segundo |
| Un archivo que aparece completo | 3 segundos |
| Un archivo que se ha visto crecer | 10 segundos |

Hay que sumar hasta medio segundo, que es cada cuánto mira. Si no estás mirando ReFile, te avisa una notificación de Windows con botón para deshacer. Un archivo que otro programa esté escribiendo no se toca. Tampoco lo que ya había en la carpeta al activarlo ni lo que tú devuelvas a su sitio.

### Volver atrás

- **Desde las reglas de cada carpeta.** Con un botón queda como antes de ordenarla, o solo como antes de la última vez, aunque hayas cerrado el programa.
- **Copia previa en otro disco**, opcional y comprobada antes de mover nada.
- **Cuarentena.** Lo que sobra se aparta en vez de borrarse. Al vaciarla va a la papelera de Windows.
- **Preparado para un corte de luz.** El plan se guarda en disco antes del primer movimiento.

### Explorador

![Cuadrícula con miniaturas y panel de detalles](docs/grid.png)

- Pestañas que se duplican, se reordenan, se reabren y se recuerdan de una vez a otra.
- Dos paneles para copiar o mover de un lado al otro.
- Vista de detalles y cuadrícula con miniaturas, panel de detalles y vista previa con la barra espaciadora.
- Filtro inmediato al escribir y búsqueda en subcarpetas con Intro.
- Cambio de varios nombres a la vez: se hacen todos o ninguno.
- Copiar, cortar y pegar compatible con el Explorador.
- Si un nombre ya existe al pegar, eliges: conservar ambos, reemplazar u omitir. Las carpetas se pueden juntar, y lo reemplazado va a la papelera.
- Arrastrar archivos desde y hacia otros programas.
- Deshacer y rehacer, incluido lo que reemplazas o mandas a la papelera.
- Carpetas ancladas, tema de Windows, claro u oscuro, y terminal en la carpeta actual.
- En castellano y en inglés.

### En lugar del Explorador

En Ajustes › General puedes hacer que Windows abra con ReFile las carpetas, Win+E, la papelera y «Este equipo». Viene apagado y solo está en la versión instalada. El Explorador no se toca: al apagarlo o desinstalar ReFile, todo vuelve a él. Para que se abran al momento, ReFile guarda una ventana preparada, que ocupa unos 70 MB en vez de los 9 de siempre.

Las ventanas Abrir y Guardar de otros programas siguen siendo las de Windows, y el Panel de control se abre en el Explorador.

### Papelera

Borrar siempre envía a la papelera de Windows. Desde ReFile puedes verla, devolver cada cosa a su sitio, borrar lo que elijas o vaciarla entera. Es lo único que borra para siempre, y pide confirmación.

### Comprimidos como carpetas

| Formato | Abrir y extraer | Cambiar por dentro | Crear |
|---|:---:|:---:|:---:|
| ZIP, 7z | Sí | Sí | Sí |
| RAR | Sí | No | No |
| TAR, y con gz, xz, bz2 o zst | Sí | No | No |
| ISO | Sí, como disco de solo lectura | No | No |

Admite comprimidos con contraseña y en varias partes. Al cambiar un ZIP o un 7z, la versión anterior va a la papelera.

### Formatear un disco

- **Formatear discos** internos y externos en NTFS, exFAT o FAT32. Hay que escribir el nombre del disco, y el de Windows nunca se puede elegir.
- **Copia previa del disco entero** en otro, comprobada archivo por archivo. Si falla uno, no se formatea. Se devuelve desde Puntos de restauración.
- **Formatear no tiene vuelta atrás.** Borra el disco entero sin pasar por la papelera. Haz la copia previa si dudas.

<table>
  <tr><td width="50%"><img src="docs/format.png" alt="Formatear un disco"><br><sub>Formatear un disco</sub></td><td width="50%"><img src="docs/restore-points.png" alt="Copias de discos en Puntos de restauración"><br><sub>Copias de discos en Puntos de restauración</sub></td></tr>
</table>

### Apariencia y canales

- **Ventana translúcida**, con la transparencia que elijas o ninguna.
- **Dos canales de actualización**, en Ajustes › Actualizaciones. El estable trae solo versiones probadas del todo. El experimental trae antes lo nuevo, sin terminar: puede fallar. Esas versiones están en [Releases](https://github.com/DannyGT97/ReFile/releases) como «Pre-release».

<table>
  <tr><td width="50%"><img src="docs/appearance.png" alt="Transparencia y tema en Apariencia"><br><sub>Transparencia y tema en Apariencia</sub></td><td width="50%"><img src="docs/updates.png" alt="Canales en Actualizaciones"><br><sub>Canales en Actualizaciones</sub></td></tr>
</table>

### Uso del disco

![Mapa de colores con lo que ocupa cada carpeta](docs/disk-usage.png)

- Mapa por tipo de archivo, con listas de contenido, archivos más grandes y tipos.
- Se actualiza solo cuando borras o instalas algo.
- Busca repetidos de más de 64 KB y te deja elegir cuáles van a la papelera.

### Actualizaciones

En Ajustes, ReFile busca una vez al día si hay una versión nueva en las releases de este repositorio y la descarga. Se instala sola cuando la ventana está cerrada y no hay nada en marcha; si la tienes abierta, te avisa y decides tú cuándo.

Solo acepta descargas con la firma de quien publica ReFile y de la versión anunciada. Si no coinciden, las descarta. Puedes apagarlo y buscar solo cuando quieras.

## Atajos

| Teclas | Acción |
|---|---|
| `Ctrl+T`, `Ctrl+W` | Abrir o cerrar pestaña |
| `Ctrl+Mayús+D`, `Ctrl+Mayús+T` | Duplicar pestaña o reabrir la última cerrada |
| `Ctrl+Tab`, `Ctrl+1` a `Ctrl+9` | Cambiar de pestaña |
| `F3`, `F6` | Dividir en dos paneles o pasar al otro |
| `Ctrl+L`, `Ctrl+F` | Escribir una ruta o filtrar |
| `Alt+←`, `Alt+→`, `Alt+↑` | Atrás, adelante o carpeta superior |
| `Espacio`, `F2`, `Supr` | Vista previa, cambiar nombre o papelera |
| `Ctrl+Mayús+N` | Carpeta nueva |
| `Ctrl+Z`, `Ctrl+Y` | Deshacer o rehacer |
| `F5` | Actualizar |

## Límites

- Solo ordena carpetas de discos locales con formato **NTFS**, porque la vuelta atrás depende de él. En los demás funciona como explorador.
- Se niega a ordenar las carpetas de Windows, las de los programas y la raíz de tu usuario.
- `{año}` y `{mes}` salen de la fecha de modificación, no de la fecha en que se hizo la foto.
- Un punto de restauración no sustituye a una copia de seguridad: si falla el disco y no hiciste la copia previa en otro, no hay de dónde recuperar.

## Seguridad

- Un comprimido no puede escribir fuera de su carpeta, ni colar enlaces, ni ocupar más de lo que declara.
- Lo extraído, y lo copiado desde una ISO descargada, conserva la marca de «descargado de internet» con la que Windows avisa antes de abrirlo.
- ReFile solo carga librerías y programas de Windows por su ruta, aunque haya otros con el mismo nombre en su carpeta.
- No se pinta el icono de un acceso directo si para verlo hay que llamar a otro equipo.
- Las actualizaciones solo se aceptan con la firma del autor.

Si encuentras un fallo de seguridad, abre una [incidencia](https://github.com/DannyGT97/ReFile/issues) que solo diga que lo has encontrado, sin detalles, y te diré cómo contármelo en privado.

## Si algo falla

ReFile guarda un registro de errores solo en tu PC. Lo abres en Ajustes › Acerca de › «Abrir registro». Puede contener nombres de tus archivos: revísalo antes de adjuntarlo a una [incidencia](https://github.com/DannyGT97/ReFile/issues).

Si alguna vez Windows no abre las carpetas, por ejemplo porque un antivirus ha borrado ReFile con la opción de sustituir al Explorador activada, esta orden de PowerShell se las devuelve:

```powershell
Remove-Item -Recurse -ErrorAction SilentlyContinue "HKCU:\Software\Classes\Folder\shell\open", "HKCU:\Software\Classes\Folder\shell\explore", "HKCU:\Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow", "HKCU:\Software\Classes\CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\shell\open", "HKCU:\Software\Classes\CLSID\{20D04FE0-3AEA-1069-A2D8-08002B30309D}\shell\open"
```

## Compilar

Necesitas Windows 11, [Rust](https://rustup.rs) y las herramientas de C++ de Visual Studio.

```powershell
cargo build --release -p refile --features tauri/custom-protocol
```

El programa queda en `target\release\refile.exe`. Compilar ocupa varios GB; `.\limpiar.ps1` borra todo menos el programa. Para pasar las pruebas:

```powershell
cargo test --workspace
```

## Cómo está hecho

| Carpeta | Contenido |
|---|---|
| `core/` | El motor en Rust: ordenar, restaurar, copiar, comprimidos y uso del disco. No depende de la ventana |
| `app/` | La aplicación, con [Tauri 2](https://tauri.app) |
| `ui/` | La interfaz en HTML, CSS y JavaScript, sin dependencias. El inglés está en `en.js` |
| `pruebas/` | Comprobación de la traducción y ensayo del instalador |

La interfaz está inspirada en [RustyFiles](https://github.com/gelenmedya/rustyfiles). ReFile es un proyecto aparte.

## Licencia

© 2026 [DannyGT97](https://github.com/DannyGT97). ReFile es software libre con licencia [GPL v3](LICENSE) y los términos adicionales de [NOTICE](NOTICE).

Puedes usarlo, modificarlo y repartirlo. Si repartes ReFile o algo basado en él, tienes que:

- publicar el código con la misma licencia;
- indicar que es una versión modificada, si la has cambiado;
- conservar esta mención en el código y en los avisos legales que muestre el programa:

> Basado en ReFile, de DannyGT97 (https://github.com/DannyGT97/ReFile)
