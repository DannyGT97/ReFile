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

Start-Process $Instalador -ArgumentList "/S" -Wait
Confirm-That "se instala sin preguntar" (Test-Path "$carpeta\refile.exe")

$app = Start-Process "$carpeta\refile.exe" -PassThru
Start-Sleep 15
Confirm-That "sigue abierto" (-not $app.HasExited)
Confirm-That "crea sus datos" (Test-Path "$datos\registro.txt")
$registro = Get-Content "$datos\registro.txt" -Raw
Write-Host $registro
Confirm-That "sin fallos en el registro" (-not $registro.Contains("FALLO"))
Stop-Process -Id $app.Id -Force
Start-Sleep 2

# El desinstalador sigue desde una copia temporal: se espera a que acabe.
Start-Process "$carpeta\uninstall.exe" -ArgumentList "/S" -Wait
for ($i = 0; $i -lt 30 -and (Test-Path "$carpeta\refile.exe"); $i++) { Start-Sleep 1 }
Confirm-That "se desinstala" (-not (Test-Path "$carpeta\refile.exe"))
Confirm-That "y conserva los datos" (Test-Path $datos)
