# Instala los programas y crea los accesos directos. Lo lanza SetupComplete.cmd como SYSTEM.
$raiz = 'C:\DeckWindows'
Start-Transcript -Path "$raiz\preparar.log" | Out-Null
$cfg = Import-PowerShellDataFile -LiteralPath "$raiz\personalizar.psd1"

foreach ($p in $cfg.Programas | Where-Object { -not $_.PorUsuario }) {
    $exe = "$raiz\programas\$($p.Nombre).exe"
    if (-not (Test-Path -LiteralPath $exe)) { continue }
    Write-Output "Instalando $($p.Nombre)"
    try {
        # Con límite: un instalador colgado dejaría Windows sin terminar de arrancar.
        $proceso = Start-Process -FilePath $exe -ArgumentList $p.Argumentos -PassThru
        if (-not $proceso.WaitForExit(300000)) { Write-Output 'Sigue abierto tras 5 minutos.' }
    } catch { Write-Output "Ha fallado: $_" }
}

& "$raiz\cristal-firefox.ps1" -Activo $cfg.Cristal

if (Test-Path -LiteralPath "$raiz\fastfetch\fastfetch.exe") {
    # Se lee sin expandir para no estropear entradas como %SystemRoot%.
    $entorno = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey('SYSTEM\CurrentControlSet\Control\Session Manager\Environment', $true)
    $path = $entorno.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
    if ($path -notlike "*$raiz\fastfetch*") {
        $entorno.SetValue('Path', "$($path.TrimEnd(';'));$raiz\fastfetch", 'ExpandString')
    }
    $entorno.Close()
}

$shell = New-Object -ComObject WScript.Shell
foreach ($a in @(
        @{ Nombre = 'Modo juego'; Programa = 'deck-modo'; Orden = 'juego'; Icono = 'modo-juego' },
        @{ Nombre = 'Cambiar arranque'; Programa = 'deck-modo'; Orden = 'arranque'; Icono = 'cambiar-arranque' },
        @{ Nombre = 'Widgets'; Programa = 'deck-cristal'; Orden = 'widgets'; Icono = 'widgets' })) {
    foreach ($sitio in "$env:PUBLIC\Desktop", "$env:ProgramData\Microsoft\Windows\Start Menu\Programs") {
        $lnk = $shell.CreateShortcut("$sitio\$($a.Nombre).lnk")
        $lnk.TargetPath = "$raiz\$($a.Programa).exe"
        $lnk.Arguments = $a.Orden
        $lnk.IconLocation = "$raiz\iconos\$($a.Icono).ico"
        $lnk.Save()
    }
}
Stop-Transcript | Out-Null
