# Windows 10 para la Steam Deck

Convierte la ISO oficial de Windows 10 en una preparada para la Deck: con drivers, temas,
programas y un modo juego que arranca directo en Steam, sin cargar el escritorio.

> **Sin probar todavía en una Deck ni en un Windows 10 real.** El modo juego se ha probado en Wine con un
> Steam simulado; el cristal y los widgets, en Wine con el Bloc de notas, donde el cristal solo dobla el
> fondo de pantalla y no las ventanas de detrás; el constructor, con las herramientas de Windows simuladas;
> y las pestañas de cristal, en Firefox 162 para Linux.

## Qué trae

- **Modo juego** en Rust: sustituye al escritorio y lo carga al salir de Big Picture. Si Steam
  falla o no aparece, el escritorio sale igualmente
- **Steam, Firefox (predeterminado), Discord y Fastfetch**. Edge y OneDrive, fuera
- **Estilo Wii**: ventanas blancas y celestes, letra redondeada y pestañas de Firefox en forma de
  píldora. También hay temas noche, neón y ámbar, y el fondo se elige aparte
- **Cristal líquido** en las ventanas y las apps, y cristal en la barra de tareas y el menú Inicio
- **Ocho widgets** en el escritorio, con un panel para elegirlos
- Los programas anclados en la barra de tareas, cada uno con su icono
- Sin aplicaciones de relleno ni servicios que solo gastan memoria
- Defender, Windows Update, la Store y Xbox se quedan: los usan los anti-cheats y Game Pass

Todo se cambia en [`personalizar.psd1`](personalizar.psd1).

## Qué necesitas

- Un PC con Windows y unos 30 GB libres
- Un USB de 16 GB, un hub USB-C y, mejor, un teclado
- Una licencia de Windows 10. Aquí no hay ninguna ni se activa nada
- Copia de tus partidas: instalar Windows en el disco interno **borra SteamOS**

## 1. Crear la ISO

