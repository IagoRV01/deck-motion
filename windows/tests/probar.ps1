<#
  Recorre Crear-ISO.ps1 entero con las herramientas de Windows simuladas y comprueba qué ha
  hecho. No necesita Windows ni una ISO:  pwsh windows/tests/probar.ps1
#>
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot
$tmp = Join-Path ([IO.Path]::GetTempPath()) "deck-prueba-$PID"
$script:fallos = 0
$global:hechos = [Collections.Generic.List[string]]::new()
$global:firmante = @{}

function Comprobar([string]$Que, $Bien) {
    if ($Bien) { Write-Host "  bien  $Que" } else { Write-Host "  MAL   $Que" -ForegroundColor Red; $script:fallos++ }
}
function Falla([scriptblock]$Que, [string]$Mensaje) {
    try { & $Que *> $null; $false } catch { $_.Exception.Message -like "*$Mensaje*" }
}
function Crear([string]$Ruta, $Texto = 'x') {
    New-Item -ItemType File -Path $Ruta -Force -Value $Texto | Out-Null
}

# --- Un Windows de mentira. Las funciones mandan sobre los comandos del mismo nombre. ---
$iso = Join-Path $tmp 'oficial'
Crear "$iso/sources/install.esd"; Crear "$iso/boot/etfsboot.com"; Crear "$iso/efi/microsoft/boot/efisys.bin"
Crear "$tmp/Win10.iso"
$global:isoFalsa = $iso
$env:TEMP = $tmp

function global:Mount-DiskImage { [CmdletBinding()]param($ImagePath, [switch]$PassThru) $global:hechos.Add('montar iso'); 'iso' }
function global:Get-Volume { [CmdletBinding()]param([Parameter(ValueFromPipeline)]$i) process { [pscustomobject]@{ DriveLetter = 'Q' } } }
function global:Dismount-DiskImage { [CmdletBinding()]param($ImagePath) $global:hechos.Add('desmontar iso') }
function global:robocopy { Copy-Item "$global:isoFalsa/*" $args[1] -Recurse -Exclude install.esd; $global:LASTEXITCODE = 1 }
function global:attrib { $global:LASTEXITCODE = 0 }
function global:Get-WindowsImage {
    param($ImagePath, $Index)
    if ($Index) { return [pscustomobject]@{ Version = $global:version } }
    [pscustomobject]@{ ImageName = 'Windows 10 Home'; ImageIndex = 1 }, [pscustomobject]@{ ImageName = 'Windows 10 Pro'; ImageIndex = 6 }
}
function global:Export-WindowsImage {
    param($SourceImagePath, $SourceIndex, $DestinationImagePath, $CompressionType)
    $global:hechos.Add("exportar $SourceIndex")
}
function global:Mount-WindowsImage {
    param($ImagePath, $Index, $Path)
    foreach ($d in 'Windows/Resources/Themes', 'Windows/System32/config', 'Windows/Fonts', 'Users/Default', 'Program Files (x86)/Microsoft/Edge/Application',
        'Program Files (x86)/Microsoft/EdgeUpdate', 'Program Files (x86)/Otro') { New-Item -ItemType Directory "$Path/$d" -Force | Out-Null }
}
function global:Dismount-WindowsImage {
    param($Path, [switch]$Save, [switch]$Discard)
    $global:hechos.Add("desmontar imagen guardar=$Save")
    if ($Save) { Copy-Item $Path $global:foto -Recurse }
}
function global:Add-WindowsDriver {
    param($Path, $Driver, [switch]$Recurse, [switch]$ForceUnsigned)
    $global:hechos.Add("driver $(Split-Path $Driver -Leaf) sinfirma=$ForceUnsigned")
}
function global:Get-AppxProvisionedPackage {
    param($Path)
    'Microsoft.People', 'Microsoft.WindowsStore', 'Microsoft.XboxGamingOverlay' | ForEach-Object { [pscustomobject]@{ DisplayName = $_; PackageName = "$_-1" } }
}
function global:Remove-AppxProvisionedPackage { param($Path, $PackageName) $global:hechos.Add("quitar $PackageName") }
function global:dism.exe { $global:hechos.Add("dism $args"); $global:LASTEXITCODE = 0 }
function global:reg.exe {
    $global:hechos.Add("reg $args")
    $global:LASTEXITCODE = [int]($args[0] -eq 'query' -and $args[1] -like '*\Fax')
}
function global:Invoke-WebRequest {
    [CmdletBinding()]param($Uri, $OutFile, [switch]$UseBasicParsing)
    if ($Uri -like '*.zip') { Crear "$OutFile.d/fastfetch.exe"; Compress-Archive "$OutFile.d/*" $OutFile } else { Crear $OutFile $Uri }
}
function global:Get-FileHash { param($LiteralPath, $Algorithm) [pscustomobject]@{ Hash = $global:hash[[IO.Path]::GetExtension($LiteralPath)] } }
function global:Get-AuthenticodeSignature {
    param($LiteralPath)
    $quien = $global:firmante[[IO.Path]::GetFileNameWithoutExtension($LiteralPath)]
    [pscustomobject]@{ Status = 'Valid'; SignerCertificate = [pscustomobject]@{ Subject = "CN=x, O=$quien, C=US" } }
}
New-PSDrive -Name Q -PSProvider FileSystem -Root $iso -Scope Global | Out-Null

