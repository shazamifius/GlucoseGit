<#
  Une installation coupée laisse le Glucose d'avant, entier (🐞 476), sur le vrai Windows.

  Sur un petit disque à elle : l'installeur pose ; le disque plein, il renonce, le dit par son code, et ne laisse rien ; tué pendant
  qu'il écrit, l'ancien est entier ; le suivant finit le travail. Les mêmes cas se jouent en une minute sous Wine : essai_coupure.sh.

  ELLE NE SE LANCE QUE SUR UNE MACHINE JETABLE DE GITHUB : elle installe dans le compte courant.
#>
param([Parameter(Mandatory)] [string] $Installeur)

if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    Write-Host 'refus : cette epreuve installe dans le compte courant ; elle ne se lance que sur une machine jetable de GitHub'
    exit 2
}
. (Join-Path $PSScriptRoot 'commun.ps1')

$disque = Join-Path $env:RUNNER_TEMP 'petit.vhd'
$ordres = Join-Path $env:RUNNER_TEMP 'petit.txt'
@("create vdisk file=`"$disque`" maximum=512 type=expandable", 'attach vdisk', 'create partition primary',
    'format fs=ntfs quick', 'assign letter=V') | Set-Content $ordres -Encoding ascii
diskpart /s $ordres | Out-Host
Constater (Test-Path 'V:\') 'le petit disque est là'

$la = 'V:\pose'
$pose = "$la\glucose.exe"
$neuf = "$pose.neuf"
$arguments = '/S', '/UPDATE', "/D=$la"
function Empreinte { (Get-FileHash $pose).Hash }

$p = Lancer $Installeur $arguments
Constater ($p.ExitCode -eq 0) "l'installeur pose sans erreur"
$taille = (Get-Item $pose).Length
$voulue = Empreinte
Constater (-not (Test-Path $neuf)) 'rien ne reste à côté'

Set-Content $pose "le Glucose d'avant"
$ancienne = Empreinte

Write-Host '== Le disque plein'
$libre = (Get-PSDrive V).Free
fsutil file createnew 'V:\plein' ($libre - [int64]($taille / 2)) | Out-Host
$p = Lancer $Installeur $arguments
Constater ($p.ExitCode -ne 0) "l'installeur dit qu'il a renoncé (code $($p.ExitCode))"
Constater ((Empreinte) -eq $ancienne) "l'ancien est entier"
Constater (-not (Test-Path $neuf)) 'rien ne reste à côté'
Remove-Item 'V:\plein'

Write-Host '== Tué pendant qu''il écrit'
$p = Start-Process $Installeur -ArgumentList $arguments -PassThru
$null = $p.Handle
while (-not (Test-Path $neuf) -and -not $p.HasExited) { Start-Sleep -Milliseconds 1 }
$p.Kill()
$p.WaitForExit()
Constater ((Test-Path $neuf) -and (Get-Item $neuf).Length -lt $taille) 'il a été tué à moitié écrit'
Constater ((Empreinte) -eq $ancienne) "l'ancien est entier"

$p = Lancer $Installeur $arguments
Constater ($p.ExitCode -eq 0) 'le suivant pose sans erreur'
Constater ((Empreinte) -eq $voulue) 'le nouveau est entier'
Constater (-not (Test-Path $neuf)) 'rien ne reste à côté'
