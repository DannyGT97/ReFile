<#
Prepara una versión para GitHub: instalador, portable, firmas y latest.json.
No sube nada: al acabar dice cómo hacerlo.

    .\publicar.ps1                      usa la versión de Cargo.toml

Lo que verá quien actualice sale del apartado de esa versión en CHANGELOG.md. Todo lo que
acompaña a una versión va solo en inglés: notas, nombres y etiquetas de los archivos.
La contraseña de la clave se pide al principio; después ya no hace falta estar delante.

La primera vez hay que decir dónde está la clave privada, que no va en el repositorio:
    git config refile.clave "C:\ruta\refile.key"
#>
param(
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
# Las de prueba llevan «-beta.N»: cuentan como anteriores a la oficial, y así quien las tenga se actualiza a ella.
if ($version -match "-") { throw "$version es de prueba. Quita «-beta» en Cargo.toml antes de publicar" }
if (-not $Clave) { throw "Falta decir dónde está la clave: git config refile.clave ""C:\ruta\refile.key""" }
if (-not (Test-Path -LiteralPath $Clave)) { throw "No encuentro la clave privada en $Clave" }
$publica = (Get-Content -LiteralPath "$Clave.pub" -Raw).Trim()
if ($config.plugins.updater.pubkey -ne $publica) { throw "La clave pública de app\tauri.conf.json no es la pareja de $Clave" }

# La clave no puede acabar dentro del proyecto, que es público.
$dentro = (Resolve-Path -LiteralPath $Clave).Path.StartsWith("$PSScriptRoot\", "OrdinalIgnoreCase")
if ($dentro) { throw "La clave privada está dentro del proyecto. Sácala antes de publicar" }

$apartado = [regex]::Match((Get-Content CHANGELOG.md -Raw -Encoding UTF8), ('(?ms)^## ' + [regex]::Escape($version) + '\s*?$(.*?)(?=^## |\z)'))
$notas = $apartado.Groups[1].Value.Replace("`r", "").Trim()
if (-not $notas) { throw "Falta el apartado '## $version' en CHANGELOG.md" }

Write-Host "ReFile $version" -ForegroundColor Magenta
# La contraseña no se guarda en ningún sitio. Se prueba ya, firmando un archivo de nada.
$segura = Read-Host "Contraseña de la clave" -AsSecureString
function Invoke-Signature([string]$file) {
    $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = [Net.NetworkCredential]::new("", $segura).Password
    try { npx --yes $cli signer sign -f $Clave --app-version $version $file | Out-Null } finally { $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = $null }
    if ($LASTEXITCODE -ne 0) { throw "No se ha podido firmar. ¿Es esa la contraseña?" }
}
$muestra = New-TemporaryFile
try { Invoke-Signature $muestra.FullName } finally { Remove-Item "$($muestra.FullName)*" -Force -Confirm:$false }
Write-Host "Contraseña correcta. Ahora tardará unos minutos." -ForegroundColor Magenta

Invoke-Checked "la traducción" { node pruebas\idioma.mjs }
Invoke-Checked "las pruebas" { cargo test --workspace }

# Si está abierto no se puede sobrescribir, pero sí apartar.
if (Get-Process refile -ErrorAction SilentlyContinue | Where-Object Path -eq "$PSScriptRoot\target\release\refile.exe") {
    Move-Item target\release\refile.exe "target\release\refile-anterior-$(Get-Date -Format HHmm).exe"
}

# Sin esto, la ruta de tu usuario de Windows queda escrita dentro del programa.
$env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=~"
Push-Location app
try { Invoke-Checked "la compilación" { npx --yes $cli build --bundles nsis --ci } } finally { Pop-Location; $env:RUSTFLAGS = $null }

$salida = "target\publicar\v$version"
if (Test-Path $salida) { Remove-Item $salida -Recurse -Force -Confirm:$false }
New-Item -ItemType Directory $salida | Out-Null
Copy-Item "target\release\bundle\nsis\ReFile_${version}_x64-setup.exe" "$salida\ReFile-installer.exe"
Copy-Item "target\release\refile.exe" "$salida\ReFile-portable.exe"

foreach ($exe in Get-ChildItem $salida -Filter *.exe) {
    $texto = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($exe.FullName))
    if ($texto.IndexOf("Users\$env:USERNAME", [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "$($exe.Name) lleva dentro tu nombre de usuario" }
}

foreach ($exe in Get-ChildItem $salida -Filter *.exe) { Invoke-Signature $exe.FullName }

function Get-Entry([string]$name) {
    [ordered]@{
        signature = (Get-Content "$salida\$name.sig" -Raw).Trim()
        url = "https://github.com/$repo/releases/download/v$version/$name"
    }
}
$ficha = [ordered]@{
    version = $version
    notes = $notas
    pub_date = [DateTime]::UtcNow.ToString("yyyy-MM-ddTHH:mm:ssZ")
    platforms = [ordered]@{
        "windows-x86_64" = Get-Entry "ReFile-installer.exe"
        "windows-x86_64-portable" = Get-Entry "ReFile-portable.exe"
    }
}
[IO.File]::WriteAllText("$PSScriptRoot\$salida\latest.json", ($ficha | ConvertTo-Json -Depth 5), [Text.UTF8Encoding]::new($false))
Remove-Item "$salida\*.sig" -Confirm:$false
[IO.File]::WriteAllText("$PSScriptRoot\target\publicar\notas-$version.md", $notas, [Text.UTF8Encoding]::new($false))

& "$PSScriptRoot\limpiar.ps1"
Get-ChildItem $salida | Select-Object Name, Length | Format-Table
Write-Host "Listo. Cuando quieras publicarla:" -ForegroundColor Magenta
Write-Host "gh release create v$version --repo $repo --title `"ReFile $version`" --notes-file target\publicar\notas-$version.md (Get-ChildItem '$salida').FullName"
