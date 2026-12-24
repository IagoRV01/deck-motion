# deck-motion

**La Steam Deck como volante para BeamNG.drive.** Giras la consola para conducir y la
pantalla hace de cuadro de mandos, con velocidad, marcha y revoluciones en directo.

*Use your Steam Deck as a motion steering wheel for BeamNG.drive over Wi-Fi.*

![Cuadro de mandos con la Deck girada a la izquierda](docs/cuadro.png)

- Dirección por giroscopio y acelerómetro, sin que el centro se desvíe
- Gatillos analógicos para acelerar y frenar
- Sin drivers en Windows
- Sin root ni nada que instalar en SteamOS: solo Python estándar, con Steam abierto
- El velocímetro se mantiene derecho aunque gires la consola

## Qué necesitas

- Una Steam Deck en modo Escritorio (probado en el modelo LCD con SteamOS 3.9)
- Google Chrome de Flathub en la Deck, para el cuadro a pantalla completa. Sin él se usa
  el navegador predeterminado
- Un PC con BeamNG.drive en la misma red (probado con Windows 11)
- El mod [Beam-RemotePlus](https://github.com/LucienLassalle/Beam-RemotePlus-Mod)
  (probado con la versión 1.0.1-0.40.4)

## Instalación

### En el PC

1. Descarga `Beam-RemotePlus.zip` de
   [su página de versiones](https://github.com/LucienLassalle/Beam-RemotePlus-Mod/releases/latest).
2. Sin descomprimirlo, arrástralo a la ventana de BeamNG o cópialo en su carpeta `mods`.
3. Activa **Beam-RemotePlus** en el gestor de mods y carga un mapa.

No hace falta la app de Android del mod.

### En la Deck

    git clone https://github.com/IagoRV01/deck-motion.git
    cd deck-motion
    ./deck-motion

Busca el juego en la red y se conecta solo. Levanta la Deck, pulsa **L5** para centrar y
acelera con **R2**.

## Controles

| Control | Acción |
|---|---|
| Girar la Deck | dirección |
| R2 / L2 | acelerar / frenar |
| R4 o R1 / L4 o L1 | subir / bajar marcha |
| R5 | freno de mano (mientras se pulsa) |
| L5 | centrar el volante |
| A | claxon |
| B | cambiar de cámara |
| X | luces |
| Y | recuperar el coche (mantener: rebobina más) |
| Cruceta izquierda / derecha | intermitentes |
| Cruceta arriba / abajo | ráfagas / emergencias |
| View | modo de cambio (arcade, realista...) |
| Menu | arranque |

La barra «Giro hasta el tope» ajusta cuánto hay que girar para llegar al máximo.

## Lanzarlo por SSH

La ventana sale en la pantalla de la Deck. Así sigue abierto aunque cierres la conexión:

    systemd-run --user --collect --unit=deck-motion ~/deck-motion/deck-motion
    systemctl --user stop deck-motion   # para cerrarlo

## Problemas frecuentes

**Se queda en «Buscando BeamNG…».** Indica la IP del PC, por ejemplo
`./deck-motion --host 192.168.1.20`. Si sigue igual, abre el puerto en el firewall de
Windows desde PowerShell como administrador:

    New-NetFirewallRule -DisplayName "Beam-RemotePlus" -Direction Inbound -Protocol UDP -LocalPort 4446 -Action Allow

**El coche no se mueve al conectar.** Pulsa y suelta R5: el mod deja puesto el freno de
mano cuando la Deck se desconecta.

**Gira al revés.** Mira en Opciones > Controles de BeamNG si el eje de dirección de
Beam-RemotePlus está invertido.

## Cómo funciona

- `deckmotion/device.py` enciende el giroscopio y lee el mando por hidraw, 250 veces por
  segundo. Al salir restaura el ajuste original.
- `deckmotion/fusion.py` combina giroscopio y acelerómetro para obtener el ángulo.
- `deckmotion/controls.py` decide qué hace cada botón.
- `deckmotion/beamng.py` habla con el mod por UDP, 60 veces por segundo.
- `deckmotion/web/index.html` es el cuadro de mandos, servido solo en la propia Deck.

Tests: `python3 -m unittest discover -s tests -t .` (con deck-motion cerrado)

## Pendiente

- Modo mando de Wii para Dolphin

## Licencia

[MIT](LICENSE). Proyecto no oficial, sin relación con Valve, BeamNG GmbH ni los autores de
Beam-RemotePlus. El mod no se incluye aquí y tiene su propia licencia.
