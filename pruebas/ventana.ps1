<#
Dice lo que se ve en una ventana de ReFile, leyéndola como un lector de pantalla:
pestañas (la activa entre corchetes) >> archivos de la lista (los marcados entre corchetes).
Espera hasta que aparezca -Hasta (con comodines) o se acabe el tiempo.
#>
param([Parameter(Mandatory)][int]$Id, [string]$Hasta = "*", [int]$Segundos = 45)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$ui = [Windows.Automation.AutomationElement]
$selected = [Windows.Automation.SelectionItemPattern]::IsSelectedProperty
# Se pide todo y se filtra aquí: preguntando solo por un tipo, la parte web no llega a activarse.
function Read-Kind($all, $kind, $max) {
    (@($all | Where-Object { $_.Current.ControlType -eq $kind }) | Select-Object -First $max | ForEach-Object { $n = $_.Current.Name; if ($_.GetCurrentPropertyValue($selected)) { "[$n]" } else { $n } }) -join " | "
}
$end = (Get-Date).AddSeconds($Segundos)
$v = "sin ventana"
do {
    try {
        $mine = [Windows.Automation.PropertyCondition]::new($ui::ProcessIdProperty, $Id)
        foreach ($w in @($ui::RootElement.FindAll([Windows.Automation.TreeScope]::Children, $mine))) {
            $all = @($w.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition))
            $tabs = Read-Kind $all ([Windows.Automation.ControlType]::TabItem) 20
            if ($tabs) { $v = "$tabs >> $(Read-Kind $all ([Windows.Automation.ControlType]::ListItem) 400)" }
        }
    } catch { $v = "sin leer: $($_.Exception.Message)" }
    if ($v -like $Hasta -and $v -notlike "sin *") { break }
    Start-Sleep -Milliseconds 500
} while ((Get-Date) -lt $end)
$v
