<#
Prepara una versión para GitHub: instalador, portable, firmas y latest.json.
No sube nada: al acabar dice cómo hacerlo.

    .\publicar.ps1                      usa la versión de Cargo.toml
    .\publicar.ps1 -Notas "Qué cambia"  texto que verá quien actualice

La primera vez hay que decir dónde está la clave privada, que no va en el repositorio:
    git config refile.clave "C:\ruta\refile.key"
#>
param(
    [string]$Notas = "",
    [string]$Clave = (git -C $PSScriptRoot config refile.clave)
)
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
$cli = "@tauri-apps/cli@2.13.1"
$repo = "DannyGT97/ReFile"

function Invoke-Checked([string]$what, [scriptblock]$run) {
    & $run
    if ($LASTEXITCODE -ne 0) { throw "Ha fallado: $what" }
}

$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value
$config = Get-Content app\tauri.conf.json -Raw -Encoding UTF8 | ConvertFrom-Json
if (-not $Clave) { throw "Falta decir dónde está la clave: git config refile.clave ""C:\ruta\refile.key""" }
if (-not (Test-Path -LiteralPath $Clave)) { throw "No encuentro la clave privada en $Clave" }
$publica = (Get-Content -LiteralPath "$Clave.pub" -Raw).Trim()
if ($config.plugins.updater.pubkey -ne $publica) { throw "La clave pública de app\tauri.conf.json no es la pareja de $Clave" }

# La clave no puede acabar dentro del proyecto, que es público.
$dentro = (Resolve-Path -LiteralPath $Clave).Path.StartsWith("$PSScriptRoot\", "OrdinalIgnoreCase")
if ($dentro) { throw "La clave privada está dentro del proyecto. Sácala antes de publicar" }

Write-Host "ReFile $version" -ForegroundColor Magenta
Invoke-Checked "la traducción" { node pruebas\idioma.mjs }
Invoke-Checked "las pruebas" { cargo test --workspace }

# Sin esto, la ruta de tu usuario de Windows queda escrita dentro del programa.
$env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=~"
Push-Location app
try { Invoke-Checked "la compilación" { npx --yes $cli build --bundles nsis --ci } } finally { Pop-Location; $env:RUSTFLAGS = $null }

$salida = "target\publicar\v$version"
if (Test-Path $salida) { Remove-Item $salida -Recurse -Force -Confirm:$false }
New-Item -ItemType Directory $salida | Out-Null
Copy-Item "target\release\bundle\nsis\ReFile_${version}_x64-setup.exe" "$salida\ReFile-instalador.exe"
Copy-Item "target\release\refile.exe" "$salida\ReFile-portable.exe"

foreach ($exe in Get-ChildItem $salida -Filter *.exe) {
    $texto = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($exe.FullName))
    if ($texto.IndexOf("Users\$env:USERNAME", [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "$($exe.Name) lleva dentro tu nombre de usuario" }
}

# La contraseña se pide una vez y no se guarda en ningún sitio.
$segura = Read-Host "Contraseña de la clave" -AsSecureString
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = [Net.NetworkCredential]::new("", $segura).Password
try {
    foreach ($exe in Get-ChildItem $salida -Filter *.exe) {
        Invoke-Checked "la firma de $($exe.Name)" { npx --yes $cli signer sign -f $Clave --app-version $version $exe.FullName | Out-Null }
    }
} finally { $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = $null }

function Get-Entry([string]$name) {
    [ordered]@{
        signature = (Get-Content "$salida\$name.sig" -Raw).Trim()
        url = "https://github.com/$repo/releases/download/v$version/$name"
    }
}
$ficha = [ordered]@{
    version = $version
    notes = $Notas
    pub_date = [DateTime]::UtcNow.ToString("yyyy-MM-ddTHH:mm:ssZ")
    platforms = [ordered]@{
        "windows-x86_64" = Get-Entry "ReFile-instalador.exe"
        "windows-x86_64-portable" = Get-Entry "ReFile-portable.exe"
    }
}
[IO.File]::WriteAllText("$PSScriptRoot\$salida\latest.json", ($ficha | ConvertTo-Json -Depth 5), [Text.UTF8Encoding]::new($false))
Remove-Item "$salida\*.sig" -Confirm:$false

& "$PSScriptRoot\limpiar.ps1"
Get-ChildItem $salida | Select-Object Name, Length | Format-Table
Write-Host "Listo. Cuando quieras publicarla:" -ForegroundColor Magenta
Write-Host "gh release create v$version --repo $repo --title `"ReFile $version`" --notes `"$Notas`" (Get-ChildItem '$salida').FullName"
