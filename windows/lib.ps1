# Funciones de Crear-ISO.ps1 y Aplicar.ps1.

function Write-Paso([string]$Texto) { Write-Host "`n== $Texto" -ForegroundColor Cyan }

function Test-Administrador {
    $yo = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
    $yo.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Select-Edicion($Imagenes, [string]$Nombre) {
    $una = $Imagenes | Where-Object { $_.ImageName -eq $Nombre } | Select-Object -First 1
    if (-not $una) {
        $hay = ($Imagenes | ForEach-Object { "  $($_.ImageName)" }) -join "`n"
        throw "La ISO no trae '$Nombre'. Elige una de estas con -Edicion:`n$hay"
    }
    $una
}

function Assert-Windows10([string]$Version) {
    $v = [version]$Version
    if ($v.Major -ne 10 -or $v.Build -lt 19041 -or $v.Build -ge 20000) {
        throw "Esa ISO es la versión $Version. Hace falta Windows 10, mejor la 22H2."
    }
}

# Acepta los .zip de Valve tal cual o carpetas ya descomprimidas.
function Expand-Drivers([string]$Origen, [string]$Destino) {
    if (Test-Path -LiteralPath $Origen) {
        Get-ChildItem -LiteralPath $Origen -Filter *.zip -File | ForEach-Object {
            Expand-Archive -LiteralPath $_.FullName -DestinationPath (Join-Path $Destino $_.BaseName)
        }
        Get-ChildItem -LiteralPath $Origen -Directory | ForEach-Object {
            Copy-Item -LiteralPath $_.FullName -Destination $Destino -Recurse
        }
    }
    $con = @(); $sin = @()
    foreach ($d in @(Get-ChildItem -LiteralPath $Destino -Directory)) {
        if (Get-ChildItem -LiteralPath $d.FullName -Filter *.inf -Recurse -File) { $con += $d } else { $sin += $d }
    }
    foreach ($d in $sin) {
        Write-Warning "$($d.Name) no trae .inf: tendrás que ejecutar su instalador desde C:\DeckWindows\drivers."
    }
    [pscustomobject]@{ ConInf = $con; SinInf = $sin }
}

function New-Ajuste($Clave, $Nombre, $Valor, $Tipo = 'REG_DWORD') {
    [pscustomobject]@{ Clave = $Clave; Nombre = $Nombre; Valor = $Valor; Tipo = $Tipo }
}

function Test-TemaClaro([string]$Tema) {
    [bool](Select-String -LiteralPath (Join-Path $PSScriptRoot "imagen\temas\deck-$Tema.theme") -Pattern '^SystemMode=Light' -Quiet)
}

# Las tres claves son las de la imagen montada o, desde Aplicar.ps1, las del Windows en marcha.
function Get-Ajustes($Cfg, [string]$Soft, [string]$Sis, [string]$Usu) {
    $tema = $Cfg.Tema
    $claro = [int](Test-TemaClaro $tema)
    $cristal = [int][bool]$Cfg.Cristal
    $cv = "$Usu\Microsoft\Windows\CurrentVersion"

    # Sistema: sin apps patrocinadas ni inicio rápido, y con el reloj en UTC como SteamOS.
    New-Ajuste "$Soft\Policies\Microsoft\Windows\CloudContent" 'DisableWindowsConsumerFeatures' 1
    New-Ajuste "$Soft\Policies\Microsoft\Windows\DataCollection" 'AllowTelemetry' 1
    New-Ajuste "$Soft\Policies\Microsoft\Windows\Windows Search" 'AllowCortana' 0
    New-Ajuste "$Soft\Policies\Microsoft\Windows\System" 'DisableAcrylicBackgroundOnLogon' 1
    New-Ajuste "$Soft\Microsoft\Windows\CurrentVersion\PersonalizationCSP" 'LockScreenImagePath' "C:\DeckWindows\temas\$($Cfg.Fondo).jpg" 'REG_SZ'
    New-Ajuste "$Soft\Microsoft\Windows\CurrentVersion\PersonalizationCSP" 'LockScreenImageStatus' 1
    New-Ajuste "$Sis\Control\TimeZoneInformation" 'RealTimeIsUniversal' 1
    New-Ajuste "$Sis\Control\Session Manager\Power" 'HiberbootEnabled' 0

    # Usuario: se aplica a cada cuenta nueva.
    New-Ajuste "$Usu\Policies\Microsoft\Windows\Personalization" 'ThemeFile' "C:\Windows\Resources\Themes\deck-$tema.theme" 'REG_SZ'
    New-Ajuste "$cv\Themes\Personalize" 'AppsUseLightTheme' $claro
    New-Ajuste "$cv\Themes\Personalize" 'SystemUsesLightTheme' $claro
    # Con cristal se ve el fondo a través de la barra; sin él, lleva el color del tema.
    New-Ajuste "$cv\Themes\Personalize" 'EnableTransparency' $cristal
    New-Ajuste "$cv\Themes\Personalize" 'ColorPrevalence' (1 - $cristal)
    New-Ajuste "$Soft\Microsoft\Windows\CurrentVersion\Explorer\Advanced" 'UseOLEDTaskbarTransparency' $cristal
    # Opacidad de la consola, de 77 a 255.
    New-Ajuste "$($Usu -replace '\\Software$')\Console" 'WindowAlpha' $(if ($cristal) { 218 } else { 255 })
    New-Ajuste "$cv\Run" 'DeckCristal' 'C:\DeckWindows\deck-cristal.exe' 'REG_SZ'
    # «Widgets» al pulsar con el botón derecho en el escritorio.
    $menu = "$Soft\Classes\DesktopBackground\Shell\DeckWidgets"
    New-Ajuste $menu 'MUIVerb' 'Widgets' 'REG_SZ'
    New-Ajuste $menu 'Icon' 'C:\DeckWindows\iconos\widgets.ico' 'REG_SZ'
    New-Ajuste "$menu\command" '' 'C:\DeckWindows\deck-cristal.exe widgets' 'REG_SZ'
    New-Ajuste "$cv\Explorer\Advanced" 'HideFileExt' 0
    New-Ajuste "$cv\Explorer\Advanced" 'ShowTaskViewButton' 0
    New-Ajuste "$cv\Search" 'SearchboxTaskbarMode' 0
    # Noticias e intereses, con la política: Windows no deja cambiar el ajuste de cada cuenta.
    New-Ajuste "$Soft\Policies\Microsoft\Windows\Windows Feeds" 'EnableFeeds' 0
    New-Ajuste "$cv\ContentDeliveryManager" 'SilentInstalledAppsEnabled' 0
    New-Ajuste "$cv\ContentDeliveryManager" 'SystemPaneSuggestionsEnabled' 0
    New-Ajuste "$cv\ContentDeliveryManager" 'SubscribedContent-338388Enabled' 0
    New-Ajuste "$Usu\Microsoft\GameBar" 'AutoGameModeEnabled' 1
    New-Ajuste "$cv\BackgroundAccessApplications" 'GlobalUserDisabled' 1

    # Las ventanas que piden Segoe UI reciben la letra elegida. Hay que vaciar sus entradas
    # porque Windows solo sustituye una letra que no encuentra. Los ficheros no se tocan.
    $nt = "$Soft\Microsoft\Windows NT\CurrentVersion"
    foreach ($f in @(
            @('Segoe UI (TrueType)', 'segoeui.ttf'), @('Segoe UI Bold (TrueType)', 'segoeuib.ttf'),
            @('Segoe UI Italic (TrueType)', 'segoeuii.ttf'), @('Segoe UI Bold Italic (TrueType)', 'segoeuiz.ttf'))) {
        New-Ajuste "$nt\Fonts" $f[0] $(if ($Cfg.Letra) { '' } else { $f[1] }) 'REG_SZ'
    }
    New-Ajuste "$nt\Fonts" 'Rounded Mplus 1c (TrueType)' 'deck-Regular.ttf' 'REG_SZ'
    New-Ajuste "$nt\Fonts" 'Rounded Mplus 1c Bold (TrueType)' 'deck-Bold.ttf' 'REG_SZ'
    if ($Cfg.Letra) { New-Ajuste "$nt\FontSubstitutes" 'Segoe UI' $Cfg.Letra 'REG_SZ' }

    # Las barras de título con color propio las pone después NOMBRE.reg, si el tema lo trae.
    New-Ajuste "$Usu\Microsoft\Windows\DWM" 'ColorPrevalence' 0

    foreach ($s in $Cfg.QuitarServicios) { New-Ajuste "$Sis\Services\$s" 'Start' 4 }
    if ($Cfg.QuitarEdge) { New-Ajuste "$Soft\Microsoft\EdgeUpdate" 'DoNotUpdateToEdgeWithChromium' 1 }
}

# reg.exe avisa por la salida de errores y, con 'Stop', PowerShell 5.1 lo toma por un fallo.
function Invoke-Reg {
    $ErrorActionPreference = 'Continue'
    & reg.exe @args 2>&1 | Out-Null
    -not $LASTEXITCODE
}

# Windows protege algunos valores y la lista cambia. Uno que no se deja escribir no tira por la
# borda la ISO entera: se avisa y se sigue, salvo que sea imprescindible.
function Set-Ajustes($Ajustes, [switch]$Imprescindible) {
    foreach ($a in $Ajustes) {
        # Un servicio que no está en esta edición no se crea a medias.
        if ($a.Clave -like '*\Services\*' -and -not (Invoke-Reg query $a.Clave)) { continue }
        # PowerShell 5.1 se come los argumentos vacíos: sin /d, reg.exe escribe un valor vacío.
        $valor = @(if ("$($a.Valor)") { '/d', $a.Valor })
        $nombre = @(if ($a.Nombre) { '/v', $a.Nombre } else { '/ve' })
        if (-not (Invoke-Reg add $a.Clave @nombre /t $a.Tipo @valor /f)) {
            $fallo = "No se ha podido escribir $($a.Clave)\$($a.Nombre)."
            if ($Imprescindible) { throw $fallo }
            Write-Warning "$fallo Se sigue sin ese ajuste."
        }
    }
}

# Edge no se puede desinstalar de forma normal. En la imagen basta con borrar sus carpetas
# y sus entradas del registro, porque todavía no se ha usado.
function Remove-Edge([string]$Montaje, [string]$Soft, [string]$Sis) {
    foreach ($c in 'Edge', 'EdgeCore', 'EdgeUpdate') {
        $carpeta = Join-Path $Montaje "Program Files (x86)\Microsoft\$c"
        if (Test-Path -LiteralPath $carpeta) { Remove-Item -LiteralPath $carpeta -Recurse -Force }
    }
    $menu = Join-Path $Montaje 'ProgramData\Microsoft\Windows\Start Menu\Programs\Microsoft Edge.lnk'
    if (Test-Path -LiteralPath $menu) { Remove-Item -LiteralPath $menu -Force }
    foreach ($k in "$Soft\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge",
        "$Soft\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge Update",
        "$Sis\Services\edgeupdate", "$Sis\Services\edgeupdatem") {
        Invoke-Reg delete $k /f | Out-Null
    }
}

function Save-Descarga([string]$Url, [string]$Fichero) {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $Fichero
}

function Save-Programas($Programas, [string]$Destino) {
    New-Item -ItemType Directory -Path $Destino -Force | Out-Null
    foreach ($p in $Programas) {
        Write-Host "  $($p.Nombre)"
        $exe = Join-Path $Destino "$($p.Nombre).exe"
        Save-Descarga $p.Url $exe
        $firma = Get-AuthenticodeSignature -LiteralPath $exe
        if ($firma.Status -ne 'Valid' -or $firma.SignerCertificate.Subject -notmatch "O=`"?$($p.Firma)") {
            Remove-Item -LiteralPath $exe
            throw "El instalador de $($p.Nombre) no lleva la firma de $($p.Firma)."
        }
    }
}

function Save-ConHash([string]$Url, [string]$Sha256, [string]$Fichero) {
    Save-Descarga $Url $Fichero
    if ((Get-FileHash -LiteralPath $Fichero -Algorithm SHA256).Hash -ne $Sha256) {
        Remove-Item -LiteralPath $Fichero
        throw "La descarga de $Url no coincide con el hash esperado."
    }
}

# Configuración que lee deck-modo.exe.
function Get-ModoIni($Cfg) {
    $m = $Cfg.ModoJuego
    "escritorio_detras=$($m.EscritorioDetras)"
    "espera=$($m.Espera)"
    "titulo=$($m.Titulo)"
    foreach ($p in $m.Arrancar) { "arrancar=$p" }
    foreach ($p in $Cfg.Programas | Where-Object { $_.PorUsuario }) {
        "instalar=C:\DeckWindows\programas\$($p.Nombre).exe $($p.Argumentos)"
    }
}

# Los widgets y marcos de fábrica, que lee deck-cristal.exe.
$Widgets = 'Tiempo', 'Reloj', 'Calendario', 'Bateria', 'Notas', 'Mundial', 'Recordatorios', 'Fotos'
function Get-WidgetsIni($Cfg) {
    foreach ($w in $Cfg.Widgets | Where-Object { $_ -notin $Widgets }) { throw "No existe el widget '$w'." }
    "marcos=$([bool]$Cfg.Marcos)"
    "widgets=$([bool]$Cfg.Widgets)"
    "ciudad=$($Cfg.Ciudad)"
    foreach ($w in $Cfg.Widgets) { "$($w.ToLower())=1" }
}

# Deja en Destino (C:\DeckWindows) todo lo que no se descarga.
function Copy-Imagen([string]$Repo, $Cfg, [string]$Destino) {
    if (-not (Test-Path -LiteralPath (Join-Path $Repo "imagen\temas\deck-$($Cfg.Tema).theme"))) {
        throw "No existe el tema '$($Cfg.Tema)'."
    }
    if (-not (Test-Path -LiteralPath (Join-Path $Repo "imagen\temas\$($Cfg.Fondo).jpg"))) {
        throw "No existe el fondo '$($Cfg.Fondo)'."
    }
    New-Item -ItemType Directory -Path $Destino -Force | Out-Null
    Copy-Item -Path (Join-Path $Repo 'imagen\*') -Destination $Destino -Recurse -Force
    Copy-Item -LiteralPath (Join-Path $Repo 'personalizar.psd1') -Destination $Destino -Force
    # El cristal de Firefox usa siempre este nombre, sea cual sea el fondo.
    Copy-Item -LiteralPath (Join-Path $Repo "imagen\temas\$($Cfg.Fondo).jpg") -Destination (Join-Path $Destino 'temas\actual.jpg') -Force
    # El tema elegido lleva el fondo elegido. Latin1 conserva las tildes del fichero.
    $tema = Join-Path (Resolve-Path -LiteralPath $Destino).ProviderPath "temas\deck-$($Cfg.Tema).theme"
    $latin1 = [Text.Encoding]::GetEncoding(28591)
    $texto = [IO.File]::ReadAllText($tema, $latin1) -replace '(?m)^Wallpaper=[^\r\n]*', "Wallpaper=C:\DeckWindows\temas\$($Cfg.Fondo).jpg"
    [IO.File]::WriteAllText($tema, $texto, $latin1)
    Get-WidgetsIni $Cfg | Out-File -LiteralPath (Join-Path $Destino 'widgets.ini') -Encoding utf8
    Get-ModoIni $Cfg | Out-File -LiteralPath (Join-Path $Destino 'modo.ini') -Encoding utf8
}

function Close-Colmenas([string[]]$Claves) {
    foreach ($c in $Claves) {
        $cerrada = $false
        for ($i = 0; $i -lt 10 -and -not $cerrada; $i++) {
            if ($i) { Start-Sleep -Seconds 1 }
            [gc]::Collect()
            $cerrada = Invoke-Reg unload $c
        }
        if (-not $cerrada) { Write-Warning "No se ha podido cerrar $c." }
    }
}

# oscdimg crea ISOs arrancables. Se usa el del ADK o, si no está, el de los servidores de
# Microsoft: la misma URL y el mismo hash que el paquete Microsoft.OSCDIMG de winget.
function Get-Oscdimg([string]$Carpeta) {
    $adk = "${env:ProgramFiles(x86)}\Windows Kits\10\Assessment and Deployment Kit\Deployment Tools\amd64\Oscdimg\oscdimg.exe"
    if (Test-Path -LiteralPath $adk) { return $adk }
    $exe = Join-Path $Carpeta 'oscdimg.exe'
    Save-ConHash 'https://msdl.microsoft.com/download/symbols/oscdimg.exe/688CABB065000/oscdimg.exe' `
        '2000160B2C5044691B2F9A0AC308E5207F273D4880A572457AF16D05886BA861' $exe
    $exe
}
