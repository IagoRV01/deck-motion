<#
.SYNOPSIS
  Crea una ISO de Windows 10 preparada para la Steam Deck a partir de la oficial.
.DESCRIPTION
  Se ejecuta en un PC con Windows, en PowerShell como administrador. No modifica la ISO
  original ni el PC: trabaja en una carpeta temporal y la borra al terminar.
  Lo personalizable está en personalizar.psd1.
.EXAMPLE
  .\Crear-ISO.ps1 -Iso C:\Descargas\Win10_22H2.iso
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Iso,
    [string]$Drivers = (Join-Path $PSScriptRoot 'drivers'),
    [string]$Salida = (Join-Path $PSScriptRoot 'Windows10-Deck.iso'),
    [string]$Trabajo = (Join-Path $env:TEMP 'deck-windows')
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
. (Join-Path $PSScriptRoot 'lib.ps1')
$cfg = Import-PowerShellDataFile -LiteralPath (Join-Path $PSScriptRoot 'personalizar.psd1')

if (-not (Test-Administrador)) { throw 'Abre PowerShell como administrador y vuelve a probar.' }
$Iso = (Resolve-Path -LiteralPath $Iso).ProviderPath
if (Test-Path -LiteralPath $Salida) { throw "Ya existe $Salida. Muévela o elige otro nombre con -Salida." }
# La carpeta se borra al terminar, así que nunca se usa una que ya tenga cosas.
if (Test-Path -LiteralPath $Trabajo) {
    throw "Ya existe la carpeta $Trabajo. Si es de un intento anterior, bórrala, o elige otra con -Trabajo."
}

$contenido = Join-Path $Trabajo 'iso'
$montaje = Join-Path $Trabajo 'montaje'
$sueltos = Join-Path $Trabajo 'drivers'
$wim = Join-Path $contenido 'sources\install.wim'
$montada = $false
$isoMontada = $false
$colmenas = @()

New-Item -ItemType Directory -Path $contenido, $montaje, $sueltos | Out-Null
$libre = (Get-Item -LiteralPath $Trabajo).PSDrive.Free
if ($libre -lt 30GB) {
    Remove-Item -LiteralPath $Trabajo -Recurse -Force
    throw 'Hacen falta unos 30 GB libres. Usa -Trabajo para elegir otro disco.'
}

