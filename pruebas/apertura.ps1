<#
Abre y cierra carpetas muchas veces con ReFile instalado y mira la pantalla: cuánto tarda en verse la
ventana, si se ve vacía o transparente y si queda alguna sin poder verse. Deja las capturas en -Salida.
Solo para un Windows de usar y tirar: abre ventanas y maneja la pantalla.
#>
param([string]$Salida = "$env:TEMP\apertura", [int]$Veces = 8)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true" -and $env:USERNAME -ne "WDAGUtilityAccount") { throw "Esto no parece un Windows de pruebas" }
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -Namespace Prueba -Name Win -MemberDefinition @"
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr w, out RECT r);
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr w, uint m, IntPtr a, IntPtr b);
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr w);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr p, IntPtr after, string c, string t);
[DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr w, int what, out int value, int size);
public struct RECT { public int L, T, R, B; }
"@
New-Item -ItemType Directory -Force $Salida | Out-Null
$exe = "$env:LOCALAPPDATA\ReFile\refile.exe"
$pantalla = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$foto = [Drawing.Bitmap]::new($pantalla.Width, $pantalla.Height)
$lapiz = [Drawing.Graphics]::FromImage($foto)
function Get-Colores {
    # Colores distintos en una rejilla del centro de la ventana: con contenido hay muchos.
    $lapiz.CopyFromScreen(0, 0, 0, 0, $foto.Size)
    $w = [Prueba.Win]::FindWindowW("Tauri Window", "ReFile")
    if ($w -eq [IntPtr]::Zero) { return -1 }
    $c = 1; [void][Prueba.Win]::DwmGetWindowAttribute($w, 14, [ref]$c, 4)
    if ($c -or -not [Prueba.Win]::IsWindowVisible($w)) { return -2 }
    $r = [Prueba.Win+RECT]::new(); [void][Prueba.Win]::GetWindowRect($w, [ref]$r)
    $vistos = [Collections.Generic.HashSet[int]]::new()
    for ($x = $r.L + 20; $x -lt [Math]::Min($r.R, $pantalla.Width) - 20; $x += 7) { for ($y = $r.T + 100; $y -lt [Math]::Min($r.B, $pantalla.Height) - 20; $y += 23) { [void]$vistos.Add($foto.GetPixel($x, $y).ToArgb()) } }
    $vistos.Count
}
function Get-Ventanas { $n = 0; $w = [IntPtr]::Zero; while (($w = [Prueba.Win]::FindWindowExW([IntPtr]::Zero, $w, "Tauri Window", [NullString]::Value)) -ne [IntPtr]::Zero) { $n++ }; $n }
$mal = 0
$casa = "$env:TEMP\carpetas"; 1..($Veces) | ForEach-Object { New-Item -ItemType Directory -Force "$casa\carpeta $_" | Out-Null; foreach ($i in 1..60) { Set-Content "$casa\carpeta $_\archivo $i.txt" "x" } }
foreach ($modo in "cerrando la ventana", "sin cerrarla") {
    Write-Host "── $modo"
    foreach ($i in 1..$Veces) {
        $t = [Diagnostics.Stopwatch]::StartNew(); $pasos = @(); $visible = 0; $llena = 0
        Start-Process "$casa\carpeta $i"
        while ($t.ElapsedMilliseconds -lt 5000 -and -not $llena) {
            $ms = $t.ElapsedMilliseconds; $n = Get-Colores
            $pasos += "$ms`:$n"
            if ($n -ge 0 -and -not $visible) { $visible = $ms; $foto.Save("$Salida\$($modo[0])$i-a-primera.png") }
            if ($n -gt 40) { $llena = $ms; $foto.Save("$Salida\$($modo[0])$i-b-llena.png") }
        }
        Start-Sleep -Milliseconds 900
        $luego = Get-Colores; $foto.Save("$Salida\$($modo[0])$i-c-despues.png")
        $w = [Prueba.Win]::FindWindowW("Tauri Window", "ReFile")
        Write-Host "      $i`: se ve a los $visible ms, con contenido a los $llena ms; 1 s después $luego colores; delante: $([Prueba.Win]::GetForegroundWindow() -eq $w) | $($pasos[0..7] -join ' ')"
        if (-not $llena -or $luego -lt 40 -or (Get-Ventanas) -ne 1) { Write-Host "MAL   apertura $i, ventanas: $(Get-Ventanas)"; $mal++ }
        if ($modo -like "cerrando*") {
            [void][Prueba.Win]::PostMessage($w, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
            Start-Sleep -Milliseconds (1200, 300, 2500, 100)[$i % 4]
            [void](Get-Colores); $foto.Save("$Salida\$($modo[0])$i-d-cerrada.png")
        }
    }
}
Write-Host "── varias a la vez, con la ventana cerrada"
$w = [Prueba.Win]::FindWindowW("Tauri Window", "ReFile"); [void][Prueba.Win]::PostMessage($w, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
1..4 | ForEach-Object { Start-Process "$casa\carpeta $_" }
Start-Sleep 5
$n = Get-Colores; $foto.Save("$Salida\varias.png")
Write-Host "      ventanas: $(Get-Ventanas), colores: $n"
if ($n -lt 40 -or (Get-Ventanas) -ne 1) { Write-Host "MAL   varias a la vez"; $mal++ }
if ($mal) { throw "$mal aperturas mal" }