# Crear-ISO.ps1 se copia para simular también lo que depende de permisos y de oscdimg.
$copia = Join-Path $tmp 'windows'
New-Item -ItemType Directory $copia | Out-Null
Copy-Item "$repo/*" $copia -Recurse -Exclude modo-juego, cristal, tests, drivers
Add-Content "$copia/lib.ps1" @'

function Test-Administrador { $true }
function Get-Oscdimg([string]$Carpeta) { 'oscdimg-falso' }
'@
function global:oscdimg-falso { $global:hechos.Add("oscdimg $args"); Set-Content $args[-1] 'iso'; $global:LASTEXITCODE = 0 }
Crear "$copia/drivers/wifi/netrtw.inf"; Crear "$copia/drivers/lector/setup.exe"

$cfg = Import-PowerShellDataFile "$repo/personalizar.psd1"
function Preparar {
    $global:hechos.Clear()
    $global:foto = Join-Path $tmp "foto-$(Get-Random)"
    $global:version = '10.0.19045.2965'
    $global:hash = @{ '.zip' = $cfg.Fastfetch.Sha256 }
    $global:firmante = @{ Steam = 'Valve Corp.'; Firefox = 'Mozilla Corporation'; Discord = 'Discord Inc.' }
}
function Crear-Iso([string]$Nombre) { & "$copia/Crear-ISO.ps1" -Iso "$tmp/Win10.iso" -Salida "$tmp/$Nombre.iso" -WarningAction SilentlyContinue }
function Hecho([string]$Patron) { [bool]($global:hechos -like $Patron) }

