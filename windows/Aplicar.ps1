<#
.SYNOPSIS
  Aplica los cambios de personalizar.psd1 en una Deck ya instalada, sin reinstalar Windows.
.DESCRIPTION
  Se ejecuta en la Deck, desde el escritorio, en PowerShell como administrador. Actualiza el
  modo juego, los temas, los servicios y los ajustes. Los cambios en Programas, QuitarApps y
  QuitarEdge solo valen para ISOs nuevas.
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'lib.ps1')
if (-not (Test-Administrador)) { throw 'Abre PowerShell como administrador y vuelve a probar.' }

$cfg = Import-PowerShellDataFile -LiteralPath (Join-Path $PSScriptRoot 'personalizar.psd1')
Copy-Imagen $PSScriptRoot $cfg 'C:\DeckWindows'
Copy-Item -Path 'C:\DeckWindows\temas\*.theme' -Destination "$env:SystemRoot\Resources\Themes" -Force
Set-Ajustes (Get-Ajustes $cfg 'HKLM\SOFTWARE' 'HKLM\SYSTEM\CurrentControlSet' 'HKCU\Software')
Start-Process -FilePath "$env:SystemRoot\Resources\Themes\deck-$($cfg.Tema).theme"
Write-Host 'Listo. Reinicia la Deck para que se note todo.' -ForegroundColor Green
