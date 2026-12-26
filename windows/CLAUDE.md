# Windows para la Steam Deck: guía para hacer cambios

Iago lo personaliza pidiéndolo por chat. Responde en español.

## Dónde se toca cada cosa

| Petición | Dónde |
|---|---|
| Programas, apps y servicios que se quitan, tema, fondo, letra, cristal, widgets de fábrica, modo juego | `personalizar.psd1` |
| Tema de ventanas nuevo | `imagen/temas/deck-NOMBRE.theme` (cp1252, CRLF) y, si cambia las barras de título, `NOMBRE.reg` |
| Fondo de pantalla nuevo | `imagen/temas/NOMBRE.jpg` a 2560x1600. Es independiente del tema |
| Cristal de las ventanas | `cristal/src/`: `vidrio.rs` es la óptica, `pintura.rs` el marco y `sistema.rs` qué ventanas lo llevan. Recompilar `imagen/deck-cristal.exe` |
| Widgets y su panel | `cristal/src/`: `dibujo.rs` es el aspecto, `escritorio.rs` el comportamiento y `opciones.rs` la lista. Uno nuevo va también en `$Widgets` de `lib.ps1` |
| Pestañas y barras de Firefox | `imagen/firefox/cristal.css` |
| Lo anclado en la barra de tareas | `imagen/barra-de-tareas.xml` |
| Ajustes de Windows por registro | `Get-Ajustes` en `lib.ps1`: sirve para la ISO y para `Aplicar.ps1` |
| Lo que muestra Fastfetch | `imagen/fastfetch/` |
| Comportamiento del modo juego | `modo-juego/src/`, y recompilar `imagen/deck-modo.exe` |

## Reglas

- **GTA Online tiene que funcionar.** Nada de `testsigning`, drivers sin firmar, desactivar
  Defender ni herramientas con drivers tipo WinRing0. No se esquiva ningún anti-cheat.
- **Siempre se acaba en un escritorio.** Si el modo juego falla, tiene que cargarse Explorer.
- El modo juego gasta la menor memoria posible: sin dependencias nuevas si se puede evitar.
- El tema Wii es para las ventanas y el sistema, no para el fondo de pantalla: lo pidió Iago.
- El cristal, con ajustes de Windows y de Firefox o con ventanas propias. Nada que se inyecte en `dwm.exe` o en
  Explorer (DWMBlurGlass, parches de uxtheme...): puede impedir que arranque BattlEye.
- `deck-cristal.exe` quita marcos y widgets con un juego abierto y devuelve su barra a las ventanas al salir.
- Nada de modificar Steam ni Discord por dentro: solo borde de cristal por fuera.
- La elección de disco al instalar no se automatiza.
- No se suben ISOs, instaladores ni claves de producto. El repo es público.
- Los programas nuevos se descargan de su web oficial y se comprueba la firma o el hash.
- Los `.ps1` y `.psd1` corren en PowerShell 5.1: UTF-8 **con BOM**.
- El volante de BeamNG, en la raíz del repo, es independiente: no se toca desde aquí.

Antes de subir cambios: `pwsh tests/probar.ps1`. Di claramente qué no se ha probado en una Deck.
