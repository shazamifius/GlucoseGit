<#
  La vie entière de Glucose sous Windows, éprouvée sur une machine jetable de GitHub (fiche 48).

  1. Glucose Tauri s'installe, comme chez ses utilisateurs. On plante des données : celles de
     Glucose Rust dans %LOCALAPPDATA%\Glucose — le dossier même où Tauri s'installe —, une image
     du magasin de Tauri, un document ; et l'épingle que Windows crée quand on épingle Glucose.
  2. La bascule, Glucose Tauri OUVERT : l'installeur démarre avec les arguments de l'updater de
     Tauri (/P /UPDATE ; sans /R, rien ne se relance ici). Il doit attendre que Glucose Tauri se
     ferme, puis le remplacer : ses deux fichiers retirés ; raccourcis, épingle et entrée de la
     liste des programmes repris, à l'identité com.glucose.app.
  3. La mise à jour : un serveur local sert un latest.json signé par le signataire de Tauri. Un
     installeur altéré est refusé sans rien poser ; l'installeur intact installe la version N+1.
  4. La désinstallation : le programme, ses raccourcis et son entrée partent ; rien d'autre.
  À chaque pas, les données plantées sont intactes, octet pour octet.

  ELLE NE SE LANCE QUE SUR UNE MACHINE JETABLE DE GITHUB : elle installe et désinstalle dans le
  compte courant, là où l'utilisateur garde ses brouillons et sa boîte noire. Ailleurs, elle
  refuse avant de toucher à quoi que ce soit.
#>
param(
    [Parameter(Mandatory)] [string] $Tauri,
    [Parameter(Mandatory)] [string] $Installeur,
    [Parameter(Mandatory)] [string] $Version,
    [Parameter(Mandatory)] [string] $Serveur,
    [Parameter(Mandatory)] [string] $VersionSuivante
)

if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    Write-Host 'refus : cette epreuve installe et desinstalle dans le compte courant ; elle ne se lance que sur une machine jetable de GitHub'
    exit 2
}
. (Join-Path $PSScriptRoot 'commun.ps1')

Write-Host '== 1. Glucose Tauri, installé et utilisé'
$p = Lancer $Tauri @('/S')
Constater ($p.ExitCode -eq 0) "l'installeur de Glucose Tauri finit sans erreur"
Constater (Test-Path "$donnees\glucose.exe") 'Glucose Tauri est installé dans %LOCALAPPDATA%\Glucose'
Write-Host "  (Glucose Tauri $((Get-ItemProperty $cle).DisplayVersion))"
Constater ((Cible $menu) -eq "$donnees\glucose.exe") 'son raccourci du menu Démarrer mène à lui'
Constater (PorteLIdentite $menu) "il y pose l'identité com.glucose.app"
Constater (Test-Path $bureau) 'il a posé un raccourci sur le bureau'
# Ce que Windows fait quand on épingle Glucose : une copie du raccourci, là.
New-Item -ItemType Directory -Force (Split-Path $epingle) | Out-Null
Copy-Item $menu $epingle

$sesDonnees = PlanterSesDonnees

