<#
  L'épreuve de EnfantsDe (fiche 489), sans Windows ni installeur : elle se lance partout où il y a PowerShell.
    pwsh -File outils/installeur/commun_epreuve.ps1
#>
$ErrorActionPreference = 'Stop'
# La fonction seule : le reste de commun.ps1 demande Windows.
$arbre = [Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot 'commun.ps1'), [ref] $null, [ref] $null)
$fonction = $arbre.Find({ $args[0] -is [Management.Automation.Language.FunctionDefinitionAst] -and $args[0].Name -eq 'EnfantsDe' }, $true)
if (-not $fonction) { Write-Host 'EnfantsDe a disparu de commun.ps1'; exit 1 }
. ([scriptblock]::Create($fonction.Extent.Text))

$ne = [datetime]'2026-12-22T20:07:59'
function Un([int] $id, [int] $parent, [int] $secondes) {
    [pscustomobject]@{ ProcessId = $id; ParentProcessId = $parent; CreationDate = $ne.AddSeconds($secondes) }
}
$tous = @(
    (Un 11 4242 -300)  # vctip : son père est mort, et 4242 a été redonné
    (Un 12 4242 0)     # né au même instant
    (Un 13 4242 2)     # l'installeur qu'il a lancé
    (Un 14 777 2)      # celui d'un autre
)
$trouves = (EnfantsDe 4242 $ne $tous).ProcessId -join ','
if ($trouves -ne '12,13') { Write-Host "les enfants de 4242 : attendu 12,13, trouvé $trouves"; exit 1 }
Write-Host 'ok : un orphelin plus vieux que lui ne passe pas pour son enfant ; les siens, si'
