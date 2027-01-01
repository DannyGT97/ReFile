<#
Formatea de verdad un USB de este PC, por el mismo camino que el programa. BORRA TODO LO QUE TENGA.
Hay que decirle cuál con su identificador exacto, que sale con: (Get-Volume -DriveLetter F).Path
    .\pruebas\usb.ps1 -Volumen '\\?\Volume{...}\' -Prueba <test.exe> -Exe <refile.exe> -Salida <registro.txt> [-Completo] [-Copia <carpeta>]
Sin permisos, hace uno rápido y Windows los pide, como al usuario. Abierto como administrador, los hace todos seguidos.
#>
param([Parameter(Mandatory)][string]$Volumen, [Parameter(Mandatory)][string]$Prueba, [Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Salida, [string]$Copia, [switch]$Completo)
$ErrorActionPreference = "Continue"
function Write-Log([string]$t) { Add-Content -LiteralPath $Salida -Value $t -Encoding utf8; Write-Host $t }
$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
Write-Log "administrador: $admin"
$env:REFILE_USB = $Volumen; $env:REFILE_EXE = $Exe
$pasos = if (-not $admin) { , @{ que = "NTFS rápido, con copia y pidiendo permiso"; FS = "NTFS"; NOMBRE = "Prueba ñ"; COPIA = $Copia; CAMBIADO = "1" } }
else {
    @{ que = "exFAT rápido"; FS = "exFAT"; NOMBRE = "FOTOS" }
    @{ que = "FAT32 sin nombre"; FS = "FAT32"; NOMBRE = "" }
    if ($Completo) { @{ que = "NTFS completo"; FS = "NTFS"; NOMBRE = "ENTERO"; COMPLETO = "1" } }
    @{ que = "FAT32, como estaba"; FS = "FAT32"; NOMBRE = "USB DISK" }
}
foreach ($p in $pasos) {
    foreach ($k in "FS", "NOMBRE", "COMPLETO", "COPIA", "CAMBIADO") { if ($p[$k]) { Set-Item "env:$k" $p[$k] } else { Remove-Item "env:$k" -ErrorAction SilentlyContinue } }
    Write-Log "── $($p.que)"
    $s = (& $Prueba "format::tests::formatear_este_usb" --exact --ignored --nocapture 2>&1 | Out-String)
    $s -split "`n" | Where-Object { $_ -match "copia:|cambiado:|hecho en|devueltos|panicked|called|left:|right:|no es un|queda" } | ForEach-Object { Write-Log "      $($_.Trim())" }
    if ($s -match "1 passed") { Write-Log "ok    $($p.que)" } else { Write-Log "MAL   $($p.que)"; Write-Log $s; break } # a la primera que falle, no se sigue
}
Write-Log "FIN"
