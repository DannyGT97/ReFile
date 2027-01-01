<#
Prepara una versión para GitHub: instalador, portable, firmas y latest.json.
No sube nada: al acabar dice cómo hacerlo.

    .\publicar.ps1                      usa la versión de Cargo.toml

El canal sale de la versión. Las normales (0.3.0) son del canal estable y solo se preparan desde main. Las de
prueba (0.3.0-beta.4) son del experimental, solo desde la rama experimental: en GitHub van como preliminares, así
que no le llegan a quien está en el estable. Cuentan como anteriores a la oficial, que las sustituye sola.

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
if ($version -notmatch '^\d+\.\d+\.\d+(-beta\.\d+)?$') { throw "La versión tiene que ser como 0.3.0 o 0.3.0-beta.4, y es $version" }
$prueba = $version -match "-"
$rama = if ($prueba) { "experimental" } else { "main" }
$actual = git branch --show-current
if ($actual -ne $rama) { throw "La $version se prepara desde la rama $rama, y estás en $actual" }
if (git status --porcelain --untracked-files=no) { throw "Hay cambios sin guardar en la rama: lo que se publica tiene que ser lo que hay en GitHub" }
if (-not $Clave) { throw "Falta decir dónde está la clave: git config refile.clave ""C:\ruta\refile.key""" }
if (-not (Test-Path -LiteralPath $Clave)) { throw "No encuentro la clave privada en $Clave" }
$publica = (Get-Content -LiteralPath "$Clave.pub" -Raw).Trim()
if ($config.plugins.updater.pubkey -ne $publica) { throw "La clave pública de app\tauri.conf.json no es la pareja de $Clave" }

# La clave no puede acabar dentro del proyecto, que es público.
$dentro = (Resolve-Path -LiteralPath $Clave).Path.StartsWith("$PSScriptRoot\", "OrdinalIgnoreCase")
if ($dentro) { throw "La clave privada está dentro del proyecto. Sácala antes de publicar" }

# Las de prueba comparten apartado con la oficial a la que preceden.
$oficial = $version -replace "-.*"
$apartado = [regex]::Match((Get-Content CHANGELOG.md -Raw -Encoding UTF8), ('(?ms)^## ' + [regex]::Escape($oficial) + '\s*?$(.*?)(?=^## |\z)'))
$notas = $apartado.Groups[1].Value.Replace("`r", "").Trim()
if (-not $notas) { throw "Falta el apartado '## $oficial' en CHANGELOG.md" }
if ($prueba) { $notas = "Test version of $oficial, still unfinished: it may fail.`n`n$notas" }

Write-Host "ReFile $version, canal $(if ($prueba) { 'experimental' } else { 'estable' })" -ForegroundColor Magenta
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
# El punto exacto y no la rama: «experimental» es también el nombre de la etiqueta fija del canal.
$punto = git rev-parse HEAD
$comun = "gh release create v$version --repo $repo --target $punto --title `"ReFile $version`" --notes-file target\publicar\notas-$version.md"
if ($prueba) {
    Write-Host "$comun --prerelease (Get-ChildItem '$salida').FullName"
    # La dirección que mira el canal experimental es siempre la misma: se cambia su ficha, y solo al final.
    if ((gh release list --repo $repo --limit 100 --json tagName --jq ".[].tagName") -contains "experimental") { Write-Host "gh release upload experimental --repo $repo --clobber $salida\latest.json" }
    else { Write-Host "gh release create experimental --repo $repo --target $punto --prerelease --title `"Experimental channel`" --notes `"Used by ReFile to find test versions. Nothing to download here.`" $salida\latest.json" }
} else {
    Write-Host "$comun (Get-ChildItem '$salida').FullName"
}
exit 0
