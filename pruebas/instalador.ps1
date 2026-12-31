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
function Confirm-That([string]$what, [bool]$ok) {
    if (-not $ok) { throw "MAL   $what" }
    Write-Host "ok    $what"
}

# Antes de abrirlo por primera vez: así se puede mirar qué enseña la ventana.
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=9555"
$env:WEBVIEW2_USER_DATA_FOLDER = "$env:TEMP\refile-web"
Start-Process $Instalador -ArgumentList "/S" -Wait
Confirm-That "se instala sin preguntar" (Test-Path "$carpeta\refile.exe")

$app = Start-Process "$carpeta\refile.exe" -PassThru
Start-Sleep 15
Confirm-That "sigue abierto" (-not $app.HasExited)
Write-Host "      al abrirlo: $(node "$PSScriptRoot\ventana.mjs" 9555)"
Confirm-That "crea sus datos" (Test-Path "$datos\registro.txt")
$registro = Get-Content "$datos\registro.txt" -Raw
Write-Host $registro
Confirm-That "sin fallos en el registro" (-not $registro.Contains("FALLO"))
Stop-Process -Id $app.Id -Force
Start-Sleep 2

# ── En lugar del Explorador ──
$shell = New-Object -ComObject Shell.Application
function Get-Explorers { @($shell.Windows() | ForEach-Object { try { $_.LocationURL + "|" + $_.LocationName } catch {} }) }
function Close-All {
    Get-Process refile, msedgewebview2 -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    @($shell.Windows()) | ForEach-Object { try { $_.Quit() } catch {} }
    Start-Sleep 2
}
function Get-Shown {
    $v = (node "$PSScriptRoot\ventana.mjs" 9555) -join " "
    Get-CimInstance Win32_Process -Filter "Name='refile.exe'" | ForEach-Object { Write-Host "      en marcha: $($_.CommandLine)" }
    Get-Process refile -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "      ventana: $($_.MainWindowHandle) «$($_.MainWindowTitle)»" }
    Write-Host "      procesos web: $(@(Get-Process msedgewebview2 -ErrorAction SilentlyContinue).Count); puerto: $((Get-NetTCPConnection -LocalPort 9555 -State Listen -ErrorAction SilentlyContinue).OwningProcess)"
    Write-Host "      Explorador: $((Get-Explorers) -join '; ')"
    $v
}
$orden = "HKCU:\Software\Classes\Folder\shell\open\command"
Add-Type -Namespace Prueba -Name Shell -MemberDefinition @"
[DllImport("shell32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr ILCreateFromPathW(string path);
[DllImport("shell32.dll")] public static extern int SHOpenFolderAndSelectItems(IntPtr folder, uint n, IntPtr items, uint flags);
"@

Confirm-That "apagado de serie" (-not (Test-Path $orden))
$p = Start-Process "$carpeta\refile.exe" -ArgumentList "--carpetas", "si" -PassThru -Wait
Confirm-That "se enciende" ($p.ExitCode -eq 0 -and (Get-Item $orden).GetValue("") -eq "`"$carpeta\refile.exe`" `"%1`"")

Close-All
Start-Process "C:\Windows"
$v = Get-Shown; Write-Host "      carpeta: $v"
Confirm-That "una carpeta se abre en ReFile" ($v -like "*Windows*")
Confirm-That "y no en el Explorador" ((Get-Explorers).Count -eq 0)

Close-All
Start-Process "C:\"
$v = Get-Shown; Write-Host "      disco: $v"
Confirm-That "la raíz de un disco también" ($v -like "*C:*")

Close-All
[void][Prueba.Shell]::SHOpenFolderAndSelectItems([Prueba.Shell]::ILCreateFromPathW("C:\Windows\win.ini"), 0, [IntPtr]::Zero, 0)
$v = Get-Shown; Write-Host "      «mostrar en carpeta»: $v | Explorador: $(Get-Explorers)"

Close-All
Start-Process "explorer.exe" "shell:::{52205fd8-5dfb-447d-801a-d0b52f2e83e1}"
$v = Get-Shown; Write-Host "      Win+E: $v | Explorador: $(Get-Explorers)"

Close-All
Start-Process "shell:ControlPanelFolder"
Start-Sleep 6
$e = Get-Explorers; Write-Host "      Panel de control: $e"
Confirm-That "el Panel de control sigue en el Explorador" ($e.Count -ge 1)

Close-All
# El desinstalador sigue desde una copia temporal: se espera a que acabe.
Start-Process "$carpeta\uninstall.exe" -ArgumentList "/S" -Wait
for ($i = 0; $i -lt 30 -and (Test-Path "$carpeta\refile.exe"); $i++) { Start-Sleep 1 }
Confirm-That "se desinstala" (-not (Test-Path "$carpeta\refile.exe"))
Confirm-That "y conserva los datos" (Test-Path $datos)

Confirm-That "al desinstalar, las claves se quitan" (-not (Test-Path $orden) -and -not (Test-Path "HKCU:\Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow"))
Start-Process "C:\Windows"
Start-Sleep 6
$e = Get-Explorers; Write-Host "      tras desinstalar: $e"
Confirm-That "y las carpetas vuelven al Explorador" ($e -like "*Windows*")