try {
    # Lo primero, para no descubrir media hora después que falla una descarga.
    Write-Paso 'Descargando los programas'
    $programas = Join-Path $Trabajo 'programas'
    Save-Programas $cfg.Programas $programas
    $zip = Join-Path $Trabajo 'fastfetch.zip'
    Save-ConHash $cfg.Fastfetch.Url $cfg.Fastfetch.Sha256 $zip
    $oscdimg = Get-Oscdimg -Carpeta $Trabajo

    Write-Paso 'Copiando la ISO oficial'
    $volumen = Mount-DiskImage -ImagePath $Iso -PassThru | Get-Volume
    $isoMontada = $true
    $origen = "$($volumen.DriveLetter):\"
    & robocopy $origen $contenido /E /XF install.wim install.esd /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "No se ha podido copiar la ISO (robocopy: $LASTEXITCODE)." }
    & attrib -R (Join-Path $contenido '*') /S /D

    $imagen = @('install.wim', 'install.esd') |
        ForEach-Object { Join-Path $origen "sources\$_" } |
        Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    if (-not $imagen) { throw 'Esa ISO no parece de instalación de Windows: falta sources\install.wim o install.esd.' }

    $elegida = Select-Edicion -Imagenes (Get-WindowsImage -ImagePath $imagen) -Nombre $cfg.Edicion
    $detalle = Get-WindowsImage -ImagePath $imagen -Index $elegida.ImageIndex
    Assert-Windows10 -Version $detalle.Version

    Write-Paso "Extrayendo $($elegida.ImageName) (tarda varios minutos)"
    Export-WindowsImage -SourceImagePath $imagen -SourceIndex $elegida.ImageIndex `
        -DestinationImagePath $wim -CompressionType Maximum | Out-Null
    Dismount-DiskImage -ImagePath $Iso | Out-Null
    $isoMontada = $false

    Mount-WindowsImage -ImagePath $wim -Index 1 -Path $montaje | Out-Null
    $montada = $true

    Write-Paso 'Añadiendo los drivers de la Deck'
    $lista = Expand-Drivers -Origen $Drivers -Destino $sueltos
    if ($lista.ConInf) {
        foreach ($d in $lista.ConInf) {
            Write-Host "  $($d.Name)"
            try {
                Add-WindowsDriver -Path $montaje -Driver $d.FullName -Recurse | Out-Null
            } catch {
                Write-Warning "$($d.Name): $($_.Exception.Message) Instálalo a mano desde C:\DeckWindows\drivers."
            }
        }
    } else {
        Write-Warning 'No hay drivers en la carpeta. La ISO saldrá sin ellos: mira el README.'
    }

    Write-Paso 'Quitando las aplicaciones de relleno'
    Get-AppxProvisionedPackage -Path $montaje | Where-Object { $cfg.QuitarApps -contains $_.DisplayName } | ForEach-Object {
        Write-Host "  $($_.DisplayName)"
        Remove-AppxProvisionedPackage -Path $montaje -PackageName $_.PackageName | Out-Null
    }

    Write-Paso "Añadiendo el modo juego, los programas y el tema $($cfg.Tema)"
    $destino = Join-Path $montaje 'DeckWindows'
    Copy-Imagen $PSScriptRoot $cfg $destino
    Copy-Item -LiteralPath $programas -Destination (Join-Path $destino 'programas') -Recurse
    # Los drivers originales van también en el disco, por si hay que instalar alguno a mano.
    Copy-Item -LiteralPath $sueltos -Destination (Join-Path $destino 'drivers') -Recurse
    Expand-Archive -LiteralPath $zip -DestinationPath (Join-Path $destino 'fastfetch') -Force
    Copy-Item -Path (Join-Path $destino 'temas\*.theme') -Destination (Join-Path $montaje 'Windows\Resources\Themes')
    Copy-Item -Path (Join-Path $destino 'fuentes\*.ttf') -Destination (Join-Path $montaje 'Windows\Fonts')
    foreach ($c in @(
            @{ De = 'SetupComplete.cmd'; A = 'Windows\Setup\Scripts' },
            @{ De = 'fastfetch\config.jsonc'; A = 'Users\Default\.config\fastfetch' },
            @{ De = 'barra-de-tareas.xml'; A = 'Users\Default\AppData\Local\Microsoft\Windows\Shell'; Como = 'LayoutModification.xml' })) {
        $a = Join-Path $montaje $c.A
        New-Item -ItemType Directory -Path $a -Force | Out-Null
        if ($c.Como) { $a = Join-Path $a $c.Como }
        Copy-Item -LiteralPath (Join-Path $destino $c.De) -Destination $a -Force
    }
    & dism.exe /English "/Image:$montaje" "/Import-DefaultAppAssociations:$(Join-Path $destino 'navegador.xml')" | Out-Null
    if ($LASTEXITCODE) { throw "No se ha podido poner Firefox como predeterminado (dism: $LASTEXITCODE)." }

    foreach ($c in @(
            @{ Clave = 'HKLM\DECK_SOFTWARE'; Fichero = 'Windows\System32\config\SOFTWARE' },
            @{ Clave = 'HKLM\DECK_SYSTEM'; Fichero = 'Windows\System32\config\SYSTEM' },
            @{ Clave = 'HKLM\DECK_USUARIO'; Fichero = 'Users\Default\NTUSER.DAT' })) {
        if (-not (Invoke-Reg load $c.Clave (Join-Path $montaje $c.Fichero))) { throw "No se ha podido abrir $($c.Fichero)." }
        $colmenas += $c.Clave
    }
    $soft, $sis, $usu = 'HKLM\DECK_SOFTWARE', 'HKLM\DECK_SYSTEM\ControlSet001', 'HKLM\DECK_USUARIO\Software'
    Set-Ajustes (Get-Ajustes $cfg $soft $sis $usu)
    $run = "$usu\Microsoft\Windows\CurrentVersion"
    Set-Ajustes (New-Ajuste "$run\RunOnce" 'DeckWindows' 'C:\DeckWindows\deck-modo.exe bienvenida' 'REG_SZ') -Imprescindible
    # RunOnce va después de aplicar el tema, que si no volvería a cambiar estos colores.
    if (Test-Path -LiteralPath (Join-Path $destino "temas\$($cfg.Tema).reg")) {
        Set-Ajustes (New-Ajuste "$run\RunOnce" 'DeckColores' "reg.exe import C:\DeckWindows\temas\$($cfg.Tema).reg" 'REG_SZ')
    }
    if ($cfg.QuitarOneDrive) { Invoke-Reg delete "$run\Run" /v OneDriveSetup /f | Out-Null }
    if ($cfg.QuitarEdge) {
        try { Remove-Edge $montaje $soft $sis } catch { Write-Warning "Edge no se ha quitado del todo: $($_.Exception.Message)" }
    }
    Close-Colmenas $colmenas
    $colmenas = @()

    Write-Paso 'Guardando la imagen (tarda varios minutos)'
    Dismount-WindowsImage -Path $montaje -Save | Out-Null
    $montada = $false

    Write-Paso 'Creando la ISO'
    $arranque = '2#p0,e,b{0}#pEF,e,b{1}' -f (Join-Path $contenido 'boot\etfsboot.com'),
        (Join-Path $contenido 'efi\microsoft\boot\efisys.bin')
    & $oscdimg -m -o -u2 -udfver102 -lDECKWIN10 "-bootdata:$arranque" $contenido $Salida
    if ($LASTEXITCODE) { throw "oscdimg ha fallado ($LASTEXITCODE)." }

    Write-Host "`nLista: $Salida" -ForegroundColor Green
    Write-Host 'Grábala en un USB con Rufus. Los pasos siguientes están en el README.'
} finally {
    if ($colmenas) { Close-Colmenas $colmenas }
    if ($montada) { Dismount-WindowsImage -Path $montaje -Discard | Out-Null }
    if ($isoMontada) { Dismount-DiskImage -ImagePath $Iso | Out-Null }
    Remove-Item -LiteralPath $Trabajo -Recurse -Force -ErrorAction SilentlyContinue
}