1. Descarga Windows 10 de 64 bits de [la página de Microsoft](https://www.microsoft.com/software-download/windows10).
   Desde Windows te dará la herramienta de creación: elige «Crear medios para otro PC» y «Archivo ISO».
2. Descarga los drivers de tu modelo (LCD u OLED) de
   [la página de Valve](https://help.steampowered.com/en/faqs/view/6121-ECCD-D643-BAA8) y deja
   los `.zip` tal cual en `windows\drivers`.
3. Abre PowerShell como administrador en esta carpeta:

       Set-ExecutionPolicy -Scope Process Bypass
       .\Crear-ISO.ps1 -Iso C:\Users\TU_USUARIO\Downloads\Windows.iso

Si un driver no trae `.inf`, el programa avisa. Se instala a mano después, desde
`C:\DeckWindows\drivers`. Pasa con los que solo vienen como `setup.exe`.

## 2. Instalar en la Deck

1. Actualiza SteamOS antes de borrarlo: así actualizas también la BIOS.
2. Graba `Windows10-Deck.iso` en el USB con [Rufus](https://rufus.ie).
3. Con la Deck apagada, mantén **Volumen −** y pulsa **Encendido**. Elige el USB.
4. La pantalla sale girada: es normal hasta el primer inicio.
5. Elige el disco con cuidado. Ese paso no está automatizado a propósito.
6. Crea una cuenta local sin contraseña si quieres que entre sola en el modo juego.

En el primer inicio endereza la pantalla, instala Discord y pregunta si quieres arrancar en
modo juego. Conecta el Wi-Fi antes de abrir Steam.

En el escritorio quedan **Modo juego**, para entrar, y **Cambiar arranque**, para elegir cómo
enciende. Lo que haya pasado al instalar los programas está en `C:\DeckWindows\preparar.log`.

## GTA Online

En SteamOS no se puede jugar porque Rockstar no admite ahí BattlEye. En Windows sí.

- **La primera vez, ábrelo desde el escritorio.** El launcher de Rockstar pide iniciar sesión y
  BattlEye pide permiso de administrador para instalarse.
- Deja BattlEye activado en el launcher de Rockstar (Ajustes > GTA V).
- **No actives el modo de prueba de firmas de Windows** (`testsigning`) para instalar un driver:
  BattlEye no arranca así. Esta ISO solo acepta drivers firmados.
- Los mods, solo en el modo historia y con BattlEye desactivado.
- Cuidado con las herramientas que controlan el ventilador o los vatios, como Steam Deck Tools:
  usan drivers de bajo nivel y [avisan de problemas con anti-cheats](https://steam-deck-tools.ayufan.dev/#anti-cheat-and-antivirus-software).
- Si el launcher de Rockstar se comporta raro en modo juego, pon `EscritorioDetras = $true`.
- Ocupa más de 100 GB.

No he encontrado que GTA Online pida Secure Boot. Otros juegos sí (Battlefield 6, los últimos Call of
Duty), y la Deck lo trae desactivado. Existe
[DeckSecureBoot](https://github.com/downthecrop/DeckSecureBoot), no oficial, que avisa de fallos
de sonido con Windows en la Deck LCD.

## Cambiar cosas después

Edita `personalizar.psd1` y, en la Deck, ejecuta `.\Aplicar.ps1` como administrador. No hace
falta reinstalar. Los programas, las apps que se quitan y Edge solo cambian en una ISO nueva.

## Widgets

Hay ocho: Tiempo, Reloj, Calendario, Batería, Notas, Reloj mundial, Recordatorios y Fotos. Se arrastran
para moverlos y recuerdan el sitio. Para elegir cuáles se ven, quitarlos o volver a ponerlos, abre el
panel **Widgets**: botón derecho en el escritorio o en un widget, o el icono del escritorio. En el mismo
panel se apaga el cristal de las ventanas y se escribe la ciudad del tiempo.

- Los que vienen puestos de fábrica se eligen en `personalizar.psd1` (`Widgets`, `Ciudad`). Lo que
  cambies en el panel manda, y se guarda en `%APPDATA%\DeckCristal`.
- Con ciudad puesta, el widget del tiempo envía su nombre y sus coordenadas a
  [Open-Meteo](https://open-meteo.com). Sin ciudad no se conecta a nada.
- Con un juego abierto desaparecen todos.

## Hasta dónde llega el cristal

Windows 10 no trae cristal ni esquinas redondas para las ventanas. Los pone `deck-cristal.exe`: recorta
la barra de título de cada ventana y coloca detrás un marco propio que dobla lo que hay debajo, como una
lente. No modifica el compositor de Windows ni mete código en otros programas, y quita los marcos
mientras hay un juego abierto. Se apaga en el panel Widgets o con `Marcos = $false`.

- **Barra y borde de cristal:** Explorador, consola, Bloc de notas, WordPad, Paint clásico y diálogos.
- **Solo borde y esquinas:** Steam, Discord, Firefox, Configuración y las apps de la Store, que dibujan su
  propia barra. Por dentro siguen igual, salvo las pestañas de Firefox, que tienen su cristal.
- **Nada:** las ventanas maximizadas y las de programas abiertos como administrador.
- El Explorador pierde los botones pequeños que Windows pone en la barra de título.

Los programas que cambian el compositor quedan descartados por BattlEye: Tarkov, por ejemplo,
[no arranca con DWM_lut abierto](https://insider-gaming.com/tarkov-devs-block-filters/).

## Problemas frecuentes

**Alguna ventana muestra mal las letras.** Pon `Letra = ''` y ejecuta `Aplicar.ps1`: vuelve Segoe UI.

**Pantalla negra al arrancar en modo juego.** Espera 90 segundos: si Steam no aparece, sale el
escritorio. Si no, Ctrl+Alt+Supr > Administrador de tareas > Ejecutar nueva tarea:

    reg delete "HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon" /v Shell /f

y reinicia.

**Game Pass, la barra de juegos o el teclado táctil no van en modo juego.** Necesitan el
escritorio: pon `EscritorioDetras = $true`. Gasta más memoria.

**Ha vuelto Edge.** Puede traerlo una actualización de Windows. Firefox sigue de predeterminado.

**Actualizaciones de seguridad.** Windows 10 solo las recibe apuntándose al
[programa ESU](https://www.microsoft.com/windows/extended-security-updates), hasta el 12 de
octubre de 2027. Está en Configuración > Actualización y seguridad.

## Desarrollo

- `Crear-ISO.ps1` y `lib.ps1` crean la ISO. `Aplicar.ps1` actualiza una Deck ya instalada.
- `imagen/` es lo que acaba en `C:\DeckWindows`.
- `modo-juego/` es el código de `imagen/deck-modo.exe`, y `cristal/`, el de `imagen/deck-cristal.exe`.

      cargo build --release --target x86_64-pc-windows-gnu   # y copiar el .exe a imagen/
      pwsh tests/probar.ps1                                  # no necesita Windows

La letra es [M PLUS Rounded 1c](https://github.com/google/fonts/tree/main/ofl/mplusrounded1c), con
[licencia OFL](imagen/fuentes/OFL.txt).

La ISO no se puede publicar: Windows es de Microsoft. `.gitignore` evita subirla por error.
