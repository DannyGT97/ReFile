<#
La transparencia de verdad: pone detrás de ReFile una ventana mitad negra y mitad amarilla y mira en la pantalla
si se nota, según el ajuste, con ReFile delante y con otro programa activo. Deja las capturas en -Salida.
Solo para un Windows de usar y tirar: abre ventanas, maneja la pantalla y cambia un ajuste de Windows.
#>
param([string]$Salida = "$env:TEMP\apertura")
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true" -and $env:USERNAME -ne "WDAGUtilityAccount") { throw "Esto no parece un Windows de pruebas" }
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -Namespace Prueba -Name Cristal -MemberDefinition @"
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr w, out RECT r);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr w);
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);
[DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr w, int what, out int value, int size);
public struct RECT { public int L, T, R, B; }
"@
New-Item -ItemType Directory -Force $Salida | Out-Null
Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize EnableTransparency 1 -Type DWord
$detras = Start-Process powershell -PassThru -WindowStyle Hidden -ArgumentList "-NoProfile", "-Command", @'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$f = New-Object Windows.Forms.Form -Property @{ Text = 'Detras'; FormBorderStyle = 'None'; StartPosition = 'Manual'; Left = 0; Top = 0; Width = 1024; Height = 700; BackColor = 'Black' }
$f.Controls.Add((New-Object Windows.Forms.Panel -Property @{ Left = 680; Width = 400; Height = 700; BackColor = 'Yellow' }))
[void]$f.ShowDialog()
'@
Start-Sleep 4
$pantalla = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$foto = [Drawing.Bitmap]::new($pantalla.Width, $pantalla.Height); $lapiz = [Drawing.Graphics]::FromImage($foto)
function Get-Diferencia([string]$nombre) {
    $w = [Prueba.Cristal]::FindWindowW("Tauri Window", "ReFile"); $r = [Prueba.Cristal+RECT]::new(); [void][Prueba.Cristal]::GetWindowRect($w, [ref]$r)
    $lapiz.CopyFromScreen(0, 0, 0, 0, $foto.Size); $foto.Save("$Salida\cristal-$nombre.png")
    # En la barra de título, entre la pestaña y los botones, no hay nada pintado encima.
    $a = $foto.GetPixel(580, $r.T + 14); $b = $foto.GetPixel(800, $r.T + 14)
    $script:colores = "$($a.R),$($a.G),$($a.B) y $($b.R),$($b.G),$($b.B)"
    [Math]::Abs($a.R - $b.R) + [Math]::Abs($a.G - $b.G) + [Math]::Abs($a.B - $b.B)
}
$datos = "$env:LOCALAPPDATA\ReFile-datos"; New-Item -ItemType Directory -Force $datos | Out-Null
foreach ($tema in "dark", "light") {
    $antes = 0
    foreach ($cuanto in 0, 50, 100) {
        Get-Process refile, msedgewebview2 -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
        [IO.File]::WriteAllText("$datos\ajustes.json", "{`"theme`":`"$tema`",`"glass`":$cuanto,`"stay`":false,`"updates`":false}")
        Start-Process "$env:LOCALAPPDATA\ReFile\refile.exe" -ArgumentList "C:\Windows"; Start-Sleep 7
        $w = [Prueba.Cristal]::FindWindowW("Tauri Window", "ReFile"); $tipo = 0; [void][Prueba.Cristal]::DwmGetWindowAttribute($w, 38, [ref]$tipo, 4)
        [void][Prueba.Cristal]::SetForegroundWindow($w); Start-Sleep 1
        $d = Get-Diferencia "$tema-$cuanto"; Write-Host "      $tema, $cuanto %: diferencia $d ($colores), fondo $tipo, delante: $([Prueba.Cristal]::GetForegroundWindow() -eq $w)"
        # Otro programa activo, sin tapar ReFile: la barra de tareas.
        [void][Prueba.Cristal]::SetForegroundWindow([Prueba.Cristal]::FindWindowW("Shell_TrayWnd", [NullString]::Value)); Start-Sleep 1
        $q = Get-Diferencia "$tema-$cuanto-sin-foco"; Write-Host "      $tema, $cuanto %, otro delante: diferencia $q ($colores), delante: $([Prueba.Cristal]::GetForegroundWindow() -eq $w)"
        if (-not $cuanto) { $tapado = $colores }
        # Sin gráfica, como en GitHub, Windows no difumina: entonces ReFile tiene que tapar del todo.
        if ($cuanto -and -not $d -and -not $q) { Write-Host "$(if ($colores -eq $tapado) { 'ok   ' } else { 'MAL  ' }) este Windows no difumina y ReFile tapa al $cuanto % en $tema (el difuminado, SIN COMPROBAR)"; continue }
        $ok = if ($cuanto) { $d -gt $antes -and [Math]::Abs($d - $q) -le 6 } else { $d -le 3 -and $q -le 3 }
        # Lo negro de detrás tiene que seguir siendo negro: el acrílico de Windows lo subía a gris.
        if ($tema -eq 'dark' -and [int]($colores -split ',')[0] -gt 20) { Write-Host '      el negro sube a gris'; $ok = $false }
        Write-Host "$(if ($ok) { 'ok   ' } else { 'MAL  ' }) transparencia al $cuanto % en $tema"; $antes = $d
    }
}
Get-Process refile, msedgewebview2 -ErrorAction SilentlyContinue | Stop-Process -Force; Stop-Process -Id $detras.Id -Force
