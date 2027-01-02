<#
Instala ReFile, lo abre, comprueba que sigue en pie y lo desinstala.
Solo para un Windows de usar y tirar: escribe en la cuenta que lo ejecuta.
#>
param([Parameter(Mandatory)][string]$Instalador, [switch]$AquiMismo)
$ErrorActionPreference = "Stop"
$limpio = $env:GITHUB_ACTIONS -eq "true" -or $env:USERNAME -eq "WDAGUtilityAccount"
if (-not $limpio -and -not $AquiMismo) { throw "Esto no parece un Windows de pruebas. Si quieres hacerlo aquí de verdad, añade -AquiMismo" }

$carpeta = "$env:LOCALAPPDATA\ReFile"
$datos = "$env:LOCALAPPDATA\ReFile-datos"
$fallos = 0
# Sigue aunque algo falle: cada ensayo cuesta minutos y conviene verlo todo.
function Confirm-That([string]$what, [bool]$ok) {
    if ($ok) { Write-Host "ok    $what" } else { Write-Host "MAL   $what"; $script:fallos++ }
}

Start-Process $Instalador -ArgumentList "/S" -Wait
Confirm-That "se instala sin preguntar" (Test-Path "$carpeta\refile.exe")

$app = Start-Process "$carpeta\refile.exe" -PassThru
Start-Sleep 15
Confirm-That "sigue abierto" (-not $app.HasExited)
Write-Host "      al abrirlo: $(& "$PSScriptRoot\ventana.ps1" -Id $app.Id)"
Confirm-That "crea sus datos" (Test-Path "$datos\registro.txt")
$registro = Get-Content "$datos\registro.txt" -Raw
Write-Host $registro
Confirm-That "sin fallos en el registro" (-not $registro.Contains("FALLO"))
Stop-Process -Id $app.Id -Force
Start-Sleep 2

