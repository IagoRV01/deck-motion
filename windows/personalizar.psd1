# Todo lo que se puede cambiar sin tocar los scripts. Después:
#   - para una ISO nueva:            .\Crear-ISO.ps1 -Iso ...
#   - en una Deck ya instalada:      .\Aplicar.ps1
@{
    # Tal como la llama la ISO: 'Windows 10 Home', 'Windows 10 Pro'...
    Edicion = 'Windows 10 Pro'

    # Colores de las ventanas: wii (blanco y celeste), noche, neon o ambar.
    Tema = 'wii'

    # Fondo de pantalla, aparte del tema: noche, neon o ambar (imagen\temas\NOMBRE.jpg).
    Fondo = 'noche'

    # Letra de todo el sistema. Con '' se queda la de Windows (Segoe UI).
    Letra = 'Rounded Mplus 1c'

    # Cristal en la barra de tareas, el menú Inicio, la consola y las pestañas de Firefox.
    # Solo usa ajustes de Windows y de Firefox: nada que se meta en otros programas, porque
    # eso puede impedir que arranquen juegos con BattlEye.
    Cristal = $true

    # Cristal líquido en las ventanas y las apps, y widgets en el escritorio. Los pone
    # deck-cristal.exe, que lo quita todo mientras hay un juego abierto. Esto es solo lo que
    # viene de fábrica: cada cuenta lo cambia en el panel «Widgets», y lo suyo manda.
    Marcos = $true
    # Tiempo, Reloj, Calendario, Bateria, Notas, Mundial, Recordatorios, Fotos. Con @(), ninguno.
    Widgets = 'Tiempo', 'Reloj', 'Calendario', 'Bateria', 'Recordatorios', 'Notas'
    # Para el widget del tiempo. El nombre se envía a Open-Meteo. También se escribe en el panel.
    Ciudad = ''

    ModoJuego = @{
        # $false ahorra la memoria del escritorio mientras juegas. Con $true funcionan
        # también Game Pass, la barra de juegos y el teclado táctil de Windows.
        EscritorioDetras = $false
        # Segundos que se espera a Steam antes de ir al escritorio.
        Espera = 90
        # Texto que aparece en el título de la ventana de Big Picture.
        Titulo = 'Big Picture'
        # Programas que se abren junto al modo juego, por ejemplo 'C:\Ruta\programa.exe'.
        Arrancar = @()
    }

    # Se descargan al crear la ISO y se comprueba quién los firma.
    # PorUsuario: se instala en el primer inicio de cada cuenta.
    Programas = @(
        @{ Nombre = 'Steam'; Argumentos = '/S'; Firma = 'Valve'
            Url = 'https://cdn.akamai.steamstatic.com/client/installer/SteamSetup.exe' }
        @{ Nombre = 'Firefox'; Argumentos = '/S'; Firma = 'Mozilla'
            Url = 'https://download.mozilla.org/?product=firefox-latest-ssl&os=win64&lang=es-ES' }
        @{ Nombre = 'Discord'; Argumentos = '-s'; Firma = 'Discord'; PorUsuario = $true
            Url = 'https://discord.com/api/downloads/distributions/app/installers/latest?channel=stable&platform=win&arch=x64' }
    )

    # No va firmado, así que se fija la versión con su hash.
    Fastfetch = @{
        Url = 'https://github.com/fastfetch-cli/fastfetch/releases/download/2.73.1/fastfetch-windows-amd64.zip'
        Sha256 = '1fa6d2e258d128c4853aa28e1adaa66e67aaa407efa87b30a4d742c71f3e593c'
    }

    QuitarEdge = $true
    QuitarOneDrive = $true

    # Se quedan la Store, Xbox, la barra de juegos, los códecs, Defender y Windows Update:
    # los usan Game Pass y varios anti-cheats.
    QuitarApps = @(
        'Microsoft.549981C3F5F10'           # Cortana
        'Microsoft.BingWeather', 'Microsoft.GetHelp', 'Microsoft.Getstarted', 'Microsoft.Microsoft3DViewer'
        'Microsoft.MicrosoftOfficeHub', 'Microsoft.MicrosoftSolitaireCollection', 'Microsoft.MixedReality.Portal'
        'Microsoft.Office.OneNote', 'Microsoft.People', 'Microsoft.SkypeApp', 'Microsoft.Wallet'
        'microsoft.windowscommunicationsapps', 'Microsoft.WindowsFeedbackHub', 'Microsoft.WindowsMaps'
        'Microsoft.YourPhone', 'Microsoft.ZuneVideo'
    )

    # Servicios que solo gastan memoria aquí: telemetría, mapas, modo demo, fax e índice de
    # búsqueda. No añadas SysMain: también se encarga de comprimir la memoria.
    QuitarServicios = @('DiagTrack', 'MapsBroker', 'RetailDemo', 'Fax', 'WSearch')
}
