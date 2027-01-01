<#
Pone en tu ReFile instalado la última versión de prueba, sin asistente ni ventanas, y lo vuelve a abrir.
Tus ajustes, reglas y puntos de restauración no se tocan. No pasa por GitHub.

    .\probar.ps1             la última versión de prueba (target\publicar\prueba)
    .\probar.ps1 -Volver     la última publicada que haya en target\publicar
#>
param([switch]$Volver, [string]$Instalador)
$ErrorActionPreference = "Stop"
$base = "$PSScriptRoot\target\publicar"
if (-not $Instalador) {
    $Instalador = if ($Volver) {
        Get-ChildItem $base -Directory -Filter "v*" -ErrorAction SilentlyContinue | Where-Object Name -match "^v[\d.]+$" | Sort-Object { [version]$_.Name.Substring(1) } -Descending | ForEach-Object { "$($_.FullName)\ReFile-installer.exe" } | Where-Object { Test-Path $_ } | Select-Object -First 1
    } else { "$base\prueba\ReFile-installer-prueba.exe" }
}
if (-not $Instalador -or -not (Test-Path -LiteralPath $Instalador)) { throw "No hay ningún instalador preparado" }
$exe = "$env:LOCALAPPDATA\ReFile\refile.exe"
$antes = if (Test-Path $exe) { (Get-Item $exe).VersionInfo.ProductVersion } else { "ninguna" }
# El instalador cierra el que esté abierto. /R lo vuelve a abrir, como cuando se actualiza solo.
# Sin -Wait: esperaría también a ese ReFile, o sea, a que lo cerraras.
$p = Start-Process $Instalador -ArgumentList "/S", "/R" -PassThru
if (-not $p.WaitForExit(120000)) { throw "El instalador no acaba" }
if (-not (Test-Path $exe)) { throw "No se ha instalado" }
Write-Host "ReFile: de $antes a $((Get-Item $exe).VersionInfo.ProductVersion), del $((Get-Item $exe).LastWriteTime.ToString('dd/MM HH:mm'))"
