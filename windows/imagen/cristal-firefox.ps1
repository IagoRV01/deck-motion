# Pone o quita las pestañas de cristal de Firefox. Lo usan preparar.ps1 y Aplicar.ps1.
param([bool]$Activo)
$firefox = Join-Path $env:ProgramFiles 'Mozilla Firefox'
$prefs = Join-Path $firefox 'defaults\pref'
if (-not (Test-Path -LiteralPath $firefox)) { return }
if ($Activo) {
    New-Item -ItemType Directory -Path $prefs -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'firefox\deck-prefs.js') -Destination $prefs -Force
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'firefox\deck.cfg') -Destination $firefox -Force
} else {
    foreach ($f in (Join-Path $prefs 'deck-prefs.js'), (Join-Path $firefox 'deck.cfg')) {
        if (Test-Path -LiteralPath $f) { Remove-Item -LiteralPath $f }
    }
}