# ── En lugar del Explorador ──
$shell = New-Object -ComObject Shell.Application
# ReFile se apunta un momento en esa misma lista para saber qué archivo marcar: esa sale vacía y no cuenta.
function Get-Explorers { @($shell.Windows() | ForEach-Object { try { $_.LocationURL + "|" + $_.LocationName } catch {} } | Where-Object { $_ -notin "|", "|ReFile" }) }
function Close-All {
    Get-Process refile, msedgewebview2 -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    @($shell.Windows()) | ForEach-Object { try { $_.Quit() } catch {} }
    Start-Sleep 2
}
# Lo que enseña ReFile, esperando a que sea lo que toca.
function Get-Shown([string]$until) {
    for ($i = 0; $i -lt 40; $i++) {
        $p = Get-Process refile -ErrorAction SilentlyContinue | Where-Object MainWindowHandle -ne 0 | Select-Object -First 1
        if ($p) { break }
        Start-Sleep -Milliseconds 500
    }
    if (-not $p) { return "ReFile no tiene ventana" }
    & "$PSScriptRoot\ventana.ps1" -Id $p.Id -Hasta $until
}
$orden = "HKCU:\Software\Classes\Folder\shell\open\command"
Add-Type -Namespace Prueba -Name Shell -MemberDefinition @"
[DllImport("shell32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr ILCreateFromPathW(string path);
[DllImport("shell32.dll")] public static extern int SHOpenFolderAndSelectItems(IntPtr folder, uint n, IntPtr items, uint flags);
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
[DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr w, int what, out int value, int size);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr w);
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
"@

Confirm-That "apagado de serie" (-not (Test-Path $orden))
$p = Start-Process "$carpeta\refile.exe" -ArgumentList "--carpetas", "si" -PassThru -Wait
Confirm-That "se enciende" ($p.ExitCode -eq 0 -and (Get-Item $orden).GetValue("") -eq "`"$carpeta\refile.exe`" `"%1`"")
$recados = "HKCU:\Software\Classes\CLSID\{B7D0A3C2-5E0F-4B0B-9C52-7E1C6A9E4F10}"
Confirm-That "Windows sabe a quién dar los recados" ((Get-Item $orden).GetValue("DelegateExecute") -eq "{B7D0A3C2-5E0F-4B0B-9C52-7E1C6A9E4F10}" -and (Get-Item "$recados\LocalServer32").GetValue("") -like "*refile.exe*--recados")
# Las versiones anteriores lo dejaban vacío: al arrancar la nueva se pone al día solo.
Set-ItemProperty $orden DelegateExecute ""; Remove-Item $recados -Recurse
$p = Start-Process "$carpeta\refile.exe" -ArgumentList "--segundo-plano" -PassThru; Start-Sleep 5
Confirm-That "quien viene de una versión anterior pasa a la nueva" ((Get-Item $orden).GetValue("DelegateExecute") -ne "" -and (Test-Path $recados))
$antes = @(Get-Process refile).Count
1..3 | ForEach-Object { New-Item -ItemType Directory -Force "$env:TEMP\recado $_" | Out-Null }
$nuevos = 0; foreach ($n in 1..3) { $t = [Diagnostics.Stopwatch]::StartNew(); Start-Process "$env:TEMP\recado $n"; $ms = $t.ElapsedMilliseconds; 1..15 | ForEach-Object { $nuevos = [Math]::Max($nuevos, @(Get-Process refile -ErrorAction SilentlyContinue).Count - $antes); Start-Sleep -Milliseconds 15 }; Write-Host "      recado ${n}: Windows lo da por hecho en $ms ms" }
Confirm-That "abrir carpetas no arranca otro ReFile" ($nuevos -eq 0)

Close-All
Start-Process "C:\Windows"
$es = '*`[Windows *`]*>>*assembly*'
$v = Get-Shown $es; Write-Host "      carpeta: $v"
Confirm-That "una carpeta se abre en ReFile" ($v -like $es)
# Con ReFile cerrado lo arranca Windows: no puede aparecer nada que no se haya pedido.
Confirm-That "y sin pestañas de más" ($v -notlike "*Home *")
Confirm-That "y no en el Explorador" ((Get-Explorers).Count -eq 0)
Write-Host "      Explorador: $((Get-Explorers) -join '; ')"
# Nace tapada mientras pinta (14 = DWMWA_CLOAKED): hay que ver que se destapa y coge el foco.
$w = (Get-Process refile | Where-Object MainWindowHandle -ne 0 | Select-Object -First 1).MainWindowHandle
$tapada = 1; [void][Prueba.Shell]::DwmGetWindowAttribute($w, 14, [ref]$tapada, 4)
Confirm-That "la ventana se ve" ($tapada -eq 0 -and [Prueba.Shell]::IsWindowVisible($w))
Write-Host "      delante: $([Prueba.Shell]::GetForegroundWindow() -eq $w)"

Close-All
Start-Process "C:\"
$es = '*`[*C:*`]*>>*Program Files*'
$v = Get-Shown $es; Write-Host "      disco: $v"
Confirm-That "la raíz de un disco también" ($v -like $es)

# «Mostrar en carpeta» de otros programas: con ReFile cerrado y, después, con él abierto.
$es = '*`[win.ini *'
# «a medias»: lo matan antes de que se borre de la lista de Windows, que se queda con una ventana muerta.
foreach ($caso in "cerrado", "abierto", "a medias") {
    if ($caso -eq "abierto") { Start-Process "C:\"; Start-Sleep 6 }
    elseif ($caso -eq "cerrado") { Start-Sleep 5; Close-All }
    else { Close-All; Start-Process "C:\Windows"; Start-Sleep 2; Close-All }
    $t = [Diagnostics.Stopwatch]::StartNew()
    [void][Prueba.Shell]::SHOpenFolderAndSelectItems([Prueba.Shell]::ILCreateFromPathW("C:\Windows\win.ini"), 0, [IntPtr]::Zero, 0)
    Write-Host "      Windows lo da por hecho en $($t.ElapsedMilliseconds) ms"
    $v = Get-Shown $es
    if ($v -notlike $es) {
        Write-Host "      $v"
        Get-CimInstance Win32_Process -Filter "Name='refile.exe'" | ForEach-Object { Write-Host "      en marcha: $($_.CommandLine)" }
    }
    Confirm-That "«mostrar en carpeta» marca el archivo ($caso)" ($v -like $es -and (Get-Explorers).Count -eq 0)
}

Close-All
# Las teclas de verdad: abrir ese sitio por su nombre no pasa por la misma orden.
Write-Host "      escritorio en marcha: $(@(Get-Process explorer -ErrorAction SilentlyContinue).Count)"
foreach ($k in @(0x5B, 0), @(0x45, 0), @(0x45, 2), @(0x5B, 2)) { [Prueba.Shell]::keybd_event($k[0], 0, $k[1], [UIntPtr]::Zero); Start-Sleep -Milliseconds 80 }
$es = '*`[Home *'
$v = Get-Shown $es; Write-Host "      Win+E: $v"
Confirm-That "Win+E abre ReFile" ($v -like $es -and (Get-Explorers).Count -eq 0)

Close-All
Start-Process "shell:ControlPanelFolder"
Start-Sleep 6
$e = Get-Explorers; Write-Host "      Panel de control: $e"
Confirm-That "el Panel de control sigue en el Explorador" ($e.Count -ge 1)

Close-All
# Poner otra versión encima con el programa abierto, como hace probar.ps1: sin preguntar, y vuelve a abrirse.
Start-Process "$carpeta\refile.exe"; Start-Sleep 5
$viejo = (Get-Process refile | Select-Object -First 1).Id; $ajustes = Get-Content "$datos\ajustes.json" -Raw -ErrorAction SilentlyContinue
& "$PSScriptRoot\..\probar.ps1" -Instalador $Instalador
for ($i = 0; $i -lt 20 -and -not (Get-Process refile -ErrorAction SilentlyContinue | Where-Object Id -ne $viejo); $i++) { Start-Sleep 1 }
Confirm-That "se actualiza abierto, sin preguntar, y vuelve" ((Get-Process refile -ErrorAction SilentlyContinue | Where-Object Id -ne $viejo) -and -not (Get-Process -Id $viejo -ErrorAction SilentlyContinue))
Confirm-That "y las carpetas se siguen abriendo con él" (Test-Path $orden)
# De una de prueba a la publicada, que es anterior (probar.ps1 -Volver): tiene que abrir bien con los mismos datos.
$publicada = "$env:TEMP\publicada.exe"
$antes = (Get-Item "$carpeta\refile.exe").VersionInfo.ProductVersion
# La última estable que no sea esta misma: si se publica mientras corre la prueba, «la última» ya es la que se prueba.
$otra = (Invoke-RestMethod "https://api.github.com/repos/DannyGT97/ReFile/releases?per_page=30") | Where-Object { -not $_.prerelease -and $_.tag_name -ne "v$antes" } | Select-Object -First 1
Invoke-WebRequest "https://github.com/DannyGT97/ReFile/releases/download/$($otra.tag_name)/ReFile-installer.exe" -OutFile $publicada
& "$PSScriptRoot\..\probar.ps1" -Instalador $publicada; Start-Sleep 12
$ahora = (Get-Item "$carpeta\refile.exe").VersionInfo.ProductVersion
Confirm-That "se puede volver a la publicada ($antes a $ahora)" ($ahora -ne $antes -and (Get-Process refile -ErrorAction SilentlyContinue))
Confirm-That "sin fallos al volver" (-not (Get-Content "$datos\registro.txt" -Raw).Contains("FALLO"))
# Aquí está puesta la publicada: se actualiza como lo hace ReFile solo, con un icono anclado a la barra de tareas.
$anclados = "$env:APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"; New-Item -ItemType Directory -Force $anclados | Out-Null
$icono = "$anclados\ReFile.lnk"; Copy-Item "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\ReFile.lnk" $icono -Force
$lnk = New-Object -ComObject WScript.Shell
$carpetas = (Get-Item $orden).GetValue("")
$p = Start-Process $Instalador -ArgumentList "/S", "/R", "/UPDATE" -PassThru; [void]$p.WaitForExit(120000); Start-Sleep 6
Confirm-That "se actualiza como lo hace ReFile solo" ((Get-Item "$carpeta\refile.exe").VersionInfo.ProductVersion -eq $antes)
$a = if (Test-Path $icono) { $lnk.CreateShortcut($icono).TargetPath } else { "no está" }; Write-Host "      icono anclado: $a"
Confirm-That "el icono anclado sigue y abre el instalado" ($a -eq "$carpeta\refile.exe" -and (Test-Path $a))
Confirm-That "y las carpetas siguen igual" ((Get-Item $orden -ErrorAction SilentlyContinue).GetValue("") -eq $carpetas)
& "$PSScriptRoot\..\probar.ps1" -Instalador $Instalador
Confirm-That "y otra vez a la de prueba" ((Get-Item "$carpeta\refile.exe").VersionInfo.ProductVersion -eq $antes)
Close-All
# El desinstalador sigue desde una copia temporal: se espera a que acabe.
Start-Process "$carpeta\uninstall.exe" -ArgumentList "/S" -Wait
for ($i = 0; $i -lt 30 -and (Test-Path "$carpeta\refile.exe"); $i++) { Start-Sleep 1 }
Confirm-That "se desinstala" (-not (Test-Path "$carpeta\refile.exe"))
Confirm-That "y conserva los datos" (Test-Path $datos)

Confirm-That "al desinstalar, las claves se quitan" (-not (Test-Path $recados) -and -not (Test-Path $orden) -and -not (Test-Path "HKCU:\Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow"))
Start-Process "C:\Windows"
Start-Sleep 6
$e = Get-Explorers; Write-Host "      tras desinstalar: $e"
Confirm-That "y las carpetas vuelven al Explorador" ($e -like "*Windows*")
if ($fallos) { throw "$fallos comprobaciones mal" }