try {
    Write-Host 'ISO completa'
    Preparar; Crear-Iso 'uno' 6> $null
    $d = "$global:foto/DeckWindows"
    Comprobar 'crea la ISO' (Test-Path "$tmp/uno.iso")
    Comprobar "usa la edición $($cfg.Edicion)" (Hecho $(if ($cfg.Edicion -like '*Pro') { 'exportar 6' } else { 'exportar 1' }))
    Comprobar 'mete los drivers con .inf, solo firmados' ((Hecho 'driver wifi sinfirma=False') -and -not (Hecho 'driver lector*'))
    Comprobar 'deja los demás drivers a mano' (Test-Path "$d/drivers/lector/setup.exe")
    Comprobar 'quita el relleno y respeta Store y Xbox' ((Hecho 'quitar Microsoft.People*') -and -not (Hecho 'quitar *Store*') -and -not (Hecho 'quitar *Xbox*'))
    Comprobar 'lleva los programas' (-not ($cfg.Programas | Where-Object { -not (Test-Path "$d/programas/$($_.Nombre).exe") }))
    Comprobar 'lleva Fastfetch y su configuración' ((Test-Path "$d/fastfetch/fastfetch.exe") -and (Test-Path "$global:foto/Users/Default/.config/fastfetch/config.jsonc"))
    Comprobar 'lleva el modo juego' ((Test-Path "$d/deck-modo.exe") -and (Test-Path "$d/modo.ini"))
    Comprobar 'lleva SetupComplete y los temas' ((Test-Path "$global:foto/Windows/Setup/Scripts/SetupComplete.cmd") -and (Test-Path "$global:foto/Windows/Resources/Themes/deck-$($cfg.Tema).theme"))
    Comprobar 'ancla los programas en la barra' (Test-Path "$global:foto/Users/Default/AppData/Local/Microsoft/Windows/Shell/LayoutModification.xml")
    Comprobar 'el fondo del cristal es el elegido' ((Get-Item "$d/temas/actual.jpg").Length -eq (Get-Item "$repo/imagen/temas/$($cfg.Fondo).jpg").Length)
    Comprobar 'aplica el cristal' (Hecho "reg add *EnableTransparency*/d $([int]$cfg.Cristal) *")
    Comprobar 'lleva el cristal y los widgets' ((Test-Path "$d/deck-cristal.exe") -and (Hecho 'reg add *Run /v DeckCristal*') -and -not ($cfg.Widgets | Where-Object { (Get-Content "$d/widgets.ini") -notcontains "$($_.ToLower())=1" }))
    Comprobar 'abre el panel desde el escritorio' (Hecho 'reg add *DeckWidgets\command /ve *deck-cristal.exe widgets*')
    Comprobar 'hay icono para cada acceso directo' (-not (Select-String -Path "$repo/imagen/preparar.ps1" -Pattern "Icono = '([\w-]+)'" -AllMatches | ForEach-Object Matches | Where-Object { -not (Test-Path "$d/iconos/$($_.Groups[1].Value).ico") }))
    $tema = Get-Content "$global:foto/Windows/Resources/Themes/deck-$($cfg.Tema).theme"
    Comprobar 'el tema lleva el fondo elegido' ($tema -contains "Wallpaper=C:\DeckWindows\temas\$($cfg.Fondo).jpg")
    Comprobar 'lleva la letra redondeada' ((Test-Path "$global:foto/Windows/Fonts/deck-Regular.ttf") -and (Hecho "reg add *FontSubstitutes /v Segoe UI*$($cfg.Letra)*"))
    Comprobar 'vacía Segoe UI sin borrar ficheros' (Hecho 'reg add *Fonts /v Segoe UI (TrueType) /t REG_SZ /f')
    Comprobar 'pone los colores de ventana tras el tema' ((Hecho 'reg add *RunOnce /v DeckColores*') -eq (Test-Path "$repo/imagen/temas/$($cfg.Tema).reg"))
    Comprobar 'quita Edge y nada más' (-not (Test-Path "$global:foto/Program Files (x86)/Microsoft/Edge") -and (Test-Path "$global:foto/Program Files (x86)/Otro"))
    Comprobar 'pone Firefox por defecto' (Hecho 'dism *Import-DefaultAppAssociations*')
    Comprobar 'no toca lo que Windows protege' (-not ($global:hechos -match 'ShellFeedsTaskbarViewMode|TaskbarDa|UserChoice|UCPD'))
    Comprobar 'no crea servicios que no existen' ((Hecho 'reg add *Services\DiagTrack*') -and -not (Hecho 'reg add *Services\Fax*'))
    Comprobar 'no toca Defender, el arranque ni la firma de drivers' (-not ($global:hechos -match 'Defender|bcdedit|testsigning|DeviceGuard|BEService'))
    Comprobar 'cierra las tres colmenas antes de guardar' (@($global:hechos -like 'reg unload*').Count -eq 3 -and $global:hechos.FindLastIndex({ $args[0] -like 'reg unload*' }) -lt $global:hechos.IndexOf('desmontar imagen guardar=True'))
    Comprobar 'borra la carpeta temporal' (-not (Test-Path "$tmp/deck-windows"))

    Write-Host 'Cuando algo va mal'
    $regNormal = ${function:global:reg.exe}
    function global:reg.exe {
        $global:hechos.Add("reg $args")
        $global:LASTEXITCODE = [int]("$args" -like $global:bloqueado)
    }
    Preparar; $global:bloqueado = 'add *GameBar*'; Crear-Iso 'protegido' 6> $null 3> $null
    Comprobar 'un ajuste protegido por Windows no para la ISO' ((Test-Path "$tmp/protegido.iso") -and (Hecho 'reg add *RunOnce /v DeckWindows*'))
    Preparar; $global:bloqueado = 'add *RunOnce /v DeckWindows*'
    Comprobar 'sin el primer inicio no hace la ISO' (Falla { Crear-Iso 'dos' } 'No se ha podido escribir')
    ${function:global:reg.exe} = $regNormal
    Preparar; $global:firmante.Steam = 'Otro'
    Comprobar 'rechaza un instalador con otra firma' (Falla { Crear-Iso 'dos' } 'no lleva la firma')
    Preparar; $global:hash['.zip'] = 'otro'
    Comprobar 'rechaza un Fastfetch con otro hash' (Falla { Crear-Iso 'dos' } 'no coincide')
    Preparar; $global:version = '10.0.26100.1'
    Comprobar 'rechaza Windows 11 y desmonta la ISO' ((Falla { Crear-Iso 'dos' } 'Hace falta Windows 10') -and (Hecho 'desmontar iso'))
    Preparar; function global:dism.exe { $global:LASTEXITCODE = 5 }
    Comprobar 'si falla a medias descarta la imagen' ((Falla { Crear-Iso 'dos' } 'dism: 5') -and (Hecho 'desmontar imagen guardar=False'))
    Comprobar 'y limpia' (-not (Test-Path "$tmp/deck-windows") -and -not (Test-Path "$tmp/dos.iso"))
    Comprobar 'no pisa una ISO anterior' (Falla { Crear-Iso 'uno' } 'Ya existe')
} finally {
    Remove-PSDrive Q -ErrorAction SilentlyContinue
    Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
if ($script:fallos) { Write-Host "`n$($script:fallos) fallos" -ForegroundColor Red; exit 1 }
Write-Host "`nTodo bien" -ForegroundColor Green
