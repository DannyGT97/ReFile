<#
Formatea de verdad, pero solo un disco virtual que crea aquí mismo y solo en el Windows de usar y tirar de
GitHub. En cualquier otro sitio se niega.
#>
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { throw "Esto formatea discos: solo se ejecuta en GitHub" }
$vhd = "$env:TEMP\refile-virtual.vhdx"
"create vdisk file=`"$vhd`" maximum=1500 type=expandable", "select vdisk file=`"$vhd`"", "attach vdisk" | Set-Content "$env:TEMP\crear.txt" -Encoding ascii
diskpart /s "$env:TEMP\crear.txt" | Out-Host
Start-Sleep 3
$disco = Get-Disk | Where-Object { $_.Location -eq $vhd -or $_.FriendlyName -like "*Virtual Disk*" -and $_.Size -lt 2GB } | Select-Object -First 1
if (-not $disco) { Get-Disk | Out-Host; throw "No aparece el disco virtual" }
$disco | Initialize-Disk -PartitionStyle GPT
$disco | New-Partition -UseMaximumSize -DriveLetter V | Format-Volume -FileSystem NTFS -NewFileSystemLabel ANTES | Out-Null
$env:REFILE_DISCO_VIRTUAL = "V"
$mal = 0
function Test-Formato([string]$que, [hashtable]$con) {
    Write-Host "── $que"
    Set-Content V:\antes.txt "algo"
    foreach ($k in "FS", "NOMBRE", "COMPLETO", "EN_USO", "REFILE_EXE") { Remove-Item "env:$k" -ErrorAction SilentlyContinue }
    foreach ($k in $con.Keys) { Set-Item "env:$k" $con[$k] }
    $s = cargo test -p refile --bin refile formatear_de_verdad -- --ignored --nocapture 2>&1 | Out-String
    $s -split "`n" | Where-Object { $_ -match "hecho en|en uso|panicked|called|left:|right:|Windows:|test result" } | ForEach-Object { Write-Host "      $($_.Trim())" }
    if ($LASTEXITCODE -eq 0 -and $s -match "1 passed") { Write-Host "ok    $que" } else { Write-Host "MAL   $que"; $script:mal++; $s -split "`n" | Select-Object -Last 25 | ForEach-Object { Write-Host "        $($_.TrimEnd())" } }
}
$exe = (Resolve-Path target\debug\refile.exe).Path
Test-Formato "exFAT rápido" @{ FS = "exFAT"; NOMBRE = "FOTOS" }
Test-Formato "NTFS rápido, pidiendo permiso a Windows" @{ FS = "NTFS"; NOMBRE = "Mis cosas de ñandú"; REFILE_EXE = $exe }
Test-Formato "FAT32 rápido" @{ FS = "FAT32"; NOMBRE = "" }
Test-Formato "exFAT completo" @{ FS = "exFAT"; NOMBRE = "ENTERO"; COMPLETO = "1" }
Test-Formato "NTFS completo" @{ FS = "NTFS"; NOMBRE = "ENTERO"; COMPLETO = "1" }
Write-Host "── el de Windows, NTFS completo"
foreach ($caso in @{}, @{ Force = $true }) { try { Get-Volume -DriveLetter V | Format-Volume -FileSystem NTFS -NewFileSystemLabel PS -Full @caso | Out-Null; Write-Host "      Windows: bien $($caso.Keys)" } catch { Write-Host "      Windows: $($caso.Keys) $($_.Exception.Message) $($_.FullyQualifiedErrorId)" } }
Test-Formato "NTFS completo, pidiendo permiso a Windows" @{ FS = "NTFS"; NOMBRE = "ENTERO"; COMPLETO = "1"; REFILE_EXE = $exe }
Set-Content V:\abierto.txt "x"
$abierto = [IO.File]::Open("V:\abierto.txt", "Open", "ReadWrite", "None")
Test-Formato "con un archivo abierto, no" @{ FS = "NTFS"; NOMBRE = "NO"; EN_USO = "1" }
$abierto.Close()
"select vdisk file=`"$vhd`"", "detach vdisk" | Set-Content "$env:TEMP\quitar.txt" -Encoding ascii
diskpart /s "$env:TEMP\quitar.txt" | Out-Null
Start-Sleep 2; Remove-Item $vhd -Force -ErrorAction SilentlyContinue # el equipo entero se tira al acabar
if ($mal) { throw "$mal formateos mal" }
