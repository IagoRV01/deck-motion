<#
.SYNOPSIS
  Aplica los cambios de personalizar.psd1 en una Deck ya instalada, sin reinstalar Windows.
.DESCRIPTION
  Se ejecuta en la Deck, desde el escritorio, en PowerShell como administrador. Actualiza el
  modo juego, los temas, el cristal, los servicios y los ajustes. Los cambios en Programas, QuitarApps y
  QuitarEdge solo valen para ISOs nuevas.
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'lib.ps1')
if (-not (Test-Administrador)) { throw 'Abre PowerShell como administrador y vuelve a probar.' }

$cfg = Import-PowerShellDataFile -LiteralPath (Join-Path $PSScriptRoot 'personalizar.psd1')
$marcos = 'C:\DeckWindows\deck-cristal.exe'
if (Test-Path -LiteralPath $marcos) {
    # Se le pide que salga, sin matarlo, para que devuelva las barras de título a las ventanas.
    Start-Process -FilePath $marcos -ArgumentList salir -Wait
    Wait-Process -Name deck-cristal -Timeout 10 -ErrorAction SilentlyContinue
}
Copy-Imagen $PSScriptRoot $cfg 'C:\DeckWindows'
& 'C:\DeckWindows\cristal-firefox.ps1' -Activo $cfg.Cristal
Copy-Item -Path 'C:\DeckWindows\temas\*.theme' -Destination "$env:SystemRoot\Resources\Themes" -Force
foreach ($f in Get-ChildItem -Path 'C:\DeckWindows\fuentes\*.ttf') {
    # Si ya está en uso no se puede sustituir, ni hace falta.
    if (-not (Test-Path -LiteralPath "$env:SystemRoot\Fonts\$($f.Name)")) { Copy-Item -LiteralPath $f.FullName -Destination "$env:SystemRoot\Fonts" }
}
if (-not $cfg.Letra) { Invoke-Reg delete 'HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\FontSubstitutes' /v 'Segoe UI' /f | Out-Null }
Set-Ajustes (Get-Ajustes $cfg 'HKLM\SOFTWARE' 'HKLM\SYSTEM\CurrentControlSet' 'HKCU\Software')
Start-Process -FilePath "$env:SystemRoot\Resources\Themes\deck-$($cfg.Tema).theme"
$colores = "C:\DeckWindows\temas\$($cfg.Tema).reg"
if (Test-Path -LiteralPath $colores) {
    Start-Sleep -Seconds 5   # El tema tiene que haberse aplicado antes.
    Invoke-Reg import $colores | Out-Null
}
# A través de Explorer para que no herede los permisos de administrador.
if ($cfg.Marcos) { Start-Process -FilePath explorer.exe -ArgumentList $marcos }
Write-Host 'Listo. Reinicia la Deck para que se note todo.' -ForegroundColor Green