Write-Host '== 2. La bascule, Glucose Tauri ouvert'
$ouvert = Start-Process "$donnees\glucose.exe" -PassThru
Start-Sleep -Seconds 10
Constater (-not $ouvert.HasExited) 'Glucose Tauri est ouvert'
$bascule = Start-Process $Installeur -ArgumentList '/P', '/UPDATE' -PassThru
$null = $bascule.Handle
# Une fenêtre d'observation : l'installeur finit en quelques secondes s'il n'attend pas.
Start-Sleep -Seconds 10
Constater (-not $bascule.HasExited) "l'installeur attend que Glucose Tauri se ferme"
Constater (-not (Test-Path $exe)) "il n'a rien posé avant"
Constater (Test-Path "$donnees\glucose.exe") "ni rien retiré"
Stop-Process -Id $ouvert.Id
if (-not $bascule.WaitForExit(180000)) { Echouer "l'installeur ne finit pas une fois Glucose Tauri fermé" }
Constater ($bascule.ExitCode -eq 0) "puis il s'installe sans erreur"
Constater (Test-Path $exe) 'Glucose Rust est installé dans %LOCALAPPDATA%\Programs\Glucose'
$v = Demander $exe '--version'
Constater ($v.Sortie -eq "Glucose $Version") "il dit sa version : $($v.Sortie)"
Constater (-not (Test-Path "$donnees\glucose.exe")) "l'exécutable de Glucose Tauri est retiré"
Constater (-not (Test-Path "$donnees\uninstall.exe")) 'son désinstalleur aussi'
Intact $sesDonnees 'après la bascule'
$entree = Get-ItemProperty $cle
Constater ($entree.DisplayVersion -eq $Version) "la liste des programmes dit $($entree.DisplayVersion)"
Constater ($entree.UninstallString -eq "`"$programme\uninstall.exe`"") 'et désinstalle Glucose Rust'
Constater ($null -eq $entree.MainBinaryName) 'sans les valeurs que Tauri y laissait'
RaccourcisRepris

Write-Host '== 3. La mise à jour'
$serveurHttp = Servir $Serveur
$nom = "Glucose_${VersionSuivante}_x64-setup.exe"
$servi = Join-Path $Serveur $nom
$bon = Join-Path $env:RUNNER_TEMP $nom
Copy-Item $servi $bon
$octets = [IO.File]::ReadAllBytes($bon)
$octets[$octets.Length - 1] = $octets[$octets.Length - 1] -bxor 0xFF
[IO.File]::WriteAllBytes($servi, $octets)
$r = Demander $exe '--mettre-a-jour'
AttendreSesEnfants $r.Processus
Constater ($r.Code -ne 0) "un installeur altéré est refusé : $($r.Sortie)"
Constater ($r.Sortie -match 'signature') 'pour sa signature'
Constater ((Demander $exe '--version').Sortie -eq "Glucose $Version") 'rien ne change'
Constater (-not (Test-Path "$donnees\mises-a-jour\*")) "rien n'est posé sur le disque"
Copy-Item $bon $servi -Force
# Un programme lit glucose.exe tant de secondes, puis vit encore longtemps, comme
# l'explorateur qui en prend l'icône.
function Lire([int] $secondes) {
    $lit = "`$f = [IO.File]::Open('$exe', 'Open', 'Read', 'Read'); Start-Sleep $secondes; `$f.Close(); Start-Sleep 1200"
    Start-Process powershell -ArgumentList '-NoProfile', '-Command', "`"$lit`"" -PassThru
    Start-Sleep -Seconds 5
}
# La fenêtre de l'installeur : son bouton « Annuler » porte le numéro 2 (IDCANCEL).
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class Fenetre {
    [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr fenetre, int numero);
    [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr fenetre);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr fenetre);
    delegate bool Visite(IntPtr enfant, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr fenetre, Visite visite, IntPtr l);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr fenetre, StringBuilder texte, int taille);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr fenetre, uint message, IntPtr w, IntPtr l);
    public static bool Annulable(IntPtr f) {
        IntPtr bouton = GetDlgItem(f, 2);
        return bouton != IntPtr.Zero && IsWindowVisible(bouton) && IsWindowEnabled(bouton);
    }
    public static string Dit(IntPtr f) {
        if (f == IntPtr.Zero) return ""; // Pas encore de fenêtre : zéro désignerait toutes celles de l'écran.
        var tout = new StringBuilder();
        EnumChildWindows(f, (enfant, l) => {
            var texte = new StringBuilder(512);
            GetWindowText(enfant, texte, texte.Capacity);
            tout.AppendLine(texte.ToString());
            return true;
        }, IntPtr.Zero);
        return tout.ToString();
    }
    public static string MotDuBouton(IntPtr f) {
        var texte = new StringBuilder(512);
        GetWindowText(GetDlgItem(f, 2), texte, texte.Capacity);
        return texte.ToString();
    }
    public static void Annuler(IntPtr f) { PostMessage(GetDlgItem(f, 2), 0x00F5, IntPtr.Zero, IntPtr.Zero); }
}
'@
# L'écran entier, pour regarder la fenêtre qu'une personne verrait.
function Photographier([string] $fichier) {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $ecran = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $image = New-Object Drawing.Bitmap $ecran.Width, $ecran.Height
    [Drawing.Graphics]::FromImage($image).CopyFromScreen($ecran.Location, [Drawing.Point]::Empty, $ecran.Size)
    $image.Save($fichier)
}
$reportee = "$donnees\mises-a-jour\reportee.txt"
$avant = Empreinte $exe
$lecteur = Lire 1200
$r = Demander $exe '--mettre-a-jour'
AttendreSesEnfants $r.Processus
Constater (-not $lecteur.HasExited) "tenu sans fin, glucose.exe n'est pas attendu sans fin"
Constater ((Empreinte $exe) -eq $avant) 'le Glucose d''avant est intact'
Constater ((Get-ItemProperty $cle).DisplayVersion -eq $Version) "la liste des programmes dit toujours $Version"
$qui = if (Test-Path $reportee) { Get-Content $reportee -Encoding Unicode -Raw }
Constater ($qui -match 'PowerShell') "et l'installeur dit qui le tenait : $qui"
Intact $sesDonnees 'après une mise à jour reportée'
# « Annuler », pendant l'attente : la fenêtre se ferme tout de suite, rien n'a changé.
Remove-Item $reportee
$attente = Start-Process $bon -ArgumentList '/P', '/UPDATE' -PassThru
$null = $attente.Handle
# Une machine chargée met plus de cinq secondes à montrer la fenêtre : on attend qu'elle parle, trente au plus.
$dit = ''
for ($i = 0; $i -lt 60 -and -not $attente.HasExited -and $dit -notmatch "dès qu'il est fermé"; $i++) {
    Start-Sleep -Milliseconds 500
    $attente.Refresh()
    $dit = [Fenetre]::Dit($attente.MainWindowHandle)
}
Photographier (Join-Path $env:RUNNER_TEMP 'attente.png')
Constater ($dit -match "dès qu'il est fermé") "la fenêtre dit pourquoi elle attend, accents compris : $dit"
$mot = [Fenetre]::MotDuBouton($attente.MainWindowHandle)
Constater ($mot -and [Fenetre]::Dit($attente.MainWindowHandle).Contains("« $mot »")) "la page nomme le bouton par son mot : « $mot »"
Constater ([Fenetre]::Annulable($attente.MainWindowHandle)) "« Annuler » marche pendant l'attente"
[Fenetre]::Annuler($attente.MainWindowHandle)
Constater ($attente.WaitForExit(10000)) "et ferme l'installeur"
Constater ($attente.ExitCode -eq 3 -and (Test-Path $reportee)) 'la mise à jour est reportée'
Constater ((Empreinte $exe) -eq $avant) 'le Glucose d''avant est toujours intact'
Stop-Process -Id $lecteur.Id
$lecteur = Lire 15
$r = Demander $exe '--mettre-a-jour'
AttendreSesEnfants $r.Processus
Constater (-not $lecteur.HasExited) "lu un moment, glucose.exe s'attend, et pas la fin de celui qui le lisait"
Stop-Process -Id $lecteur.Id
Constater (-not (Test-Path $reportee)) "posée, la mise à jour n'est plus reportée"
Constater ($r.Code -eq 0) "l'installeur signé est accepté : $($r.Sortie)"
Constater ((Demander $exe '--version').Sortie -eq "Glucose $VersionSuivante") "Glucose est passé à $VersionSuivante"
$pose = Get-ChildItem "$donnees\mises-a-jour" -File | Select-Object -First 1
Constater ($null -ne $pose -and (Empreinte $pose.FullName) -eq (Empreinte $bon)) "l'installeur posé est exactement celui qui est signé"
Constater ((Get-ItemProperty $cle).DisplayVersion -eq $VersionSuivante) "la liste des programmes dit $VersionSuivante"
Intact $sesDonnees 'après la mise à jour'
Stop-Process -Id $serveurHttp.Id

Write-Host '== 4. La désinstallation'
$d = Lancer "$programme\uninstall.exe" @('/S')
AttendreSesEnfants $d
Constater (-not (Test-Path $programme)) 'le dossier du programme est retiré'
foreach ($lnk in $raccourcis) { Constater (-not (Test-Path $lnk)) "$lnk est retiré" }
Constater (-not (Test-Path $cle)) "l'entrée de la liste des programmes aussi"
Intact $sesDonnees 'après la désinstallation'
Write-Host '== La vie entière de Glucose sous Windows est éprouvée.'
