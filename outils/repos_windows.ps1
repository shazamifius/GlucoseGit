# **Le repos de Glucose sur un vrai Windows** : le processeur qu'il prend quand rien ne change, d'abord sans rien d'ouvert,
# puis un texte en cours d'écriture (son curseur clignote deux fois par seconde). La même mesure que
# `outils/pilote/essai_repos.sh` sous Linux.
#
#   pwsh outils/repos_windows.ps1 <glucose-desktop.exe> <dossier neuf>
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Dossier)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory "$Dossier\maison\Glucose", "$Dossier\temp" | Out-Null
"envoyer=non`nvue=oui`ninstallation=00000000000000000000000000000004" | Set-Content "$Dossier\maison\Glucose\telemetrie.txt"
$env:USERPROFILE = "$Dossier\maison"; $env:LOCALAPPDATA = "$Dossier\maison"; $env:APPDATA = "$Dossier\maison"; $env:TEMP = "$Dossier\temp"; $env:TMP = "$Dossier\temp"
$env:GLUCOSE_MISE_A_JOUR = 'non'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Main {
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr f);
    public static void Clic(int x, int y) {
        SetCursorPos(x, y); System.Threading.Thread.Sleep(200);
        mouse_event(2, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(60); mouse_event(4, 0, 0, 0, UIntPtr.Zero);
    }
}
'@
function Mesurer([string]$etat, [int]$plafond) {
    $glucose.Refresh(); $avant = $glucose.TotalProcessorTime.TotalMilliseconds
    Start-Sleep 10
    $glucose.Refresh(); $ms = ($glucose.TotalProcessorTime.TotalMilliseconds - $avant) / 10
    $bon = $ms -le $plafond
    '{0,-9} {1,7:n1} ms/s (au plus {2})   {3}' -f $etat, $ms, $plafond, $(if ($bon) { 'ok' } else { 'TOMBE' }) | Out-Host
    $ecran = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $image = [System.Drawing.Bitmap]::new($ecran.Width, $ecran.Height)
    [System.Drawing.Graphics]::FromImage($image).CopyFromScreen(0, 0, 0, 0, $image.Size)
    $image.Save("$Dossier\$etat.png")
    $bon
}
$glucose = Start-Process $Exe -PassThru
try {
    Start-Sleep 12
    [void][Main]::SetForegroundWindow($glucose.MainWindowHandle)
    # Windows compte le processeur par pas de 15,6 ms : sur dix secondes, 1,6 ms par seconde.
    $bons = @(Mesurer 'rien' 5)
    [System.Windows.Forms.SendKeys]::SendWait('t'); Start-Sleep 1
    [Main]::Clic(500, 400); Start-Sleep 1
    [System.Windows.Forms.SendKeys]::SendWait('court'); Start-Sleep 3
    # Un curseur qui clignote sans carte graphique : deux images par seconde, au processeur.
    $bons += Mesurer 'saisie' 30
} finally { $glucose | Stop-Process -Force -ErrorAction SilentlyContinue }
if ($bons -contains $false) { exit 1 }
