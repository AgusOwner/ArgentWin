> Basado en [Norbanner](https://github.com/NobodyNot543/Norbanner), de sus colaboradores. Licencia MIT.
>
> Únete a nuestro [Discord](https://discord.gg/gsMxTZYufp).

<div align="center">

<img src="assets/brand/argentwin-readme.png" alt="Logo de ArgentWin" width="128">

### ArgentWin — una shell de escritorio estilo Caelestia para Windows

  Un marco alrededor de la pantalla, una barra vertical y paneles que salen de
  sus bordes, coloreados con Material You a partir de tu fondo de pantalla.

  [English](README.md) · [Español](README.es.md) · [Français](README.fr.md)

</div>

![ArgentWin en Windows: la barra a la izquierda y, en su propio escritorio, un reloj, la letra en vivo y un widget de música](assets/screenshots/argentwin-desktop.jpg)

ArgentWin lleva el aspecto y el comportamiento de
[Caelestia](https://github.com/caelestia-dots/shell), la shell de Quickshell
para Hyprland, a Windows 10 y 11. Está escrita en Rust sobre
Direct3D, Direct2D y DirectComposition; comparte el diseño de Caelestia, no su
código.

## Funciones

- **Una sola superficie continua.** Un marco fino rodea cada monitor, con la
  barra a la izquierda. Los paneles forman parte de la misma forma: se funden
  hacia fuera del marco con el movimiento expresivo de Material 3 en lugar de
  aparecer como ventanas. Las ventanas maximizadas quedan dentro del marco.
- **Barra.** Logo (abre el lanzador), escritorios virtuales como espacios de
  trabajo con indicador animado y las apps de cada uno, la ventana activa, los
  iconos ocultos de la bandeja, un reloj vertical, estado de red, Bluetooth,
  batería y Bloq Mayús, y botón de apagado. La batería abre un panel con carga,
  estado de carga y ahorro de energía. Desplaza la rueda sobre la barra para
  cambiar de escritorio, el volumen (mitad superior) o el brillo (mitad inferior).
- **Panel** (pasa el puntero por el borde superior): todo en una sola vista —
  tu usuario y tiempo encendido, el tiempo actual (el resumen abre el
  pronóstico completo al hacer clic), un reloj grande, el mes, medidores de
  CPU, memoria y disco, lo que suena con controles y un arco de progreso
  alrededor de la carátula. La vista completa del tiempo muestra condiciones
  animadas, temperatura, sensación térmica, humedad, viento, lluvia,
  amanecer, atardecer, próximas horas y pronóstico de siete días.
- **Lanzador** (toca la tecla Windows o haz clic en el logo): búsqueda difusa
  entre las apps del menú Inicio con sus iconos; escribe `>` para comandos —
  calculadora, selector de fondos, variante del esquema de color,
  claro/oscuro, bloquear, cerrar sesión, suspender, reiniciar, apagar. Las
  cuentas muestran su resultado mientras escribes.
- **Apps fijadas.** Clic derecho en una app de la barra para fijarla; las
  fijadas y las abiertas comparten una tira.
- **Burbuja de apps en segundo plano.** Los iconos ocultos de la bandeja en
  una burbuja pequeña, solo iconos, con menú de clic derecho para abrir la
  app, mostrarla en su carpeta o cerrarla.
- **Centro de control** (tu foto en la barra, al pasar el puntero o con un
  clic): Wi-Fi, lo que suena, brillo y volumen, captura, silenciar, Bluetooth,
  ajustes, un temporizador, y bloquear, suspender, reiniciar, apagar y cerrar
  sesión, navegable con el teclado. En la barra solo queda la batería.
- **Deslizadores de volumen y brillo** en el borde derecho cuando cambia el
  nivel o al pasar el puntero. El brillo funciona en monitores externos por
  DDC/CI.
- **Material You.** Toda la shell toma sus colores del fondo de pantalla (o
  del color de énfasis de Windows, o uno que elijas), en nueve variantes,
  oscura o clara, y se recolorea al cambiar el fondo.
- **App de Configuración** al estilo de Nexus de Caelestia, en ocho idiomas,
  con vista previa en vivo de los colores. Los cambios se aplican al momento;
  `shell.json` también se puede editar a mano.
- **Programable:** `argentwin shell drawers toggle launcher`, `argentwin shell
  scheme variant vibrant`, `argentwin shell wallpaper set <archivo>`… (ver
  [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md#ipc)).
- Un proceso guardián devuelve la barra de tareas y el área de trabajo si la
  shell se cierra de forma inesperada.

En [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) está cómo funciona y qué
módulos de Caelestia están hechos y cuáles vienen después.

## Su propio escritorio

ArgentWin puede reemplazar el escritorio de Windows por el suyo, dibujado en
la GPU justo delante del fondo de pantalla. Actívalo en Configuración →
*Escritorio*.

- **Tus iconos, sincronizados.** Los archivos y accesos directos de la
  carpeta Escritorio con sus iconos reales, partiendo de la disposición que
  ya tenía Windows. Selecciona varios arrastrando o con Ctrl y muévelos
  juntos; las casillas bajo el puntero se iluminan al arrastrar.
- **Menús modernos.** Un menú de clic derecho dibujado por ArgentWin que
  conserva los comandos de Windows (Abrir con, Enviar a, Git, Propiedades…),
  para uno o varios elementos.
- **Categorías.** Cajas opcionales que ordenan los iconos por tipo (apps,
  carpetas, documentos, imágenes…) que se mueven y se redimensionan desde su
  esquina; o disposición libre y orden por nombre o tipo. Las cajas grandes
  se cortan en la pantalla y desplazan sus filas con la rueda; el menú de
  cada caja permite bloquearla en su sitio, hacer que se enrolle hasta su
  título hasta que el puntero esté encima o elegir su superficie (cristal,
  líquido, esmerilado, oscuro, sólido, ninguna).
- **Cristal y colores de la pantalla.** Con *Muestrear la pantalla para los
  colores* activado (Configuración → Paneles → Escritorio), el cristal de la
  lente y los colores del tema siguen lo que hay realmente en la pantalla,
  incluido Wallpaper Engine, y el muestreo se pausa con una app a pantalla
  completa delante.
- **Widgets.** Reloj (digital, analógico, apilado), música (cristal, onda,
  vinilo, póster, píldora, con aleatorio, repetir y los colores de la
  carátula), letra, calendario, notas, medidores del sistema y tu uso de
  Claude Code (leído en local desde `~/.claude`, no se envía nada).
- **Letras Beautiful.** Letras sincronizadas que se deslizan como en Apple
  Music: cada palabra se llena de luz al cantarla, las líneas de alrededor se
  desenfocan y tres puntos respiran en las pausas. También en la isla, y seis
  estilos más (karaoke, pop, onda, neón, máquina de escribir, líneas).
- **Un editor.** Pulsa *Editar escritorio* y cada widget tiene un inspector:
  estilo, color (los del tema o los tuyos), fondo (vidrio, vidrio líquido,
  sólido o ninguno), inclinación 3D en vivo, fuente (elegida entre todas las
  familias instaladas, con vista previa en Ajustes), partes visibles, tamaño
  original y quitarlo.
- **Legible siempre.** Los widgets sobre el fondo de pantalla eligen texto
  claro u oscuro según lo que tienen detrás.
- **Temas del escritorio.** Siete temas en Configuración (Mínimo, Neón,
  Revista, Zen, Retro, Cyber, Estudio) que colocan y estilizan los widgets en
  un clic. Las carpetas pueden tomar los colores del tema.
- **Configuración.** Una ventana moderna con acciones rápidas y búsqueda con
  Ctrl+K que lleva directo a cualquier opción, controles del marco neón
  (ritmo, ancho, altura, expansión con el ritmo e intensidad) y una página
  propia de Rendimiento.

## Capturas

<table>
<tr>
<td width="50%" valign="top"><img src="assets/screenshots/launcher.jpg" alt="Lanzador: apps fijadas y categorías"><br><sub>Lanzador: apps fijadas y categorías</sub></td>
<td width="50%" valign="top"><img src="assets/screenshots/dashboard.jpg" alt="Panel: reloj, calendario, recursos y la canción"><br><sub>Panel: reloj, calendario, recursos y la canción</sub></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/screenshots/desktop-editor.jpg" alt="Editor del escritorio con el inspector del widget"><br><sub>Editor del escritorio con el inspector del widget</sub></td>
<td width="50%" valign="top"><img src="assets/screenshots/desktop-menu.jpg" alt="Menú del escritorio con los comandos de Windows"><br><sub>Menú del escritorio con los comandos de Windows</sub></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/screenshots/settings-style.png" alt="Configuración: fondo y colores"><br><sub>Configuración: fondo y colores</sub></td>
<td width="50%" valign="top"><img src="assets/screenshots/settings-desktop.png" alt="Configuración: el escritorio"><br><sub>Configuración: el escritorio</sub></td>
</tr>
</table>

## Instalar

**[Descargar ArgentWin-Setup.exe](https://github.com/AgusOwner/ArgentWin/releases/latest/download/ArgentWin-Setup.exe)**
(Windows 10 versión 1903 o posterior, o Windows 11; 64 bits). Se instala solo
para tu usuario, sin permisos de administrador. SmartScreen puede no
reconocerlo aún: elige **Más información → Ejecutar de todas formas**.

## Compilar y ejecutar

Requisitos: Rust con la toolchain MSVC y las Build Tools de C++ de Visual
Studio, Node.js y pnpm.

```powershell
cargo run -p argentwin                 # la shell
cargo run -p argentwin -- --restore    # devolver a mano la barra de tareas y el área de trabajo
```

Para probarla sin ocultar tu barra de tareas, usa una configuración de prueba:

```powershell
'{ "general": { "replaceTaskbar": false, "reserveSpace": false } }' > $env:TEMP\shell.json
$env:ARGENTWIN_CONFIG = "$env:TEMP\shell.json"; cargo run -p argentwin
```

Configuración:

```powershell
cd apps\settings
pnpm install
pnpm tauri dev
```

## Privacidad

ArgentWin no recoge datos ni tiene telemetría. Tiene tres tipos de peticiones
de red, todas opcionales:

- Configuración consulta GitHub Releases por una versión nueva al abrirse (se
  desactiva en Configuración → General → *Buscar actualizaciones*).
- Con la isla de letras activada (apagada por defecto; botón de la nota en la
  tarjeta de música del panel), el título, el artista, el álbum y la duración
  de la canción que suena se envían a [lrclib.net](https://lrclib.net), a
  [Unison](https://betterlyrics.org) y a la
  [API de Better Lyrics](https://github.com/better-lyrics/api) para buscar su
  letra sincronizada, palabra por palabra cuando alguno la tiene.
- El panel del tiempo hace una petición de ubicación por IP a `ipapi.co` y
  pide a Open-Meteo las condiciones y el pronóstico. Solo ocurre mientras el
  panel (que muestra el resumen del tiempo) o el elemento del tiempo de la
  barra (apagado por defecto) están activos.

## Créditos

ArgentWin se construyó a partir de dos proyectos de código abierto:

- **[Muelle](https://github.com/crafter-station/Muelle)** de Crafter Station
  y colaboradores (MIT): la base de código para Windows de la que partió
  ArgentWin.
- **[Caelestia](https://github.com/caelestia-dots/shell)** de soramane y
  colaboradores: el diseño que sigue ArgentWin.

Fuentes: [Rubik](https://fonts.google.com/specimen/Rubik)
(OFL), [Material Symbols](https://fonts.google.com/icons) (Apache 2.0) y
Faith Collapsing de nihilschiz (gratuita, no se vende; sus condiciones están
en `assets/fonts/FaithCollapsing-READ-ME.txt`).
Ciencia del color: [material-colors](https://crates.io/crates/material-colors).

## Licencia

[MIT](LICENSE)
