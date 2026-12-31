<#
Borra lo que deja compilar, que llega a ocupar decenas de GB. Se queda el programa
(target\release\refile.exe) y lo preparado para publicar (target\publicar).

    .\limpiar.ps1

La siguiente compilación empieza de cero y tarda unos minutos.
#>
$ErrorActionPreference = "Stop"
$target = Join-Path $PSScriptRoot "target"
if (-not (Test-Path -LiteralPath "$PSScriptRoot\Cargo.toml")) { throw "Esto no es la carpeta del proyecto" }
if (-not (Test-Path -LiteralPath $target)) { Write-Host "No hay nada que limpiar"; return }
if (Get-Process cargo, rustc -ErrorAction SilentlyContinue) { throw "Se está compilando algo. Espera a que termine" }

function Get-Size { [long](Get-ChildItem -LiteralPath $target -Recurse -File -Force -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum }
$antes = Get-Size
$sobra = @(Get-ChildItem -LiteralPath $target -Force | Where-Object { $_.Name -notin "release", "publicar" })
if (Test-Path -LiteralPath "$target\release") {
    $sobra += @(Get-ChildItem -LiteralPath "$target\release" -Force | Where-Object { $_.Name -ne "refile.exe" })
}
foreach ($cosa in $sobra) {
    # Una versión anterior que siga abierta no se deja borrar: se queda para la próxima.
    try { Remove-Item -LiteralPath $cosa.FullName -Recurse -Force -Confirm:$false } catch { Write-Host "Se queda $($cosa.Name): está en uso" }
}
$ahora = Get-Size
Write-Host ("Liberados {0:N1} GB. Quedan {1:N0} MB" -f (($antes - $ahora) / 1GB), ($ahora / 1MB))
