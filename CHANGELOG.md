# Changelog / Cambios

Each release lists its changes in English and in Spanish. The release workflow
copies the section of the version being published into the GitHub release.

Cada versión lista sus cambios en inglés y en español. El flujo de publicación
copia la sección de la versión que se publica a la release de GitHub.

## [Unreleased]

### English

- **Widgets placed freely**: turn on *Let widgets overlap* in the desktop's right-click menu and widgets stay where you drop them, touching or on top of each other, instead of moving to the nearest free place. Right-click a widget that overlaps another for *Bring to front* or *Send to back*. A tilted widget keeps its tilt when you move it. Off by default, so nothing changes until you turn it on.
- **Animated GIF logo in the bar**: an animated GIF logo now moves in the bar too, not only in the Settings preview. It pauses when the bar is hidden or an app is full screen, and a GIF that is too big or too long stays still as before.
- **Claude Code plan quota in the Claude widget**: the Claude Code widget can also show the use of the 5-hour and weekly windows of your plan, one row per window with a progress bar, the percentage and the time left until it resets. Claude Code feeds it through `norbanner --claude-status` set as its status line; without that data the widget looks as before.
- **Claude Code plan quota in the bar**: a new optional bar item, named Claude Code in Settings, shows the Claude Code icon with the window and its percentage (for example `7d 27%`), with a thin progress line. It hides when there is no recent quota data.

### Español

- **Widgets donde quieras**: activa *Permitir superponer widgets* en el menú del clic derecho del escritorio y los widgets se quedan donde los sueltas, juntos o uno encima de otro, en vez de irse al hueco libre más cercano. Con clic derecho en un widget que se monta sobre otro tienes *Traer al frente* y *Enviar atrás*. Un widget inclinado conserva su inclinación al moverlo. Viene apagado, así que nada cambia hasta que lo actives.
- **Logo en GIF animado en la barra**: un logo en GIF animado ahora se mueve también en la barra, no solo en la vista previa de Ajustes. Se pausa cuando la barra está oculta o hay una app a pantalla completa, y un GIF demasiado grande o demasiado largo sigue quieto, como antes.
- **La cuota del plan de Claude Code en el widget de Claude**: el widget de Claude Code también puede mostrar el uso de las ventanas de 5 horas y semanal de tu plan, una fila por ventana con su barra de progreso, el porcentaje y el tiempo que falta para que se reinicie. Claude Code se lo da mediante `norbanner --claude-status` puesto como su línea de estado; sin esos datos el widget se ve como antes.
- **La cuota del plan de Claude Code en la barra**: un nuevo elemento opcional de la barra, llamado Claude Code en Ajustes, muestra el icono de Claude Code con la ventana y su porcentaje (por ejemplo `7d 27%`), con una línea fina de progreso. Se oculta cuando no hay datos recientes de la cuota.

## [0.2.21]

### English

- **The dashboard always shows everything**: the Dashboard sections switches are gone. The top panel has a single page that already holds the profile, date, calendar, performance, weather and media, so all of it shows again, also for anyone who had turned a section off.

### Español

- **El panel siempre muestra todo**: se quitan los interruptores de Secciones del panel. El panel de arriba tiene una sola página que ya contiene el perfil, la fecha, el calendario, el rendimiento, el tiempo y la multimedia, así que todo vuelve a verse, también para quien había apagado alguna sección.

## [0.2.20]

### English

- **Closing a background app no longer loses your work**: if the app is asking whether to save, or still shows a window, Norbanner leaves it open instead of ending it after three seconds. The End task warning now says that all of the app's windows close.
- **Drag to the Recycle Bin**: icons dropped on the Recycle Bin of Norbanner's desktop go to it. Windows asks first only about what does not fit and would be deleted for good.
- **Rename from the desktop**: Rename in an icon's menu now lets you type the new name, instead of opening Properties. The file keeps its type and its place.
- **No more hidden Store apps in the bar**: apps from the Microsoft Store that Windows keeps suspended, with no window to show, no longer appear as open.

### Español

- **Cerrar una app en segundo plano ya no pierde tu trabajo**: si la app está preguntando si guardas, o aún muestra una ventana, Norbanner la deja abierta en vez de cerrarla a la fuerza a los tres segundos. El aviso de Finalizar tarea dice ahora que se cierran todas las ventanas de la app.
- **Arrastra a la Papelera**: los iconos que sueltas en la Papelera del escritorio de Norbanner van a ella. Windows solo pregunta antes por lo que no cabe y se borraría para siempre.
- **Cambia nombres desde el escritorio**: Renombrar, en el menú de un icono, ahora te deja escribir el nombre nuevo en vez de abrir Propiedades. El archivo conserva su tipo y su sitio.
- **Sin apps ocultas de la Tienda en la barra**: las apps de Microsoft Store que Windows mantiene suspendidas, sin ventana que mostrar, ya no aparecen como abiertas.

## [0.2.19]

### English

- **A bar on the top or bottom no longer crowds**: the clock and the keyboard-layout text now get the space they need, so the seconds no longer touch the volume icon and the layout text is no longer squeezed between the microphone and Wi-Fi.
- **A bar size of its own**: the Bar size setting lets you set the bar from 70 to 150 %, like the dashboard's Size. It changes only the bar, applies live and moves the reserved screen space with it; the rest keeps the global scale.
- **Dashboard sections that really hide**: the switches in Dashboard sections now show and hide the Dashboard, Media, Performance and Weather cards, and the dashboard resizes to fit; at least one always stays. The Workspaces and Terminal switches are gone, since those parts no longer exist.
- **Windows and player together in a playing app's card**: hovering a bar app with several windows while it plays or has paused audio or video now shows the window pictures as usual, with the player below them. Each window row has its own close button. With the player, the card lists up to 5 windows instead of 6.
- **Rounding reaches more corners**: Scale → Rounding now also rounds the desktop edit panel, the control centre, the right-click menu, the category fences and the widget selection glow. At 100 % nothing changes, and the frame's corners keep their own Corner rounding setting under Frame.
- **Card opacity works with a wallpaper**: with transparency on, the Card opacity setting under Transparency now applies to the cards, low values included. With transparency off and liquid glass, nothing changes.

### Español

- **La barra arriba o abajo ya no se amontona**: el reloj y el idioma del teclado tienen ahora el espacio que necesitan, así que los segundos ya no tocan el icono del volumen y el texto del teclado no queda apretado entre el micrófono y el Wi-Fi.
- **Un tamaño propio para la barra**: el ajuste «Tamaño de la barra» permite elegirlo del 70 al 150 %, igual que «Tamaño» del panel. Solo cambia la barra, se aplica al instante y mueve con ella el espacio reservado en la pantalla; lo demás sigue con la escala general.
- **Las secciones del panel se ocultan de verdad**: los interruptores de «Secciones del panel» muestran y ocultan las tarjetas de Panel, Multimedia, Rendimiento y Tiempo, y el panel se ajusta al tamaño; siempre queda al menos una. Se han quitado los interruptores de «Espacios» y «Terminal», porque esas partes ya no existen.
- **Ventanas y reproductor juntos en la tarjeta de una app que suena**: al pasar el ratón por una app de la barra con varias ventanas mientras reproduce o tiene en pausa audio o vídeo, la tarjeta muestra las imágenes de las ventanas como siempre, con el reproductor debajo. Cada fila de ventana tiene su propio botón de cerrar. Con el reproductor, la tarjeta lista hasta 5 ventanas en lugar de 6.
- **El redondeo llega a más esquinas**: Escala → Redondeo ahora también redondea el panel de edición del escritorio, el centro de control, el menú del clic derecho, las vallas de categorías y el brillo al seleccionar un widget. Al 100 % no cambia nada, y las esquinas del marco mantienen su propio ajuste, «Redondeo de esquinas», en «Marco».
- **La opacidad de las tarjetas funciona con un fondo de pantalla**: con la transparencia activada, la opción «Opacidad de las tarjetas» en «Transparencia» ya se aplica a las tarjetas, también con valores bajos. Con la transparencia desactivada y con el cristal líquido no cambia nada.

## [0.2.18]

### English

- **Bar icons your size**: the apps on the bar can be small, medium or large, or any size from 20 to 100 with a slider, in Settings, Bar. The bar widens when they need it.
- **An installer with a face**: installing shows Norbanner's dragon lighting up, a trail of light and the progress along the foot, instead of a plain Windows box. Still one double-click and no questions.

### Español

- **Iconos de la barra a tu medida**: las apps de la barra pueden ser pequeñas, medianas o grandes, o del tamaño que quieras de 20 a 100 con un control deslizante, en Ajustes, Barra. La barra se ensancha cuando hace falta.
- **Un instalador con cara propia**: al instalar se enciende el dragón de Norbanner, con una estela de luz y el progreso a lo largo del pie, en lugar de una ventana gris de Windows. Sigue siendo un doble clic y sin preguntas.

## [0.2.17]

### English

- **The shelf takes more than files**: a picture dragged from the browser onto the dashboard at the top stays there, ready to be dragged anywhere, and so do links and pieces of text. A click on the empty shelf, or its new button, pastes what you copied.
- **Drag any app from the menu to the bar**: the apps the menu shows before you type anything can be dragged to the bar too. Only those in the search results could.

### Español

- **La bandeja acepta más que archivos**: una imagen arrastrada desde el navegador al panel de arriba se queda ahí, lista para arrastrarla a donde quieras, y lo mismo los enlaces y los trozos de texto. Un clic en la bandeja vacía, o su botón nuevo, pega lo que hayas copiado.
- **Arrastra cualquier app del menú a la barra**: las apps que muestra el menú antes de escribir nada también se pueden arrastrar a la barra. Antes solo se podía con las de la búsqueda.

## [0.2.16]

### English

- **Much less RAM at rest**: once nothing is open, Norbanner gives back the RAM it is not using. It used to keep all that its panels, previews and start had taken, and stayed near 100 MB until Windows needed it.
- **The whole screen, to the last pixel**: on the main monitor, Norbanner stopped one pixel short of the right edge and a line of wallpaper showed there. It now covers the screen exactly, and Windows still does not take it for a full-screen app, which would pause some wallpaper programs.

### Español

- **Mucha menos RAM en reposo**: cuando no hay nada abierto, Norbanner devuelve la RAM que no está usando. Antes se quedaba con toda la que habían ocupado sus paneles, las vistas previas y el arranque, y seguía cerca de 100 MB hasta que Windows la necesitaba.
- **Toda la pantalla, hasta el último píxel**: en el monitor principal, Norbanner se quedaba a un píxel del borde derecho y ahí se veía una línea del fondo. Ahora cubre la pantalla exacta, y Windows sigue sin tomarlo por una app en pantalla completa, lo que pausaría algunos programas de fondos.

## [0.2.15]

### English

- **Lighter settings**: the settings window opens with about half the memory reserved, as it no longer uses the graphics card or a see-through window it did not need. While another window is in use, it gives back part of what it keeps.

### Español

- **Ajustes más ligeros**: la ventana de ajustes se abre con cerca de la mitad de memoria reservada, porque ya no usa la tarjeta gráfica ni una ventana transparente que no necesitaba. Mientras usas otra ventana, devuelve parte de lo que guarda.

## [0.2.14]

### English

- **A bar clock in one weight**: the hours and the minutes are now equally bold, each in its own colour. A heavy hour beside a thin minute looked like two different clocks.

### Español

- **Un reloj de la barra con un solo grosor**: las horas y los minutos tienen ahora el mismo grosor, cada uno en su color. Unas horas muy gruesas junto a unos minutos muy finos parecían dos relojes distintos.

## [0.2.13]

### English

- **A bar clock that reads**: the hours are in the main colour and the minutes in the text colour, each plain. They used to fade from the main colour into the third one, which disappeared into the bar when it was dark.
- **The app's name, plain too**: the name of the open app on the bar is in the main colour, so its last letters no longer fade away.
- **Gradients that never fade into the bar**: the battery, the power button, the profile picture and the line under the active app use a lighter main colour when the third colour does not stand out on the bar.

### Español

- **Un reloj de la barra que se lee**: las horas van en el color principal y los minutos en el del texto, cada uno sólido. Antes pasaban del color principal al tercero, que se perdía en la barra cuando era oscuro.
- **El nombre de la app, también sólido**: el nombre de la app abierta en la barra va en el color principal, y sus últimas letras ya no se apagan.
- **Degradados que nunca se pierden en la barra**: la batería, el botón de encendido, la foto de perfil y la línea bajo la app activa usan un color principal más claro cuando el tercer color no destaca sobre la barra.

## [0.2.12]

### English

- **Custom colours that are really yours**: Settings → Appearance → Custom opens a colour editor for the main, secondary, tertiary, background and text colours. They are used exactly as you pick them; text only shifts when it would not be readable.
- **Smoother while it starts**: listing the apps and reading their icons now gives way to the interface and to other programs, and no longer slows Norbanner's animations down.

### Español

- **Colores personalizados de verdad**: Configuración → Apariencia → Personalizado abre un editor para el color principal, el secundario, el terciario, el fondo y el texto. Se usan tal cual los eliges; el texto solo se ajusta si no se podría leer.
- **Más fluido al arrancar**: listar las apps y leer sus iconos ahora cede el paso a la interfaz y a los demás programas, y ya no frena las animaciones de Norbanner.

## [0.2.11]

### English

- **Solid settings**: the settings window no longer turns to glass with liquid glass on, so its words always read well.
- **A second bar for the apps that do not fit**: the "›" button now opens a second bar beside the first, with the icons in a single column that grows down, instead of a large box. It keeps clear of the other panels and of the update bubble.
- **Memory given back after every panel**: not only the launcher, the dashboard and the session panel, but any bubble or preview returns its memory when it closes. While nothing is open, it is given back every five minutes too.
- **No more storm of lyrics lookups**: without a connection, a failed lookup was repeated hundreds of times in seconds and used the processor. It now waits longer after each failure.
- **An animated wallpaper taken off leaves nothing behind**: Windows' video player closes with it, with its threads and memory. With a picture as the wallpaper, nothing of it starts.
- **Covered, a video wallpaper gives its memory back**: after ten seconds behind the windows its player closes, and it goes on from where it was when the desktop shows again.

### Español

- **Ajustes sólidos**: la ventana de ajustes ya no se vuelve de cristal con el cristal líquido activado, así sus textos siempre se leen bien.
- **Una segunda barra para las apps que no caben**: el botón «›» abre ahora una segunda barra al lado de la primera, con los iconos en una sola columna que crece hacia abajo, en vez de un cajón grande. No se encima con los demás paneles ni con el aviso de actualización.
- **Memoria devuelta tras cada panel**: no solo el lanzador, el panel principal y el de sesión; cualquier burbuja o vista previa devuelve su memoria al cerrarse. Mientras no hay nada abierto, también se devuelve cada cinco minutos.
- **Sin avalancha de búsquedas de letras**: sin conexión, una búsqueda fallida se repetía cientos de veces en segundos y gastaba procesador. Ahora espera más tras cada fallo.
- **Un fondo animado que quitas no deja nada**: el reproductor de vídeo de Windows se cierra con él, con sus hilos y su memoria. Con una imagen como fondo, nada de eso arranca.
- **Tapado, un fondo de vídeo devuelve su memoria**: a los diez segundos detrás de las ventanas se cierra su reproductor, y sigue donde iba cuando el escritorio vuelve a verse.

## [0.2.10]

### English

- **A bar for each monitor**: with several monitors, each bar shows only the apps open on its own, plus the pinned ones. Win+number opens the apps of the bar where the pointer is. To see every app on every bar as before, turn off "Each monitor shows its apps" in the settings.
- **Move windows between monitors**: right click an app and choose the monitor, or "Bring to this monitor", or press the monitor's number in the panel with the app's windows. A window keeps its place and fits the other screen, and a maximized one stays maximized.
- **The apps that do not fit**: when more apps are open than the bar shows, a button under the folders' "+" says how many are left and shows them.
- **The drip stays in its widget**: its drops fade out at the widget's foot and no longer fill the screen.
- **A still avatar**: the bar's and the session panel's avatar no longer pulse.
- **Less work in the background**: the sound is analysed for the desktop's visualizer only while the desktop shows.

### Español

- **Una barra para cada monitor**: con varios monitores, cada barra muestra solo las apps abiertas en el suyo, más las fijadas. Win+número abre las apps de la barra donde está el ratón. Para ver todas las apps en todas las barras, como antes, desactiva «Cada monitor muestra sus apps» en los ajustes.
- **Mover ventanas entre monitores**: haz clic derecho en una app y elige el monitor, o «Traer a este monitor», o pulsa el número del monitor en el panel con las ventanas de la app. La ventana conserva su lugar y se ajusta a la otra pantalla, y una maximizada sigue maximizada.
- **Las apps que no caben**: cuando hay más apps abiertas de las que muestra la barra, un botón bajo el «+» de las carpetas dice cuántas faltan y las muestra.
- **El goteo se queda en su widget**: las gotas se desvanecen al pie del widget y ya no llenan la pantalla.
- **Un avatar quieto**: el avatar de la barra y el del panel de sesión ya no tienen pulso.
- **Menos trabajo en segundo plano**: el sonido se analiza para el visualizador del escritorio solo mientras se ve el escritorio.

## [0.2.9]

### English

- **A realistic drip**: the music widget's drip style is now a card of dark liquid glass with the song's cover inside. Its drips have relief, reflections and a thin neck; they stretch, let go of a drop and spring back. The liquid takes the cover's colour, or the one you choose.
- **New controls on it**: a ring of light around play, a glowing progress bar, and shuffle and repeat when the player allows them.
- **One sheet of glass**: with liquid glass, the bar and the frame take the colour of the panel that is open, so there is no change of colour where they meet. With everything closed the bar is clear again.

### Español

- **Un goteo realista**: el estilo de goteo del widget de música ahora es una tarjeta de cristal líquido oscuro con la portada de la canción dentro. Sus gotas tienen relieve, reflejos y un cuello fino; se estiran, sueltan una gota y rebotan. El líquido toma el color de la portada, o el que elijas.
- **Controles nuevos en él**: un anillo de luz en el botón de reproducir, una barra de progreso con brillo, y aleatorio y repetir cuando el reproductor lo permite.
- **Un solo cristal**: con el cristal líquido, la barra y el marco toman el color del panel que está abierto, así que ya no hay un cambio de color donde se unen. Con todo cerrado, la barra vuelve a ser transparente.

## [0.2.8]

### English

- **Glass that never freezes**: with liquid glass, the panels, the menus, the app previews and the bar's folders show what is behind them live. A moving wallpaper, a video or a window keeps moving under them. Desktop icons no longer mix with a panel's words.
- **Widgets over a moving wallpaper**: with Wallpaper Engine or an animated wallpaper, glass widgets no longer show a still picture behind them.
- **A cleaner bar**: with liquid glass the bar has no border or capsule around it, on any side. The line around the windows stays, and an open bubble ends on it without staining the bar.
- **A liquid glass clock**: a new clock style with see-through glass digits.
- **Glass folders**: the desktop's glass folder style is now real clear glass.
- **Drop files into folders**: drag a file onto a folder on Norbanner's desktop to move it inside. The folder lights up, and the move can be undone.
- **No more black corners**: the dark bits at the four corners of the windows' area are gone.
- **Norbanner comes back by itself**: if it closes unexpectedly or the graphics driver restarts, it opens again.

### Español

- **Un cristal que nunca se congela**: con el cristal líquido, los paneles, los menús, las vistas previas de las apps y las carpetas de la barra muestran en vivo lo que tienen detrás. Un fondo animado, un video o una ventana se siguen moviendo debajo. Los iconos del escritorio ya no se mezclan con las letras de un panel.
- **Widgets sobre un fondo en movimiento**: con Wallpaper Engine o un fondo animado, los widgets de cristal ya no muestran una imagen fija detrás.
- **Una barra más limpia**: con el cristal líquido, la barra ya no tiene borde ni cápsula alrededor, en ningún lado. La línea que rodea las ventanas se mantiene, y una burbuja abierta termina en ella sin manchar la barra.
- **Un reloj de cristal líquido**: un nuevo estilo de reloj con números de cristal transparente.
- **Carpetas de cristal**: el estilo de cristal de las carpetas del escritorio ahora es cristal transparente de verdad.
- **Suelta archivos en carpetas**: arrastra un archivo sobre una carpeta del escritorio de Norbanner para moverlo dentro. La carpeta se ilumina y el movimiento se puede deshacer.
- **Adiós a las esquinas negras**: los trocitos oscuros en las cuatro esquinas del área de las ventanas desaparecieron.
- **Norbanner vuelve solo**: si se cierra de golpe o se reinicia el controlador gráfico, se abre otra vez.

## [0.2.7]

### English

- **Windows follow the frame's rounded corners**: a maximized window's square corners, and the red of its close button, no longer show past the curve of Norbanner's frame with liquid glass. It holds with the bar on any side.

### Español

- **Las ventanas siguen las esquinas redondeadas del marco**: las esquinas cuadradas de una ventana maximizada, y el rojo de su botón de cerrar, ya no se asoman por fuera de la curva del marco de Norbanner con el cristal líquido. Funciona con la barra en cualquier lado.

## [0.2.6]

### English

- **A settings panel with glow**: Settings is now made of dark glass panes. The accent colour glows on the selected page, the switches, the sliders, the chosen options and the colour orbs.
- **A new Star Play**: the start screen keeps its black, now with red and white touches, a frame like a game's HUD, a countdown in its own box and clearer YES and NO buttons. When it goes, it switches off like an old TV: the picture shrinks to a line and then to a dot.
- **Windows Settings opens again**: on some PCs, opening Windows Settings from Norbanner said "Class not registered". It now opens the way Windows itself does (#37).
- **No more doubled desktop icons**: while Norbanner shows its own icons on the desktop, Windows' icons are hidden. They come back when Norbanner closes, even if it closes unexpectedly.
- **Switching windows insists**: if Windows refuses to bring an app to the front, for example over another maximized window, Norbanner asks again and then switches as Alt+Tab does.
- **Round corners with liquid glass**: with liquid glass and a see-through frame, the square corners of a maximized window no longer show inside the frame's round ones.

### Español

- **Un panel de configuración con brillo**: Configuración está hecha ahora de paneles de vidrio oscuro. El color de acento brilla en la página elegida, los interruptores, los deslizadores, las opciones marcadas y las esferas de color.
- **Un Star Play nuevo**: la pantalla de inicio conserva su negro, ahora con toques rojos y blancos, un marco como el HUD de un juego, la cuenta atrás en su propia caja y botones SÍ y NO más claros. Al irse, se apaga como un televisor antiguo: la imagen se encoge a una línea y luego a un punto.
- **Configuración de Windows vuelve a abrir**: en algunos equipos, al abrir Configuración de Windows desde Norbanner salía «Clase no registrada». Ahora se abre como lo hace el propio Windows (#37).
- **Se acabaron los iconos dobles en el escritorio**: mientras Norbanner muestra sus propios iconos en el escritorio, los de Windows se ocultan. Vuelven al cerrar Norbanner, aunque se cierre de golpe.
- **El cambio de ventana insiste**: si Windows se niega a traer una app al frente, por ejemplo sobre otra ventana maximizada, Norbanner lo pide otra vez y luego cambia como lo hace Alt+Tab.
- **Esquinas redondas con vidrio líquido**: con vidrio líquido y el marco transparente, las esquinas cuadradas de una ventana maximizada ya no asoman dentro de las redondas del marco.

## [0.2.5]

### English

- **The control centre closes when the pointer leaves**: resting on your picture or its bubble opens it, and moving away closes it at once, however the pointer leaves. Only a click on your picture keeps it open, and another click on the picture hides it again (it doesn't reopen while the pointer is still there).

### Español

- **El centro de control se cierra al quitar el ratón**: al dejar el ratón sobre tu foto o su burbuja se abre, y al quitarlo se cierra enseguida, salga como salga. Solo un clic en tu foto lo deja abierto, y otro clic en la foto lo vuelve a ocultar (no se reabre mientras el ratón siga ahí).

## [0.2.4]

### English

- **No more freezes with Win+1…9**: apps, files and Task Manager now open without making the shell wait, so pressing several numbers quickly no longer leaves Norbanner "not responding". An app that is still opening is not started a second time.
- **The corner closes windows**: clicking the very top-right corner of the screen now presses the close button of a maximized window, and clicks on the frame's edge reach the window beside it (the browser's tabs at the top, for example).
- **Edge sliders that don't get in the way**: the volume and brightness sliders on the right edge open after a short rest, and never while a mouse button is held, such as when dragging a browser's scrollbar. In Settings → Sound & brightness you can place them at the top, center or bottom.
- **The Windows key no longer flashes Start**: tapping it opens only Norbanner's launcher, in Microsoft apps too. Apps running as administrator may still show Start for a moment.

### Español

- **Se acabaron los cuelgues con Win+1…9**: las apps, los archivos y el Administrador de tareas se abren ahora sin hacer esperar al shell, así que pulsar varios números seguidos rápido ya no deja a Norbanner «sin responder». Una app que aún se está abriendo no se vuelve a abrir.
- **La esquina cierra ventanas**: un clic justo en la esquina superior derecha de la pantalla pulsa ahora el botón de cerrar de una ventana maximizada, y los clics en el borde del marco llegan a la ventana de al lado (las pestañas del navegador arriba, por ejemplo).
- **Controles del borde que no estorban**: los controles de volumen y brillo del borde derecho se abren tras un breve reposo, y nunca con un botón del ratón pulsado, como al arrastrar la barra de desplazamiento del navegador. En Configuración → Sonido y brillo puedes ponerlos arriba, en el centro o abajo.
- **La tecla Windows ya no muestra el Inicio**: al tocarla se abre solo el lanzador de Norbanner, también en las apps de Microsoft. En las apps abiertas como administrador el Inicio puede asomarse un instante.

## [0.2.3]

### English

- **Lyrics word by word, for real**: LRCLIB, Unison and Better Lyrics are now asked at once, and the one that knows when each word is sung wins, as long as it fits the same recording. Before, the words were nearly always estimated from the line.
- **Lyrics for more YouTube videos**: titles such as "Artist - Song (Lyrics)" are understood whoever uploaded them, and so are channels such as "ArtistVEVO".
- **Choose where the lyrics come from**: right-click the lyrics → Lyrics source. It lists the services that have that song and how each is timed, and looks it up again if you ask. Your choice is kept for that song; the others stay automatic.
- **What is sent**: with the lyrics on, the song's title, artist, album and length now always go to the three services, not only to LRCLIB first.

### Español

- **Letras palabra por palabra, de verdad**: ahora se pregunta a la vez a LRCLIB, Unison y Better Lyrics, y gana el que sabe cuándo se canta cada palabra, siempre que cuadre con la misma grabación. Antes las palabras casi siempre se calculaban a partir de la línea.
- **Letras en más vídeos de YouTube**: entiende títulos como «Artista - Canción (Letra)» los suba quien los suba, y canales como «ArtistaVEVO».
- **Elige de dónde sale la letra**: clic derecho sobre la letra → Servidor de la letra. Muestra los servicios que tienen esa canción y cómo la sincroniza cada uno, y la busca otra vez si se lo pides. Tu elección se guarda para esa canción; las demás siguen en automático.
- **Qué se envía**: con las letras activadas, el título, el artista, el álbum y la duración de la canción van ahora siempre a los tres servicios, no solo primero a LRCLIB.

## [0.2.2]

### English

- **Win + 1 … 9 switch apps**, in the order of the bar. Once more brings the next window of that app, or minimizes it if it has only one; with Shift it opens another window. Hold Win and each icon shows its number.
- **Workspaces moved to Ctrl + Win + number**: Win + number used to switch them.
- **How many windows each app has**: a small counter on its icon when there is more than one.
- **Clearer bar icons**: open apps stand out with their own background and a dot on the edge, closed ones are dimmed, and icons grow a little under the pointer.
- **Panels no longer pile up**: with the control centre open, moving over the bar doesn't open the background apps or the window previews on top of it. Clicking the background apps, the battery or the keyboard language closes it and opens theirs.

### Español

- **Win + 1 … 9 cambian de aplicación**, en el orden de la barra. Si lo repites pasa a la siguiente ventana de esa app, o la minimiza si solo tiene una; con Shift abre otra ventana. Mantén Win y cada icono muestra su número.
- **Los espacios de trabajo pasan a Ctrl + Win + número**: antes se cambiaban con Win + número.
- **Cuántas ventanas tiene cada app**: un contador pequeño en su icono cuando hay más de una.
- **Iconos de la barra más claros**: las apps abiertas destacan con su propio fondo y un punto en el borde, las cerradas se ven más tenues, y los iconos crecen un poco bajo el ratón.
- **Los paneles ya no se montan**: con el panel de control abierto, pasar el ratón por la barra no abre encima las aplicaciones en segundo plano ni las vistas de las ventanas. Un clic en las aplicaciones en segundo plano, la batería o el idioma del teclado lo cierra y abre el suyo.

## [0.2.1]

### English

- **Much less processor while nothing happens**: about a third of what 0.2.0 used, measured with the same settings. Your picture's heartbeat on the bar redrew the whole screen, and now redraws only itself; looking whether Wallpaper Engine is open no longer goes through every program each time.
- **Less memory**: the depth clock no longer keeps a second full-size copy of the wallpaper, gradients are reused instead of made again for every frame, and what the panels, the gallery and the welcome took goes back to Windows shortly after they close.

### Español

- **Mucho menos procesador cuando no pasa nada**: cerca de un tercio de lo que gastaba la 0.2.0, medido con los mismos ajustes. El latido de tu foto en la barra redibujaba la pantalla entera, y ahora solo se redibuja ella; mirar si Wallpaper Engine está abierto ya no recorre todos los programas cada vez.
- **Menos memoria**: el reloj con profundidad ya no guarda una segunda copia del fondo a tamaño completo, los degradados se reutilizan en lugar de crearse en cada fotograma, y lo que ocuparon los paneles, la galería y la bienvenida vuelve a Windows poco después de cerrarse.

## [0.2.0]

### English

- **Wallpapers: one at a time, and they work.** Videos and GIFs now play (the still picture was painted over them), and a picture, a video and Wallpaper Engine never overlap. A picture takes the animated wallpaper off, a video or GIF takes the picture's place, and a notice tells you what changed or why a file can't be played.
- **The wallpaper gallery shows all of them**: `>wallpaper` is a grid that scrolls through the whole folder, with previews, GIFs and videos included. It says which folder it uses, and you can choose another right there.
- **Faster wallpaper changes**: the file is read once instead of three times, and the new one fades in. Spotlight, a picture per screen and a Pictures folder moved by OneDrive work too.
- **More commands, and shortcuts for them**: next wallpaper, video or GIF, wallpapers folder, desktop icons, keyboard layout, screenshot, panel and Task Manager. Give any of them your own keys in Settings → Shortcuts. The list scrolls, and Page Up, Page Down, Home and End work.
- **End task from the bar**: right-click an app and choose it. It names the app and asks first. Right-click menus no longer close by themselves when Windows refuses them the keyboard.
- **Glass folders** on the desktop, with the wallpaper blurred behind them. The theme's colour and Windows' own look are still there.
- **Settings in order**: wallpapers, desktop and shortcuts have their own pages, and no option shows up twice.
- **Cleaner glass**: no pale line or change of tone where a panel meets the frame, and the frame's own edge no longer shows inside the panels.
- **Lighter GIFs and gallery**: GIFs are read as they play, and the gallery only keeps the previews near the ones you see.

### Español

- **Fondos: uno cada vez, y funcionan.** Los vídeos y los GIF ya se ven (la imagen fija se pintaba encima), y una imagen, un vídeo y Wallpaper Engine nunca se montan. Una imagen quita el fondo animado, un vídeo o GIF ocupa el lugar de la imagen, y un aviso te dice qué cambió o por qué no se puede reproducir un archivo.
- **La galería de fondos los muestra todos**: `>wallpaper` es una cuadrícula que recorre la carpeta entera, con vistas previas y con los GIF y vídeos. Dice qué carpeta usa y puedes elegir otra ahí mismo.
- **Cambio de fondo más rápido**: el archivo se lee una vez en lugar de tres, y el nuevo entra con un fundido. También funcionan Spotlight, una imagen por pantalla y la carpeta Imágenes movida por OneDrive.
- **Más comandos, y atajos para ellos**: siguiente fondo, vídeo o GIF, carpeta de fondos, iconos del escritorio, idioma del teclado, captura, panel y Administrador de tareas. Ponles tus propias teclas en Ajustes → Atajos. La lista se desplaza, y funcionan Re Pág, Av Pág, Inicio y Fin.
- **Finalizar tarea desde la barra**: clic derecho en una app y elígelo. Antes pregunta y dice qué app es. Los menús del clic derecho ya no se cierran solos cuando Windows no les da el teclado.
- **Carpetas de cristal** en el escritorio, con el fondo desenfocado detrás. Siguen estando las del color del tema y las de Windows.
- **Ajustes en orden**: los fondos, el escritorio y los atajos tienen su propia página, y ninguna opción sale dos veces.
- **Cristal más limpio**: sin la línea clara ni el cambio de tono donde un panel toca el marco, y el borde del marco ya no se ve dentro de los paneles.
- **GIF y galería más ligeros**: los GIF se leen mientras se reproducen, y la galería solo guarda las vistas previas cercanas a las que ves.

## [0.1.99]

### English

- **Control centre**: pass over your picture in the bar, or click it, and everything is in one panel: Wi-Fi, the music playing, brightness and volume sliders, screen capture, mute, Bluetooth, settings, a timer, and lock, sleep, restart, shut down and sign out. It fits the bar on any of the four sides and shrinks on short screens, and follows your theme, liquid glass included.
- **A cleaner bar**: only the battery stays; Wi-Fi and Bluetooth moved to the control centre. You can bring any icon back in Settings → Bar → Status icons.
- **Timer**: 1 to 60 minutes with one click; it can be given more time, and warns you with a sound and a notice.
- **Settings in order**: new sections for "Desktop & wallpaper" and "Sound & brightness", the effects together, each option in the section it belongs to, and repeated switches gone.

### Español

- **Centro de control**: pasa el puntero por tu foto en la barra, o haz clic, y lo tienes todo en un panel: Wi-Fi, la música que suena, deslizadores de brillo y volumen, captura, silenciar, Bluetooth, ajustes, un temporizador, y bloquear, suspender, reiniciar, apagar y cerrar sesión. Se adapta a la barra en cualquiera de los cuatro lados, se encoge en pantallas bajas y sigue tu tema, también con cristal líquido.
- **Barra más limpia**: solo queda la batería; el Wi-Fi y el Bluetooth pasaron al centro de control. Puedes devolver cualquier icono en Configuración → Barra → Iconos de estado.
- **Temporizador**: de 1 a 60 minutos con un clic; se le puede sumar tiempo, y avisa con un sonido y un aviso en pantalla.
- **Configuración ordenada**: apartados nuevos de «Escritorio y fondo» y «Sonido y brillo», los efectos juntos, cada opción en el apartado que le toca y sin interruptores repetidos.

## [0.1.98]

### English

- **Depth works on every PC**: finding the figure in your wallpaper no longer depends on a part of Windows that some versions and trimmed-down installations lack. And when depth cannot show, the clock's panel says why: the wallpaper moves, it has no clear figure, or the clock is not over it.
- **Move the date**: a new switch takes the date out of the clock, so you can drag it anywhere and size it from its corner.
- **A limit on its own use**: if Norbanner goes past about half of one processor core, or half of the graphics card, its animations take fewer frames until it is back under.
- **Settings made of liquid glass**: with liquid glass on, the settings window's own panes are that glass too: your wallpaper shows through them and bends along their edges.

### Español

- **La profundidad funciona en cualquier PC**: encontrar la figura de tu fondo ya no depende de una parte de Windows que falta en algunas versiones e instalaciones recortadas. Y si la profundidad no se puede ver, el panel del reloj dice el motivo: el fondo se mueve, no tiene una figura clara o el reloj no está encima.
- **Mover la fecha**: un interruptor nuevo saca la fecha del reloj, para arrastrarla a donde quieras y cambiar su tamaño desde la esquina.
- **Tope de consumo**: si Norbanner pasa de cerca de la mitad de un núcleo del procesador, o de la mitad de la tarjeta gráfica, sus animaciones usan menos fotogramas hasta volver a bajar.
- **Configuración de cristal líquido**: con el cristal líquido activado, los paneles de la ventana de configuración también son de ese cristal: dejan ver tu fondo y lo curvan en los bordes.

## [0.1.97]

### English

- **Depth is now a switch**: any style of the desktop's clock can go behind whoever is in your wallpaper. Right-click the clock, or use its panel while editing the desktop. The big clock that came with depth is now the style "Huge".
- **A smaller editing panel that fits every screen**: style, font and background are lists, and what does not fit scrolls instead of going under the toolbar. On narrow screens the toolbar shows only its icons.
- **Colour wheel**: give a widget any colour, with its brightness beside it and the theme's own colours at hand.

### Español

- **La profundidad ahora es un interruptor**: cualquier estilo del reloj del escritorio puede ir detrás de quien aparezca en tu fondo. Haz clic derecho en el reloj, o usa su panel al editar el escritorio. El reloj grande que traía la profundidad es ahora el estilo «Enorme».
- **Panel de edición más pequeño y que cabe en cualquier pantalla**: el estilo, la fuente y el fondo son listas, y lo que no quepa se desplaza en vez de quedar bajo la barra de botones. En pantallas estrechas esa barra muestra solo los iconos.
- **Paleta de color circular**: dale a un widget el color que quieras, con el brillo al lado y los colores del tema a mano.

## [0.1.96]

### English

- **Depth clock**: a new style for the desktop's clock, with the time behind whoever is in your wallpaper. The cut-out is made on your computer, once for each wallpaper. It needs a still wallpaper.
- **Much lighter while music plays**: the Beautiful lyrics on the desktop took about ten times more processor than they do now. Only what moves is drawn again (the lyrics, the bar, the neon frame), not the whole screen, and it looks the same.

### Español

- **Reloj con profundidad**: un estilo nuevo para el reloj del escritorio, con la hora detrás de quien aparezca en tu fondo. El recorte se hace en tu equipo, una vez por cada fondo. Necesita un fondo que no sea animado.
- **Mucho más ligero mientras suena música**: la letra «Beautiful» del escritorio gastaba unas diez veces más procesador que ahora. Solo se vuelve a dibujar lo que se mueve (la letra, la barra, el marco neón), no la pantalla entera, y se ve igual.

## [0.1.95]

### English

- **Liquid glass**: the whole shell as clear glass, over the light or the dark mode. The bar, the frame, every panel, the menus, the desktop's cards and Settings let what is behind show, and their edges bend it and catch the light. Turn it on in Settings → Wallpaper & style → Liquid glass, in the desktop's menu or by typing `>glass` in the launcher; its tint is adjustable, and the glass darkens or lightens on its own where words would not read.
- **Plugins**: a new page in Settings to keep other programs with Norbanner. Paste the link of a GitHub repository to install the program of its latest release (checked against the fingerprint GitHub publishes) and update it later, or choose a program on your computer. What you install shows up in the launcher. WinRaptor is suggested.
- **Three backgrounds for the bar and the frame with liquid glass**: like the menus, with the bar, its apps and the music player as panes of the same glass; transparent, with only its edge showing; or soft glass, and a slider from fully transparent to the theme's solid colour. In Settings → Wallpaper and style. A centred bar sits in the frame's glass with no edge around it.
- **A shelf in the top panel**: drag files onto it to keep them at hand, and drag them from it to a folder or another app whenever you want. The originals never move; the × takes one off the shelf.
- **Cleaner charging battery**: a small bolt inside the battery, lying down on a top or bottom bar and standing on a side one, instead of a second battery drawn over it.

### Español

- **Cristal líquido**: todo Norbanner como un cristal transparente, en modo claro u oscuro. La barra, el marco, los paneles, los menús, las tarjetas del escritorio y Ajustes dejan ver lo que hay detrás, y sus bordes lo doblan y reflejan la luz. Se activa en Ajustes → Fondo y estilo → Cristal líquido, en el menú del escritorio o escribiendo `>glass` en el lanzador; el tinte se puede ajustar, y el cristal se oscurece o se aclara solo donde las letras no se leerían.
- **Plugins**: una página nueva en Ajustes para tener otros programas junto a Norbanner. Pega el enlace de un repositorio de GitHub para instalar el programa de su última versión (comprobado con la huella que publica GitHub) y actualizarlo después, o elige un programa de tu equipo. Lo que instales aparece en el lanzador. WinRaptor viene sugerido.
- **Tres fondos para la barra y el marco con el cristal líquido**: como los menús, con la barra, sus apps y el reproductor de música en paneles del mismo cristal; transparente, con solo el borde a la vista; o cristal suave, y un control que va de totalmente transparente al color sólido del tema. En Ajustes → Fondo y estilo. La barra centrada queda en el cristal del marco, sin borde alrededor.
- **Un apartado para archivos en el panel de arriba**: arrastra archivos para tenerlos a mano y arrástralos desde ahí a una carpeta u otra app cuando quieras. Los originales no se mueven; la × quita uno del apartado.
- **Batería cargando más limpia**: un rayo pequeño dentro de la batería, acostado con la barra arriba o abajo y de pie con la barra a un lado, en vez de otra batería dibujada encima.

## [0.1.94]

### English

- **Keyboard language in the bar**: with two or more layouts installed, the bar shows the one in use (ES, EN; LAA or ESP with both Spanish keyboards). Click it to open a bubble and change to another, or to add languages. Turn it off in Settings → Bar → Status icons.
- **Win+Space is Norbanner's**: it goes to the next keyboard language (with Shift, the previous one) and shows the bubble instead of Windows' switcher.
- **The Windows key opens the launcher over administrator apps too**: with Task Manager or similar in front, Windows kept the key and opened its own Start menu; Norbanner's launcher now takes its place.
- **App folders open as a gallery**, and no longer overlap the window previews of other apps.
- **Drag from the desktop into app folders**: onto a folder in the bar or into its open gallery.
- **Volume and brightness on the side opposite the bar**: with the bar on the right they come out on the left, and the other way round. At an edge shared with another monitor, rest the pointer there for a moment.
- Closing the launcher gives the keyboard back to the app you were using.
- The battery panel has its background again.
- The bar's mascot and its settings are gone.

### Español

- **Idioma del teclado en la barra**: con dos o más distribuciones instaladas, la barra muestra la que está en uso (ES, EN; LAA o ESP si tienes los dos teclados de español). Haz clic para abrir una burbuja y cambiar a otra, o para añadir idiomas. Se desactiva en Ajustes → Barra → Iconos de estado.
- **Win+Espacio es de Norbanner**: pasa al siguiente idioma del teclado (con Mayús, al anterior) y muestra la burbuja en vez del selector de Windows.
- **La tecla Windows abre el lanzador también sobre apps de administrador**: con el Administrador de tareas o similares delante, Windows se quedaba la tecla y abría su menú Inicio; ahora el lanzador de Norbanner ocupa su lugar.
- **Las carpetas de apps se abren como una galería** y ya no se montan sobre las vistas previas de otras apps.
- **Arrastra desde el escritorio a las carpetas de apps**: sobre una carpeta de la barra o dentro de su galería abierta.
- **Volumen y brillo en el lado opuesto a la barra**: con la barra a la derecha salen a la izquierda, y viceversa. En un borde compartido con otro monitor, deja el puntero quieto un momento.
- Al cerrar el lanzador, el teclado vuelve a la app que estabas usando.
- El panel de la batería vuelve a tener fondo.
- Se han quitado la mascota de la barra y sus ajustes.

## [0.1.93]

### English

- **Much lighter while music plays**: the neon frame and the bar used to follow the music by redrawing whole screens 30 times a second, which kept a CPU core busy (7–15% of the machine). They now follow it at 15 frames a second on the Balanced profile (8 on Max performance; Visual keeps 30), and the profile picture's heartbeat beats every 3.5 s instead of every 1.4 s.
- **Drag from the desktop to pin works**: programs and shortcuts dragged from the desktop onto the bar are pinned (or put in the app folder under the pointer); the bar lights up while you hold them over it.
- **Readable dashboard meters**: the CPU, memory and disk percentages are bigger, in the text colour and never cut off; the card is a little wider and the GB amounts clearer.
- **The app's name centred after swapping**: with the app icons and the name swapped, the name sits in the middle of the gap between the bar's edge and the icons, not against the edge.

### Español

- **Mucho más ligero con música**: el marco neón y la barra seguían la música redibujando las pantallas enteras 30 veces por segundo, lo que mantenía ocupado un núcleo de la CPU (7–15 % del equipo). Ahora la siguen a 15 fotogramas por segundo en el perfil Equilibrado (8 en Máximo rendimiento; Visual mantiene 30), y el latido de la foto de perfil late cada 3,5 s en vez de cada 1,4 s.
- **Arrastrar desde el escritorio para anclar ya funciona**: los programas y accesos directos arrastrados desde el escritorio a la barra se anclan (o van a la carpeta de apps bajo el puntero); la barra se ilumina mientras los mantienes encima.
- **Medidores del panel legibles**: los porcentajes de CPU, memoria y disco son más grandes, en color de texto y nunca se cortan; la tarjeta es un poco más ancha y los GB se leen mejor.
- **El nombre de la app centrado tras el intercambio**: con los iconos y el nombre intercambiados, el nombre queda en medio del hueco entre el borde de la barra y los iconos, no pegado al borde.

## [0.1.92]

### English

- **Updates come from Norbanner again**: since 0.1.89, Settings looked for updates in a contributor's fork (and trusted its signing key) instead of this project, so 0.1.90 and 0.1.91 never showed up. Settings checks this project's releases with this project's key again. **If you have 0.1.89, 0.1.90 or 0.1.91, install 0.1.92 once by hand** (download `Norbanner-Setup.exe` from this release); updates then arrive on their own again.
- Releases now refuse to publish if the updater points anywhere else or trusts a different key.

### Español

- **Las actualizaciones vuelven a llegar desde Norbanner**: desde la 0.1.89, Ajustes buscaba actualizaciones en el fork de un colaborador (y confiaba en su clave de firma) en vez de en este proyecto, así que la 0.1.90 y la 0.1.91 nunca aparecían. Ajustes vuelve a consultar las versiones de este proyecto con su propia clave. **Si tienes la 0.1.89, 0.1.90 o 0.1.91, instala la 0.1.92 a mano una vez** (descarga `Norbanner-Setup.exe` de esta versión); después las actualizaciones vuelven a llegar solas.
- Las publicaciones ahora se niegan a salir si el actualizador apunta a otro sitio o confía en otra clave.

## [0.1.91]

### English

- **CONTINUE? at startup**: the intro now asks "CONTINUE?" in a glitchy arcade style painted with your theme's colours. YES (the default, after the countdown) enters Norbanner; NO goes back to plain Windows with its own taskbar. Choose with the arrows, Enter/Space or the mouse.
- **App folders in the bar**: a new **+** after your apps creates a folder (type its name, e.g. "Games" or "Office"). Hover or click a folder to open a bubble with its apps. Add apps by dragging them from the launcher onto the folder, or with right-click → "Add to…"; right-click an app in the bubble to remove it, and right-click a folder to rename or delete it. Typing `>folder Name` in the launcher works too.
- **Drag to pin**: drag an app from the launcher, or programs and shortcuts from the desktop, onto the bar to pin them. The bar lights up where they land.
- **Animated wallpapers (GIF and video)**: desktop right-click → "Animated wallpaper (GIF or video)…". Videos play muted in a loop and are decoded by the graphics card, so they stay smooth and light. GIFs play with their own timing. Playback pauses while windows cover the desktop, and **Wallpaper Engine always comes first**: while it runs, Norbanner leaves the wallpaper to it.
- **Google Fonts**: Settings → Appearance → Fonts can now search Google's free fonts, install one for your user with one click and use it in Norbanner (and in any app).
- **A smaller dashboard top row**: a shorter profile and cells, and icons instead of the CPU, RAM and Disk titles on the meters.
- **Desktop icon sizes** (thanks to @greikol4321-hub): Settings → Panels → Desktop offers small, medium, large and custom sizes (16–64 px). Icon cells, spacing and labels scale together; changes apply live and are saved in `shell.json`.
- **The visualizer widget is back** in the desktop's right-click "Add widget" menu.

### Español

- **¿CONTINUAR? al empezar**: la intro ahora pregunta "¿CONTINUAR?" con un estilo arcade con glitch pintado con los colores de tu tema. SÍ (la opción por defecto, al acabar la cuenta atrás) entra en Norbanner; NO vuelve al Windows normal con su propia barra de tareas. Elige con las flechas, Enter/Espacio o el ratón.
- **Carpetas de apps en la barra**: un nuevo **+** tras tus apps crea una carpeta (escribe su nombre, p. ej. "Juegos" u "Office"). Pasa el ratón o haz clic sobre una carpeta para abrir una burbuja con sus apps. Añade apps arrastrándolas desde el menú hasta la carpeta, o con clic derecho → "Añadir a…"; clic derecho en una app de la burbuja para quitarla, y clic derecho en una carpeta para renombrarla o eliminarla. También funciona escribir `>folder Nombre` en el menú.
- **Arrastrar para anclar**: arrastra una app desde el menú, o programas y accesos directos desde el escritorio, hasta la barra para anclarlos. La barra se ilumina donde caen.
- **Fondos animados (GIF y vídeo)**: clic derecho en el escritorio → "Fondo animado (GIF o vídeo)…". Los vídeos se reproducen en silencio y en bucle, decodificados por la tarjeta gráfica, así que van fluidos y ligeros. Los GIF se reproducen con sus propios tiempos. Se pausan mientras hay ventanas tapando el escritorio, y **Wallpaper Engine siempre tiene prioridad**: mientras esté abierto, Norbanner le deja el fondo a él.
- **Google Fonts**: Ajustes → Apariencia → Fuentes ahora busca las fuentes gratuitas de Google, instala una para tu usuario con un clic y la usa en Norbanner (y en cualquier app).
- **Fila de arriba del panel más pequeña**: perfil y celdas más bajos, e iconos en lugar de los títulos CPU, RAM y Disco en los medidores.
- **Tamaño de los iconos del escritorio** (gracias a @greikol4321-hub): Configuración → Paneles → Escritorio ofrece tamaños pequeño, mediano, grande y personalizado (16–64 px). Las celdas, el espaciado y las etiquetas se ajustan juntos; los cambios se aplican al momento y se guardan en `shell.json`.
- **Vuelve el widget visualizador** al menú "Añadir widget" del clic derecho del escritorio.

## [0.1.90]

### English

- **A tidier dashboard top row**: the profile card no longer cuts off your name and uptime. The separate Windows box is gone; Windows and its build now sit on a small line under the uptime ("Windows 11 · Build 26300"), without the edition name.
- **More weather at a glance**: the weather card shows today's high and low beside the temperature, and the chance of rain next to the condition.
- **Meters with amounts**: under the memory and disk percentages, the dashboard shows how much is in use, in GB.

### Español

- **Fila de arriba del panel más ordenada**: la tarjeta del perfil ya no corta tu nombre ni el tiempo de encendido. Desaparece el recuadro aparte de Windows; Windows y su compilación van en una línea pequeña bajo el tiempo de encendido ("Windows 11 · Compilación 26300"), sin el nombre de la edición.
- **Más tiempo de un vistazo**: la tarjeta del tiempo muestra la máxima y la mínima del día junto a la temperatura, y la probabilidad de lluvia junto al estado del cielo.
- **Medidores con cantidades**: debajo de los porcentajes de memoria y disco, el panel muestra cuánto se usa, en GB.

## [0.1.89]

### English

- **A unified, more compact dashboard**: the user header, clock, month, CPU, memory and disk meters, weather and currently playing song appear together again without category tabs. Click the weather summary to open the full forecast. The large workspace strip has been removed from the dashboard.
- **Desktop widgets and category boxes**: boxes now respect screen height and support scrolling, resizing by dragging the bottom-right corner, locking, rolling up and selecting different surface styles.
- **Screen-aware glass effects**: a new screen-sampling option in Settings → Panels → Desktop samples screen colours every 10 seconds to better match wallpapers and applications such as Wallpaper Engine. Sampling pauses while an application is full screen.
- **Improved font selection**: Settings → Appearance → Fonts now lists installed font families with a live preview, while retaining a text-field fallback.
- **Redesigned Settings application**: updated glass styling, clearer navigation, a redesigned header, quick actions for appearance and performance, and Ctrl+K search to find settings directly.
- **Customizable neon frame**: new controls for rhythm, width, height, beat expansion and brightness are available in Settings → Appearance.
- **Dedicated Performance page**: new Maximum Performance, Balanced and Visual profiles, animation controls, switches for demanding effects and one-click performance actions.
- **Improved bar positioning controls**: the position selector in Settings → Bar now retains its proper layout and remains visible.
- **Reliability and safety improvements**: improved desktop widget handling, wallpaper file size validation and COM apartment lifecycle management.
- **Win+Left and Win+Right snap again**: the bar's space is now reserved through Windows' own AppBar strips, and the work area is only set directly when an edge could not be reserved. Setting it right after the strips left Windows' snap target out of step, so Win+Left and Win+Right did nothing while Win+Up and Win+Down still worked.
- **A redesigned volume mixer**: the mixer shows how many apps are playing sound and has a shortcut to Windows' sound settings.

### Español

- **Un panel unificado y más compacto**: la cabecera del usuario, el reloj, el mes, los indicadores de CPU, memoria y disco, el tiempo y la canción actual vuelven a mostrarse juntos, sin pestañas de categorías. Al pulsar el resumen del tiempo se abre el pronóstico completo. Se eliminó la gran franja de espacios de trabajo del panel.
- **Widgets y cajas del escritorio**: las cajas ahora respetan la altura de la pantalla y permiten desplazamiento, cambio de tamaño arrastrando la esquina inferior derecha, bloqueo, modo plegado y selección de distintos estilos de superficie.
- **Efectos de cristal adaptados a la pantalla**: una nueva opción en Configuración → Paneles → Escritorio toma muestras de los colores de la pantalla cada 10 segundos para adaptarse mejor a fondos y aplicaciones como Wallpaper Engine. El muestreo se pausa cuando una aplicación está a pantalla completa.
- **Selección de fuentes mejorada**: Configuración → Apariencia → Fuentes ahora muestra las familias instaladas con una vista previa en directo y conserva un campo de texto como alternativa.
- **Aplicación de Configuración renovada**: nuevo estilo de cristal, navegación más clara, cabecera rediseñada, acciones rápidas de apariencia y rendimiento, y búsqueda con Ctrl+K para encontrar ajustes directamente.
- **Marco neón configurable**: ahora hay controles de ritmo, ancho, altura, expansión con el ritmo e intensidad en Configuración → Apariencia.
- **Página dedicada al Rendimiento**: nuevos perfiles Rendimiento máximo, Equilibrado y Visual, controles de animación, interruptores para efectos exigentes y acciones de rendimiento con un solo clic.
- **Controles de posición de la barra mejorados**: el selector de posición en Configuración → Barra conserva ahora su diseño y permanece visible.
- **Mejoras de fiabilidad y seguridad**: gestión mejorada de los widgets del escritorio, validación del tamaño de los archivos de fondos y gestión del ciclo de vida de los apartamentos COM.
- **Win+Izquierda y Win+Derecha vuelven a acomodar ventanas**: el espacio de la barra se reserva ahora con las franjas AppBar de Windows, y el área de trabajo solo se fija directamente cuando un borde no se pudo reservar. Fijarla justo después de las franjas dejaba desfasado el destino del acomodo de Windows, así que Win+Izquierda y Win+Derecha no hacían nada mientras Win+Arriba y Win+Abajo sí funcionaban.
- **Mezclador de volumen rediseñado**: el mezclador muestra cuántas apps están sonando y tiene un acceso a la configuración de sonido de Windows.

## [0.1.88]

### English

- **The dashboard is one view again, and more compact**: the user header, clock, month, CPU/memory/disk meters, weather and the playing song are shown together again, without the category tabs. The weather summary opens the full forecast with a click. The large workspaces strip at the bottom of the panel is gone (the desktops stay in the bar), and the rest of the panel is tighter.
- **The bar's position controls are visible again**: Settings → Bar's first card (persistent, side, centered) was being squeezed to a thin line by the page layout, so it could not be seen or used; it now keeps its height.
- **Desktop boxes do more**: category boxes cap at the screen height and scroll their rows with the wheel (rows out of view are neither drawn nor clickable); drag a box's bottom-right corner to set its columns and rows. Each box's own menu can lock it (no dragging), make it roll up to its title until hovered, or pick its surface: glass, liquid, frosted, dark, solid or none. The surface follows the widgets' background styles.
- **Glass that matches the screen**: Settings → Panels → Desktop has a new "Sample the screen for colours" option. Norbanner samples the screen for the glass and theme colours and refreshes it every 10 seconds, so it matches wallpaper programs such as Wallpaper Engine; the lens refracts the full-size capture. Sampling pauses while an app is full screen, including borderless full screen, and the layers hidden for a capture are always shown again.
- **Font pickers with a live preview**: Settings → Appearance → Fonts lists every installed family in a dropdown, with a preview of the chosen font. A text field remains as the fallback when the list cannot be read.
- **A redesigned Settings window**: a softer glass look, a clearer sidebar and header, quick-action buttons (dark/light, neon, transparency, maximum performance) and a **Ctrl+K search** that jumps straight to any setting.
- **Neon frame controls**: Settings → Appearance now has rhythm, width, height, beat expansion and brightness for the neon light around the windows.
- **A dedicated Performance page**: profile cards (Maximum performance, Balanced, Visual), animation controls, toggles for the heaviest effects, and one-click actions to switch to maximum performance or turn off heavy effects.

### Español

- **El panel vuelve a ser una sola vista, y más compacto**: la cabecera del usuario, el reloj, el mes, los medidores de CPU, memoria y disco, el tiempo y la canción que suena se muestran otra vez juntos, sin las pestañas de categorías. El resumen del tiempo abre el pronóstico completo con un clic. La barra grande de espacios que había abajo del panel ya no está (los espacios siguen en la barra) y el resto del panel es más ajustado.
- **Los controles de posición de la barra vuelven a verse**: la primera tarjeta de Configuración → Barra (fija, lado, centrada) se comprimía hasta una línea fina por el diseño de la página, así que no se podía ver ni usar; ahora conserva su altura.
- **Las cajas del escritorio hacen más**: las cajas de categorías se cortan a la altura de la pantalla y desplazan sus filas con la rueda (las filas fuera de vista no se dibujan ni se pueden pulsar); arrastra la esquina inferior derecha de una caja para fijar sus columnas y filas. El menú de cada caja permite bloquearla (sin arrastrarla), hacer que se enrolle hasta su título hasta que el puntero esté encima o elegir su superficie: cristal, líquido, esmerilado, oscuro, sólido o ninguna. La superficie sigue el estilo de fondo de los widgets.
- **Un cristal que coincide con la pantalla**: Configuración → Paneles → Escritorio tiene una opción nueva, "Muestrear la pantalla para los colores". Norbanner toma la pantalla para el cristal y los colores del tema y los refresca cada 10 segundos, así coincide con programas de fondo como Wallpaper Engine; la lente refracta la captura completa. El muestreo se pausa mientras una app está a pantalla completa, incluidas las que no tienen bordes, y las capas que se ocultan para capturar siempre se vuelven a mostrar.
- **Selector de fuentes con vista previa**: Configuración → Apariencia → Fuentes lista todas las familias instaladas en un desplegable, con una vista previa de la fuente elegida. Un campo de texto queda como respaldo cuando la lista no se puede leer.
- **Ajustes renovado**: un aspecto más suave, barra lateral y cabecera más claras, botones de acciones rápidas (oscuro/claro, neón, transparencia, rendimiento máximo) y una **búsqueda con Ctrl+K** que lleva directamente a cualquier ajuste.
- **Controles del marco neón**: Ajustes → Apariencia ahora tiene ritmo, ancho, altura, expansión con el ritmo e intensidad para la luz neón alrededor de las ventanas.
- **Página de Rendimiento**: tarjetas de perfil (Rendimiento máximo, Equilibrado, Visual), controles de animaciones, interruptores para los efectos más pesados y acciones de un clic para pasar a rendimiento máximo o apagar los efectos pesados.

## [0.1.87]

### English

- **Swap the app icons and the app's name on the bar**: right-click an empty spot of the bar and choose "Swap app icons and name", or use the new button in Settings → Bar. The icons move to where the name was and the name to where the icons were. It works with the bar on any edge (left, right, top or bottom), and choosing it again puts them back.
- **Releases no longer fail when the build machine's antivirus is still starting**: the release check now waits for Microsoft Defender to come on before analyzing the files. The analysis is still required.

### Español

- **Intercambia los iconos y el nombre de la app en la barra**: clic derecho en un espacio vacío de la barra y elige "Intercambiar iconos y nombre de la app", o usa el botón nuevo en Configuración → Barra. Los iconos pasan a donde estaba el nombre y el nombre a donde estaban los iconos. Funciona con la barra en cualquier borde (izquierda, derecha, arriba o abajo), y elegirlo otra vez los devuelve a su sitio.
- **Las publicaciones ya no fallan cuando el antivirus de la máquina de compilación aún está arrancando**: la revisión espera a que Microsoft Defender se encienda antes de analizar los archivos. El análisis sigue siendo obligatorio.

## [0.1.85]

### English

- **Pin any shortcut to the bar**: right-click an empty spot of the bar and choose "Pin a shortcut…" to pick a program, shortcut or game launcher (`.exe`, `.lnk`, `.url`, `.bat`, `.cmd`). Desktop icons of those kinds also offer "Pin to bar". Pinned apps can still be dragged to reorder them.
- **Back to Windows**: a new button in the launcher's footer (next to power), and the `>windows` command, close Norbanner after asking, give the Windows taskbar back and restart Explorer.
- **Previous and next in the bar's music item**: besides play/pause, the bar now has previous and next buttons. They dim when the player cannot skip.
- **Narrower window list on top and bottom bars**: the window panel no longer stretches so wide when the bar is horizontal.
- **The desktop editor respects the bar**: its toolbar and the widget inspector now stay inside the free area, so they no longer press against a top or bottom bar.
- **A clearer commands list in the launcher**: commands are grouped (appearance, desktop, tools, session), with a thin line between groups. Each one shows what to type (`>neon`, `>dark`…), its icon sits on a tinted tile, and the ones that end the session are red. The neon frame has its own icon.
- **Settings looks cleaner**: the update notice is a compact strip instead of a large block, the side pane is narrower in small windows, cards have a soft border and hover, group titles are easier to tell apart, content keeps a readable width in large windows, and the update progress bar is drawn.
- Fixed: closing the launcher with the `>wallpaper` command still typed and opening it again showed the pinned apps as empty wallpaper slides. It now opens clean on its home view.

### Español

- **Ancla cualquier acceso directo a la barra**: clic derecho en un espacio vacío de la barra y elige "Anclar un acceso directo…" para escoger un programa, acceso directo o el launcher de un juego (`.exe`, `.lnk`, `.url`, `.bat`, `.cmd`). Los iconos del escritorio de esos tipos también ofrecen "Fijar en la barra". Las apps ancladas se siguen pudiendo arrastrar para reordenarlas.
- **Volver a Windows**: un botón nuevo en el pie del lanzador (junto a apagar), y el comando `>windows`, cierran Norbanner después de preguntar, devuelven la barra de tareas de Windows y reinician el Explorador.
- **Anterior y siguiente en la música de la barra**: además de reproducir/pausar, la barra tiene botones de anterior y siguiente. Se atenúan cuando el reproductor no puede saltar.
- **Lista de ventanas más angosta con la barra arriba o abajo**: el panel de ventanas ya no se estira tanto cuando la barra es horizontal.
- **El editor del escritorio respeta la barra**: su barra de herramientas y el inspector de widgets quedan dentro del área libre, así que ya no se pegan a una barra arriba o abajo.
- **Lista de comandos más clara en el lanzador**: los comandos van agrupados (apariencia, escritorio, herramientas, sesión), con una línea fina entre grupos. Cada uno muestra lo que hay que escribir (`>neon`, `>dark`…), su icono va en un cuadro con color y los que cierran la sesión van en rojo. El marco neón tiene su propio icono.
- **Ajustes se ve más limpio**: el aviso de actualización es una franja compacta en lugar de un bloque grande, el panel lateral es más angosto en ventanas pequeñas, las tarjetas tienen un borde suave y resaltado al pasar el ratón, los títulos de grupo se distinguen mejor, el contenido mantiene un ancho legible en ventanas grandes y la barra de progreso de la actualización se dibuja.
- Arreglado: al cerrar el lanzador con el comando `>wallpaper` escrito y volver a abrirlo, las apps ancladas salían como diapositivas de fondo vacías. Ahora abre limpio en su vista de inicio.

## [0.1.84]

### English

- **Wallpaper gallery in the launcher**: the `>wallpaper` command now shows a gallery of previews, with keyboard navigation, cached decoding and animated selection. Gallery style and animation can be configured in Settings.
- **More reliable weather location**: automatic location lookup now falls back to ipinfo.io when ipapi.co cannot provide a location, and repeated lookup errors are logged only once.
- **Safer Settings launch**: debug builds now open the development Settings app only when that exact executable is already running.
- **Weather stays visible in tight bars**: the weather item remains visible while optional bar content is reduced.
- **A categorized dashboard**: the top dashboard now opens on Dashboard and separates Media, Performance, Weather and Workspaces into their own pages. Category changes glide with a smooth fade-and-slide transition.
- **Settings opens once**: the launcher now starts the Settings app directly, without falling back to the configuration file in debug builds or launching it twice.
- Fixed: desktop widgets froze after leaving the desktop editor, or did not show at all, and with two monitors they did not work on the main one. A full-screen overlay window that hides nothing (a graphics card's overlay, Xbox Game Bar, a recorder) counted as an app covering the desktop, so the widgets stopped updating. Overlays are now ignored. When something really covers the desktop, the log now says which window it is.

### Español

- **Galería de fondos en el lanzador**: el comando `>wallpaper` ahora muestra una galería de vistas previas, con navegación por teclado, decodificación en caché y selección animada. El estilo y la animación de la galería se pueden configurar en Ajustes.
- **Ubicación del tiempo más fiable**: la ubicación automática ahora usa ipinfo.io cuando ipapi.co no puede proporcionar una ubicación, y los errores repetidos se registran una sola vez.
- **Apertura más segura de Ajustes**: las compilaciones de depuración ahora abren la aplicación de Ajustes de desarrollo solo cuando ese ejecutable exacto ya está en ejecución.
- **El tiempo sigue visible en barras estrechas**: el elemento del tiempo permanece visible mientras se reduce el contenido opcional de la barra.
- **Panel por categorías**: el panel superior ahora abre Panel y separa Multimedia, Rendimiento, Tiempo y Espacios en páginas propias. Los cambios de categoría usan una transición suave con desvanecimiento y desplazamiento.
- **Ajustes se abre una sola vez**: el lanzador inicia la aplicación Ajustes directamente, sin abrir el archivo de configuración en compilaciones de depuración ni lanzarla dos veces.
- Arreglado: los widgets del escritorio se congelaban al salir del editor del escritorio, o no aparecían, y con dos monitores no funcionaban en el principal. Una ventana superpuesta de pantalla completa que no tapa nada (el overlay de la tarjeta gráfica, la Xbox Game Bar, un grabador) contaba como una app que cubre el escritorio, así que los widgets dejaban de actualizarse. Ahora esas capas se ignoran. Cuando algo cubre de verdad el escritorio, el log dice qué ventana es.

## [0.1.82]

### English

- **Reorder pinned apps in the bar**: drag a pinned app along the bar to move it. As it passes another pinned app they swap places, and the new order is saved when you let go. A short press still opens or brings up the app as before. This works with the bar on any edge.

### Español

- **Reordenar las apps ancladas en la barra**: arrastra una app anclada a lo largo de la barra para moverla. Al pasar por encima de otra app anclada se intercambian de sitio, y el nuevo orden se guarda al soltar. Una pulsación corta sigue abriendo o trayendo al frente la app como antes. Funciona con la barra en cualquier borde.

## [0.1.81]

### English

- Fixed: maximized windows sometimes slipped under the bar for a few seconds and then moved back. Explorer recomputes the work area by itself now and then (for example when the hour changes) and made it the whole screen again. Norbanner noticed only every five seconds. It now registers the bar and frame with Explorer again, as invisible AppBars on each edge, so those recomputations keep the reserved space and windows no longer move. The work area is still also set directly, and it is checked every second instead of every five.
- Fixed: the hidden tray icons bubble could open over the Wi-Fi panel and stay there while the pointer moved over the network list. While the Wi-Fi, Bluetooth or battery panel or the launcher is open, the bubble no longer opens on hover. Clicking the tray button closes the panel first.

### Español

- Arreglado: a veces las ventanas maximizadas se metían unos segundos debajo de la barra y luego volvían a su sitio. Explorer recalcula por su cuenta el área de trabajo de vez en cuando (por ejemplo, al cambiar la hora) y la volvía a poner como la pantalla entera. Norbanner solo lo notaba cada cinco segundos. Ahora vuelve a registrar la barra y el marco en Explorer, como AppBars invisibles en cada borde, así que esos recálculos respetan el espacio reservado y las ventanas ya no se mueven. El área de trabajo se sigue fijando también directamente y se revisa cada segundo en vez de cada cinco.
- Arreglado: la burbuja de iconos ocultos de la bandeja podía abrirse encima del panel de Wi-Fi y quedarse ahí mientras el puntero pasaba por la lista de redes. Con el panel de Wi-Fi, Bluetooth o batería, o el lanzador abiertos, la burbuja ya no se abre al pasar el ratón. Al hacer clic en el botón de la bandeja, primero se cierra el panel.

## [0.1.80]

### English

- Fixed: desktop widgets could sit under the bar or the frame (for example the lyrics widget against the left edge, cut off by a left bar). Widgets now always stay in the part of the screen the bar and frame leave free, with the bar on any edge: left, right, top or bottom. They are kept there when drawn, dragged, resized, added or moved to a free place. Their saved positions are not changed, so moving the bar to another edge and back puts them where they were.
- Desktop icons and category boxes also stay clear of the bar and frame, even at a moment when Windows drops the reserved space.

### Español

- Arreglado: los widgets del escritorio podían quedar debajo de la barra o del marco (por ejemplo, el widget de letras pegado al borde izquierdo, cortado por la barra izquierda). Ahora los widgets siempre se quedan en la parte de la pantalla que dejan libre la barra y el marco, con la barra en cualquier borde: izquierda, derecha, arriba o abajo. Se mantienen ahí al dibujarlos, arrastrarlos, cambiarles el tamaño, añadirlos o moverlos a un hueco libre. Sus posiciones guardadas no cambian, así que si mueves la barra a otro borde y la devuelves, vuelven a donde estaban.
- Los iconos del escritorio y las cajas de categorías tampoco se meten bajo la barra ni el marco, aunque Windows suelte un momento el espacio reservado.

## [0.1.79]

### English

- **A cleaner Star Play**: the start screen is now pure black, like an arcade cabinet. Only the stars racing at you, the **STAR PLAY** title, the PLAY button and the countdown remain. The striped sun, the coloured sky, the grid floor, the scan lines and the Norbanner logo are gone.

### Español

- **Un Star Play más limpio**: la pantalla de entrada ahora es negra por completo, como una máquina arcade. Solo quedan las estrellas que vienen hacia ti, el título **STAR PLAY**, el botón PLAY y la cuenta atrás. Se quitaron el sol a rayas, el cielo de colores, el suelo cuadriculado, las líneas de escaneo y el logo de Norbanner.

## [0.1.78]

### English

- **The battery follows the bar**: on a bar at the top or bottom, the battery capsule now lies down, with its terminal on the right, the liquid filling from left to right and the percentage beside it. On a bar at the left or right edge it stands up as before, with the percentage under it.

### Español

- **La batería sigue a la barra**: con la barra arriba o abajo, la cápsula de la batería ahora va acostada, con el borne a la derecha, el líquido llenándose de izquierda a derecha y el porcentaje al lado. Con la barra a la izquierda o a la derecha va de pie como antes, con el porcentaje debajo.

## [0.1.77]

### English

- Fixed: since 0.1.76, windows went under the bar and the frame, in any bar position. Announcing the new work area made Explorer (with its taskbar hidden) recompute it at once as the whole screen. Norbanner then spent its time putting it back. The reservation is now set without announcing it, so it stays.
- Fixed: windows that were already maximized now fit inside the frame as soon as the space is reserved, without having to maximize them again. When the space is given back, they grow back to the whole screen.

### Español

- Arreglado: desde la 0.1.76 las ventanas se metían debajo de la barra y del marco, con la barra en cualquier posición. Al anunciar la nueva área de trabajo, Explorer (con su barra de tareas oculta) la recalculaba al instante como la pantalla entera. Norbanner se pasaba el tiempo volviendo a ponerla. Ahora la reserva se aplica sin anunciarla y se mantiene.
- Arreglado: las ventanas que ya estaban maximizadas se ajustan dentro del marco en cuanto se reserva el espacio, sin tener que volver a maximizarlas. Al liberar el espacio vuelven a ocupar toda la pantalla.

## [0.1.76]

### English

- **Reserving the bar's space without AppBars**: the room the bar and frame take is now worked out per monitor (from `GetMonitorInfoW`) and set directly as that monitor's work area (`SPI_SETWORKAREA`), instead of registering AppBar windows with `SHAppBarMessage`. It is redone when the screens change (`WM_DISPLAYCHANGE`). If Windows resets it, it goes back within a second. If another program keeps fighting over it, Norbanner leaves it alone for a minute instead of looping. The original work area of each monitor is restored when the space is released or the shell closes.
- The bar's items are now laid out by a small flex container that runs vertically or horizontally. Fixed items keep their length, spacers share what is left, and centred mode gathers them in the middle. The side bars and the top and bottom bars share a single layout instead of duplicated arithmetic.

### Español

- **Reserva del espacio de la barra sin AppBars**: el espacio que ocupan la barra y el marco ahora se calcula por monitor (con `GetMonitorInfoW`) y se aplica directamente como el área de trabajo de ese monitor (`SPI_SETWORKAREA`), en lugar de registrar ventanas AppBar con `SHAppBarMessage`. Se vuelve a calcular cuando cambian las pantallas (`WM_DISPLAYCHANGE`). Si Windows la restablece, se vuelve a poner en menos de un segundo. Si otro programa se la pelea en bucle, Norbanner le cede un minuto en vez de entrar en un bucle. Al liberar el espacio o cerrar el shell se restaura el área de trabajo original de cada monitor.
- Los elementos de la barra ahora los coloca un pequeño contenedor flex que funciona en vertical o en horizontal. Los elementos fijos conservan su tamaño, los espaciadores se reparten el resto y el modo centrado los junta en el medio. Las barras laterales y las barras de arriba y abajo comparten un único layout en vez de cálculos duplicados.

## [0.1.75]

### English

- Fixed: the **Neon frame** switch in the desktop's right-click menu (and the `>neon` command) did nothing. The change was never saved, so the next read of the settings undid it at once. It now turns the neon frame on and off and is remembered.

### Español

- Arreglado: el interruptor **Marco neón** del menú del clic derecho del escritorio (y el comando `>neon`) no hacía nada. El cambio no se guardaba, así que la siguiente lectura de los ajustes lo deshacía al instante. Ahora enciende y apaga el marco neón y se recuerda.

## [0.1.74]

### English

- **The neon frame follows the bubbles**: it now runs along the whole edge of the shell's surface, around every bubble that grows out of the frame (the hidden icons, the volume, Wi-Fi…) instead of cutting across them, and its glow falls off softly into the windows' area. The surface's own shader draws it, so it costs almost nothing.

### Español

- **El marco neón sigue las burbujas**: ahora recorre todo el borde de la superficie del shell, rodeando cada burbuja que sale del marco (iconos ocultos, volumen, Wi-Fi…) en vez de cruzarlas, y su resplandor se difumina suavemente hacia el área de ventanas. Lo dibuja el propio shader de la superficie, así que apenas cuesta rendimiento.

## [0.1.73]

### English

- **Smoother desktop editing.** Three things made the editor stutter, and all are fixed:
  - Its grid was thousands of dots drawn one by one on every frame. It is now drawn once into a picture, at the screen's real pixels.
  - Each tilted widget made a new offscreen picture on the GPU on every frame. Those pictures are now kept and reused.
  - Every frame of anything (the bar's too) laid out the desktop's icons and drop places for every screen. Now only the screens being redrawn are laid out.
- **Neon frame on or off at hand**: besides Settings → Appearance → Neon frame, the desktop's right-click menu has a "Neon frame" switch, and the launcher has the command `>neon`.

### Español

- **Editar el escritorio va más fluido.** Tres cosas hacían ir a tirones el editor, y las tres están arregladas:
  - Su rejilla eran miles de puntos dibujados uno a uno en cada fotograma. Ahora se dibuja una sola vez en una imagen, con los píxeles reales de la pantalla.
  - Cada widget inclinado creaba una imagen nueva en la GPU en cada fotograma. Ahora esas imágenes se guardan y se reutilizan.
  - Cada fotograma de cualquier cosa (también de la barra) recolocaba los iconos y las zonas de soltar de todas las pantallas. Ahora solo se recolocan las pantallas que se redibujan.
- **Marco neón a mano**: además de Ajustes → Apariencia → Marco neón, el menú del clic derecho del escritorio tiene el interruptor «Marco neón», y el lanzador tiene el comando `>neon`.

## [0.1.72]

### English

- The bar's music item now shows only on a top or bottom bar; a side bar no longer shows the cover with its progress ring.

### Español

- El elemento de música de la barra ahora solo aparece en una barra superior o inferior; una barra lateral ya no muestra la portada con su anillo de progreso.

## [0.1.71]

### English

- **An idle shell now really sleeps.** Until now a 33 ms timer woke Norbanner 30 times a second, all the time, to look where the pointer was (and another one 25 times a second for the avatar's beat). The mouse is now followed through raw input: Windows says when it moves (no hook, so the mouse never slows down), and the quick timers run only while something needs them: right after the mouse moves, while something on screen moves on its own (the launcher, a spinner, the charger animation, the neon frame or the music while a song plays) and the avatar's beat only while it shows. With nothing going on, Norbanner waits in its message loop and wakes once a second for the clock.

### Español

- **El shell en reposo ahora duerme de verdad.** Hasta ahora un temporizador de 33 ms despertaba a Norbanner 30 veces por segundo, siempre, para mirar dónde estaba el puntero (y otro, 25 veces por segundo, para el latido del avatar). Ahora el ratón se sigue con raw input: Windows avisa cuando se mueve (sin hook, así que el ratón nunca se ralentiza), y los temporizadores rápidos solo funcionan mientras algo los necesita: justo después de mover el ratón, mientras algo en pantalla se mueve solo (el lanzador, un indicador de carga, la animación del cargador, el marco neón o la música mientras suena una canción) y el latido del avatar solo mientras se ve. Si no pasa nada, Norbanner espera en su bucle de mensajes y despierta una vez por segundo para el reloj.

## [0.1.70]

### English

- Fixed: **memory kept growing** (up to hundreds of MB) while using the desktop. Every new wallpaper and every song's cover stayed in video memory forever; the old ones are now let go, and the shell keeps at most 160 MB of pictures on the GPU, letting the oldest go first. The wallpaper slider's pictures go when it closes.
- Fixed: **freezes with Wallpaper Engine and the desktop's widgets.** Wallpaper Engine rewrites its settings file often, and each time Norbanner decoded the wallpaper again at full screen size (and kept it). Now only a real change of Wallpaper Engine's wallpaper counts, and the full-size picture isn't decoded at all while Wallpaper Engine shows its own (the desktop doesn't paint it).
- Wallpaper Engine's (and Lively's) window no longer counts as an app covering the desktop, so the widgets don't vanish because of it. If another program keeps moving the desktop's windows back and forth, Norbanner now gives way for a few seconds instead of fighting it in a loop (which could freeze the screen), and writes it in its log.

### Español

- Arreglado: **la memoria no paraba de crecer** (hasta cientos de MB) al usar el escritorio. Cada fondo nuevo y la portada de cada canción se quedaban para siempre en la memoria de vídeo; ahora los antiguos se liberan, y el shell guarda como máximo 160 MB de imágenes en la GPU, liberando primero las más antiguas. Las imágenes del carrusel de fondos se liberan al cerrarlo.
- Arreglado: **congelamientos con Wallpaper Engine y los widgets del escritorio.** Wallpaper Engine reescribe a menudo su archivo de ajustes, y cada vez Norbanner volvía a decodificar el fondo a tamaño de pantalla completa (y lo guardaba). Ahora solo cuenta un cambio real del fondo de Wallpaper Engine, y la imagen a tamaño completo ni siquiera se decodifica mientras Wallpaper Engine muestra el suyo (el escritorio no la pinta).
- La ventana de Wallpaper Engine (y la de Lively) ya no cuenta como una app que tapa el escritorio, así que los widgets no desaparecen por su culpa. Si otro programa mueve una y otra vez las ventanas del escritorio, Norbanner ahora le cede el sitio unos segundos en vez de pelearse con él en bucle (lo que podía congelar la pantalla) y lo anota en su registro.

## [0.1.69]

### English

- **Performance profiles**: Settings → Appearance → Performance offers **Maximum performance**, **Balanced** and **Visual**. Maximum performance really lightens the shell: the desktop's moving widgets run at 20 frames a second (instead of 30–60), animations are shorter, the lyrics island moves less often, panels are drawn without the frosted-glass blur and the neon frame is off. Visual runs every effect at the smoothest rate. The neon frame and the visualizers no longer redraw behind a full-screen app.
- **Wallpaper command, now a slider**: `>wallpaper ` in the launcher shows the folder's wallpapers as little desktops (the bar and the frame drawn over each, as they will look), the chosen one in the middle and its neighbours at the sides, gliding smoothly. ←/→, the wheel, the arrows, the dots or a click on a neighbour move through them; it starts on the wallpaper set now, marked "Current". Enter, a click on the middle one or **Apply** sets it without closing the launcher.
- **Commands show what they are doing**: "Applying wallpaper…" with a spinner, then "Wallpaper applied" (or what went wrong, for example when Wallpaper Engine controls the wallpaper); changing the theme's look says "Done". Commands that open something (the desktop editor, settings…) close the launcher first so it isn't in the way, and the screenshot button waits for the launcher to go so it isn't in the picture.
- **Music in the bar**: a new bar item shows the song playing (cover, a little equalizer, title and artist, play/pause and a thin progress line) on a top or bottom bar; on a side bar, the cover with its progress as a ring. It only appears while something plays, and Settings → Bar → Items moves it or turns it off.
- **Centered bar**: Settings → Bar → Centered gathers the bar's items in the middle on a soft glass island, like a dock.

### Español

- **Perfiles de rendimiento**: Ajustes → Apariencia → Rendimiento ofrece **Rendimiento máximo**, **Equilibrado** y **Visual**. Rendimiento máximo aligera de verdad el shell: los widgets animados del escritorio van a 20 fotogramas por segundo (en vez de 30–60), las animaciones son más cortas, la isla de letras se mueve con menos frecuencia, los paneles se dibujan sin el desenfoque de cristal y el marco neón se apaga. Visual ejecuta todos los efectos con la máxima fluidez. El marco neón y los visualizadores ya no se redibujan detrás de una app a pantalla completa.
- **El comando Wallpaper, ahora un carrusel**: `>wallpaper ` en el lanzador muestra los fondos de la carpeta como pequeños escritorios (con la barra y el marco dibujados encima, tal como se verán), el elegido en el centro y sus vecinos a los lados, deslizándose con suavidad. ←/→, la rueda, las flechas, los puntos o un clic en un vecino recorren la lista; empieza en el fondo actual, marcado «Actual». Enter, un clic en el del centro o **Aplicar** lo pone sin cerrar el lanzador.
- **Los comandos muestran lo que hacen**: «Aplicando fondo…» con un indicador giratorio, luego «Fondo aplicado» (o qué falló, por ejemplo cuando Wallpaper Engine controla el fondo); cambiar el aspecto del tema dice «Listo». Los comandos que abren algo (el editor de escritorio, los ajustes…) cierran antes el lanzador para que no estorbe, y el botón de captura espera a que el lanzador se vaya para que no salga en la imagen.
- **Música en la barra**: un nuevo elemento de la barra muestra la canción que suena (portada, un pequeño ecualizador, título y artista, reproducir/pausa y una fina línea de progreso) en una barra superior o inferior; en una barra lateral, la portada con su progreso como anillo. Solo aparece mientras suena algo, y Ajustes → Barra → Elementos permite moverlo o desactivarlo.
- **Barra centrada**: Ajustes → Barra → Centrada reúne los elementos de la barra en el centro sobre una isla de cristal suave, como un dock.

## [0.1.68]

### English

- **Star Play**, a new start screen in arcade style: pixel lettering, a sunset over a neon grid, a starfield and a big **PLAY** button. Press PLAY, Enter or Space to go in, or it goes in by itself after a five-second countdown that never starts over. Going in flashes and dissolves into the desktop. It shows over everything until then, and Settings → Appearance → Startup animation turns it off.
- **Game Over screens** in the same style before shutting down (GAME OVER), restarting (NEW GAME), signing out (PLAYER OUT) and sleeping (PAUSE).
- **Audio visualizer widget**: shows the sound playing on the PC, whatever app plays it, in six styles: bars, wave, circle, fluid, minimal and pulse (follows the beat). It takes the cover's colour unless you pick another colour, and breathes quietly in silence. The sound is only analysed while a song plays and something shows it.
- **Neon frame**: a soft light around the windows' area in the playing song's cover colour, brighter on each beat. Settings → Appearance → Neon frame turns it off.
- **Drip widget**: the liquid takes the colour of the song's cover, and the drips move more naturally: they stretch slowly, faster as they get heavier, let go, then spring back with a small wobble.

### Español

- **Star Play**, una nueva pantalla de inicio estilo arcade: letras pixeladas, un atardecer sobre una cuadrícula neón, un campo de estrellas y un gran botón **PLAY**. Pulsa PLAY, Enter o Espacio para entrar; si no, entra sola tras una cuenta regresiva de cinco segundos que nunca se reinicia. Al entrar hay un destello y se disuelve en el escritorio. Hasta entonces se muestra por encima de todo, y Ajustes → Apariencia → Animación de inicio la desactiva.
- **Pantallas de Game Over** con el mismo estilo antes de apagar (GAME OVER), reiniciar (NEW GAME), cerrar sesión (PLAYER OUT) y suspender (PAUSE).
- **Widget visualizador de audio**: muestra el sonido que suena en el PC, lo reproduzca la app que sea, en seis estilos: barras, onda, círculo, fluido, mínimo y pulso (sigue el ritmo). Toma el color de la portada salvo que elijas otro, y respira suavemente en silencio. El sonido solo se analiza mientras suena una canción y algo lo muestra.
- **Marco neón**: una luz suave alrededor del área de ventanas con el color de la portada de la canción, más intensa en cada golpe. Ajustes → Apariencia → Marco neón lo desactiva.
- **Widget de goteo**: el líquido toma el color de la portada de la canción y las gotas se mueven de forma más natural: se estiran despacio, más rápido a medida que pesan, se sueltan y vuelven con un pequeño rebote.

## [0.1.67]

### English

- **Wallpaper Engine has priority.** While it runs, Norbanner's desktop no longer paints its own wallpaper (or a still preview of Wallpaper Engine's) over it, so the moving wallpaper shows. Norbanner notices within a few seconds when Wallpaper Engine starts, closes or starts again, without a restart, and its own wallpaper comes back when Wallpaper Engine closes. The shell's colours follow whichever wallpaper shows.
- **Tilt both ways**: besides the horizontal tilt, widgets can tilt vertically (top or bottom closer), and both combine. The desktop editor and the widget menu offer both, shown live on the widget.
- **Reset theme colour**: the desktop editor has a button that puts a widget back in the theme's colour, and Settings → Appearance has one that brings back the theme's default colours (source and variant) without touching anything else.
- **Charger animation**: plugging the charger in or out makes the bar's battery glow for about three seconds (light running up the liquid and the bolt beating in, or the bolt shrinking away), and a small notice in the lower right corner says "Charging · 45 %", "Connected" or "Unplugged". It only happens on a real change.

### Español

- **Wallpaper Engine tiene prioridad.** Mientras se ejecuta, el escritorio de Norbanner ya no pinta su propio fondo (ni una vista previa fija del de Wallpaper Engine) encima, así que se ve el fondo animado. Norbanner nota en pocos segundos cuándo Wallpaper Engine se inicia, se cierra o vuelve a iniciarse, sin reiniciar, y su propio fondo vuelve cuando Wallpaper Engine se cierra. Los colores del shell siguen al fondo que se ve.
- **Inclinación en los dos ejes**: además de la inclinación horizontal, los widgets pueden inclinarse en vertical (arriba o abajo más cerca), y ambas se combinan. El editor de escritorio y el menú del widget ofrecen las dos, con vista previa en el propio widget.
- **Restablecer color del tema**: el editor de escritorio tiene un botón que devuelve un widget al color del tema, y Ajustes → Apariencia tiene otro que recupera los colores predeterminados del tema (origen y variante) sin tocar nada más.
- **Animación del cargador**: al conectar o desconectar el cargador, la batería de la barra se ilumina unos tres segundos (luz que sube por el líquido y el rayo que late, o el rayo que se encoge) y un pequeño aviso en la esquina inferior derecha dice «Cargando · 45 %», «Conectado» o «Desconectado». Solo ocurre con un cambio real.

## [0.1.66]

### English

- Fixed: **Enter or Space opened Windows' Start menu.** Windows' hidden taskbar could keep the keyboard focus with its Start button selected (after a click on the desktop, Win+D, or closing the window in front); those two keys no longer reach it. Every Windows shortcut keeps working.
- **Notes are kept apart from their widgets**, in `%APPDATA%\Norbanner\notes\notes.json`, and saved as you type: removing a notes widget no longer loses its note. Under each note, a strip of the other kept notes scrolls sideways (mouse wheel): click one to open and edit it there, × deletes it for good, and + starts a new note. The widget's menu has "Open notes folder".
- Fixed: dragging the music widget sometimes opened the player instead of moving it. A press on a widget now moves it as soon as the pointer moves; a click still opens the player and the controls still work.
- The **update bubble** has two choices: **Update now** downloads and installs in the background while the bubble shows the download, the installation and any error (with Try again); **Later** puts it off for a few hours without forgetting the update. After updating, the bubble says so.

### Español

- Arreglado: **Enter o Espacio abrían el menú Inicio de Windows.** La barra de tareas oculta de Windows podía quedarse con el foco del teclado y su botón Inicio seleccionado (tras un clic en el escritorio, Win+D o cerrar la ventana de delante); esas dos teclas ya no le llegan. Todos los atajos de Windows siguen funcionando.
- **Las notas se guardan aparte de sus widgets**, en `%APPDATA%\Norbanner\notes\notes.json`, y se guardan mientras escribes: quitar un widget de notas ya no pierde su nota. Bajo cada nota, una franja con las demás notas guardadas se desplaza de lado (rueda del ratón): un clic abre una para editarla ahí, × la borra para siempre y + empieza una nota nueva. El menú del widget tiene "Abrir carpeta de notas".
- Arreglado: al arrastrar el widget de música a veces se abría el reproductor en vez de moverse. Ahora, al pulsar sobre un widget, se mueve en cuanto el puntero se desplaza; un clic sigue abriendo el reproductor y los controles siguen funcionando.
- La **burbuja de actualización** tiene dos opciones: **Actualizar ahora** descarga e instala en segundo plano mientras la burbuja muestra la descarga, la instalación y cualquier error (con Reintentar); **Más tarde** la pospone unas horas sin olvidar la actualización. Tras actualizar, la burbuja lo indica.

## [0.1.65]

### English

- Fixed: **automatic updates stopped reaching installed copies.** Releases without Windows code signing no longer published the updater's `latest.json` and signature, so Norbanner never saw 0.1.64. They are published again whenever the updater signature exists, and this version reaches everyone.
- Also arriving with this update, from the work merged since 0.1.63:
  - The bar can sit on any screen edge (left, right, top or bottom), with the dashboard and launcher sides movable.
  - Windows' own context menu for apps in the launcher, Task Manager from the bar, and running as administrator.
  - Wallpaper Engine: Norbanner follows its wallpaper for the theme colours, picking them from its colourful pixels, never overwrites it, and no longer makes it pause as if a full-screen app were running.
  - Sleep works on Modern Standby PCs too.
  - Fixed the desktop edit toolbar staying on screen after pressing Done, and the window preview panel opening away from its tile on top and bottom bars.

### Español

- Arreglado: **las actualizaciones automáticas dejaron de llegar a los equipos.** Las versiones sin firma de código de Windows ya no publicaban el `latest.json` ni la firma del actualizador, así que Norbanner nunca vio la 0.1.64. Vuelven a publicarse siempre que existe la firma del actualizador, y esta versión llega a todos.
- Llega también con esta actualización, de lo fusionado desde la 0.1.63:
  - La barra puede ir en cualquier borde de la pantalla (izquierda, derecha, arriba o abajo), y se pueden mover los lados del panel y del lanzador.
  - El menú contextual propio de Windows para las apps del lanzador, el Administrador de tareas desde la barra y ejecutar como administrador.
  - Wallpaper Engine: Norbanner sigue su fondo para los colores del tema, tomándolos de sus píxeles con más color, nunca lo sobrescribe y ya no hace que se pause como si hubiera una app a pantalla completa.
  - La suspensión funciona también en equipos con Modern Standby.
  - Arreglado que la barra de edición del escritorio se quedara en pantalla tras pulsar Listo, y que el panel de vistas previas de ventanas se abriera lejos de su icono con la barra arriba o abajo.

## [0.1.64]

### English

- The **Dashboard has two tabs**, Dashboard and Weather. Weather is a full-size page with animated conditions, temperature, feels-like, today's high/low, humidity, wind, rain chance, sunrise/sunset, the next hours and a seven-day forecast.
- A new **Weather** bar item (Settings → Bar → Items, off by default) shows the animated icon and temperature on side, top or bottom bars. A click opens the Dashboard on Weather; enabled items refresh every 30 minutes.
- Weather uses IP-based location when no place is configured, refreshes stale data when opened, and offers Refresh/Try again actions.
- The **battery status** now opens a matching popout with charge, charging state, Energy Saver state and a Power Settings button. It closes on outside clicks and keeps the same glass/colour treatment as the rest of the shell.
- CPU, memory and disk meters have clearer labels, transparent tracks and gradient fills.
- Settings now reports malformed `shell.json` errors instead of silently replacing them with defaults, serializes saves to avoid races, and refreshes wallpaper previews after clearing the wallpaper.
- Fixed stale wallpaper worker results, fallback to the normal wallpaper when Wallpaper Engine's file cannot decode, and malformed drawer IPC commands.

### Español

- El **Panel tiene dos pestañas**, Panel y Tiempo. Tiempo ocupa una página completa con condiciones animadas, temperatura, sensación térmica, máximas/mínimas de hoy, humedad, viento, probabilidad de lluvia, amanecer/atardecer, próximas horas y pronóstico de siete días.
- Nuevo elemento **Tiempo** en la barra (Ajustes → Barra → Elementos, desactivado por defecto): icono animado y temperatura en barras laterales, superiores o inferiores. Un clic abre el Panel en Tiempo; los elementos activos se actualizan cada 30 minutos.
- Tiempo detecta la ubicación por IP cuando no se configura una ciudad, renueva datos antiguos al abrirse y ofrece acciones Actualizar/Reintentar.
- El **estado de batería** abre ahora un panel coherente con carga, estado de carga, ahorro de energía y botón de Configuración de energía. Se cierra al hacer clic fuera y usa el mismo cristal y colores del resto de la shell.
- Los medidores de CPU, memoria y disco tienen etiquetas más claras, pistas transparentes y rellenos degradados.
- Configuración informa ahora de errores de `shell.json` mal formado, guarda cambios en orden para evitar carreras y actualiza la vista previa del fondo al borrarlo.
- Corregidos resultados antiguos de workers de fondo, el fallback al fondo normal si el archivo de Wallpaper Engine no se puede decodificar y comandos IPC de paneles mal formados.

## [0.1.63]

### English

- New **Outline** clock style: hollow numbers drawn only by a white edge, with the date below outlined the same way.
- Every clock style now draws its date in its own look: in the time's gradient (digital, stacked, gradient), glowing (neon), on a dark glass strip (flip), made of dots (LED dots), and in the accent colour (rings, orbit).

### Español

- Nuevo estilo de reloj **Contorno**: números huecos, dibujados solo con un borde blanco, y la fecha de abajo con el mismo contorno.
- Cada estilo de reloj dibuja ahora la fecha a su manera: con el degradado de la hora (digital, apilado, degradado), brillando (neón), sobre una franja de cristal oscuro (flip), hecha de puntos (puntos LED) y en el color de acento (anillos, órbita).

## [0.1.62]

### English

- The flip clock's cards are dark, see-through glass with a touch of the
  theme's colour and light digits. While a card flips, the digit behind it
  no longer shows through the turning flap.

### Español

- Las tarjetas del reloj flip son de cristal oscuro translúcido, con un toque
  del color del tema y dígitos claros. Mientras una tarjeta se voltea, el
  dígito de detrás ya no se transparenta a través de la paleta que gira.

## [0.1.61]

### English

- Eight new styles for the clock widget (right-click it → Style):
  - Flip: one light card per digit, split across the middle, that flips
    over when the digit changes, as a split-flap clock.
  - Neon: glowing digits in the theme's colour.
  - Words: a grid of letters that lights up the time in words ("SON LAS
    DIEZ Y CUARTO", "IT IS A QUARTER PAST TEN"), with a dot for each minute
    between the fives.
  - Rings: hours, minutes and seconds as progress rings, the time beside.
  - LED dots: the time drawn in dots.
  - Orbit: the hour, minute and second as planets around a sun.
  - Big gradient: the time in very bold type with the theme's gradient.
  - Retro LCD: a lit LCD panel with its unlit segments showing faintly.

### Español

- Ocho estilos nuevos para el widget de reloj (clic derecho → Estilo):
  - Flip: una tarjeta clara por dígito, partida por la mitad, que se voltea
    cuando cambia el dígito, como un reloj de paletas.
  - Neón: dígitos que brillan con el color del tema.
  - Palabras: una cuadrícula de letras que enciende la hora en palabras
    ("SON LAS DIEZ Y CUARTO"), con un punto por cada minuto entre los cincos.
  - Anillos: horas, minutos y segundos como anillos de progreso, con la hora
    al lado.
  - Puntos LED: la hora dibujada con puntos.
  - Órbita: la hora, los minutos y los segundos como planetas alrededor de un
    sol.
  - Degradado grande: la hora en letra muy gruesa con el degradado del tema.
  - LCD retro: una pantalla LCD encendida con sus segmentos apagados
    visibles de fondo.

## [0.1.60]

### English

- Fixed: pausing Spotify (or another player) sometimes made its window
  panel lose the player and show the plain window list, because Windows can
  hand its "current" media session to another app (a paused browser tab) as
  soon as the player pauses. Norbanner now keeps following the player while
  it is open and paused, and moves to another app only when that one starts
  playing.

### Español

- Arreglado: al pausar Spotify (u otro reproductor) su panel de ventana a
  veces perdía el reproductor y mostraba la lista de ventanas, porque
  Windows puede pasar su sesión multimedia "actual" a otra app (una pestaña
  del navegador en pausa) en cuanto el reproductor se pausa. Ahora
  Norbanner sigue al reproductor mientras esté abierto y en pausa, y solo
  cambia a otra app cuando esa empieza a sonar.

## [0.1.59]

### English

- Fixed: with the Wi-Fi panel (or Bluetooth, the mixer or the launcher)
  open, the pointer over the user's picture opened the session bubble on top
  of it, the two drawn over each other. The pointer no longer opens it while
  another panel is open; a click on the picture closes those panels and
  opens it.

### Español

- Arreglado: con el panel de Wi-Fi (o el de Bluetooth, el mezclador o el
  lanzador) abierto, pasar el ratón por la foto del usuario abría la burbuja
  de sesión encima y se dibujaban una sobre otra. Ahora el ratón no la abre
  mientras otro panel está abierto; un clic en la foto cierra esos paneles y
  la abre.

## [0.1.58]

### English

- New "Drip" style for the music widget: a melting glass card whose drips
  swell and let go of drops while a song plays. The drops fall to the bottom
  of the screen, splash, and gather into a see-through liquid that spreads
  out and slowly fills the desktop, like a jar, with waves, ripples where
  drops land and rising bubbles. It stays (even after a restart) until you
  clean it up: the "Clean up" button on the liquid, or "Clean up the drips"
  in the widget's or the desktop's menu. Its rhythm (slow, normal, fast) is
  in the widget's menu.

### Español

- Nuevo estilo "Goteo" para el widget de música: una tarjeta de cristal
  derretida cuyos goterones crecen y sueltan gotas mientras suena una
  canción. Las gotas caen al fondo de la pantalla, salpican y se juntan en
  un líquido translúcido que se esparce y va llenando el escritorio, como un
  frasco, con olas, ondas donde caen las gotas y burbujas que suben. Se
  queda (incluso tras reiniciar) hasta que lo limpies: el botón "Limpiar"
  sobre el líquido, o "Limpiar el goteo" en el menú del widget o del
  escritorio. Su ritmo (lento, normal, rápido) está en el menú del widget.

## [0.1.56]

### English

- The user's picture on the power button, and in the session bubble, beats
  like a heart: two quick beats and a rest, swelling a little, glowing
  brighter and sending a ripple out of its ring. The bar redraws only while
  it beats.

### Español

- La foto del usuario en el botón de apagado, y en la burbuja de sesión,
  late como un corazón: dos latidos rápidos y una pausa; crece un poco,
  brilla más y suelta una onda desde su anillo. La barra solo se redibuja
  mientras late.

## [0.1.55]

### English

- New startup animation: meteors of light race into the middle and, when
  they hit, colour bursts out and floods the whole screen with a shock wave
  and sparks; the logo pops out of the hit and everything gives way to the
  shell. The app's name no longer shows, only the logo.

### Español

- Nueva animación de inicio: meteoritos de luz se lanzan hacia el centro y,
  al chocar, el color estalla y llena toda la pantalla con una onda expansiva
  y chispas; el logo sale del choque y todo da paso al shell. Ya no aparece
  el nombre de la aplicación, solo el logo.

## [0.1.54]

### English

- Startup animation: while Norbanner starts, streaks of light fall like
  meteors into its logo, light rays turn out of it and the screen flashes
  before the shell appears.
- Shutdown animation: "GAME OVER" through interference (colour split,
  jumping slices, scan lines, noise), then the screen switches off like an
  old tube before the computer shuts down. Both can be turned off in
  Settings → Appearance → Animations.
- The session bubble has smaller, coloured buttons with their names, and
  the main colour moved to Settings (quick colours beside the custom one).
- The light around the user's picture on the power button turns slowly.
- The volume mixer has a livelier look: a gradient badge, apps on tiles,
  glowing sliders, lit default devices and a segmented microphone meter.

### Español

- Animación de inicio: mientras Norbanner arranca, rayos de luz caen como
  meteoritos hacia su logo, salen destellos de él y la pantalla se ilumina
  antes de que aparezca el shell.
- Animación de apagado: "GAME OVER" entre interferencias (colores
  separados, franjas que saltan, líneas de barrido, ruido) y la pantalla se
  apaga como un televisor antiguo antes de que el equipo se apague. Ambas se
  pueden desactivar en Configuración → Apariencia → Animaciones.
- La burbuja de sesión tiene botones más pequeños, de colores y con su
  nombre; el color principal pasó a Configuración (colores rápidos junto al
  personalizado).
- La luz alrededor de la foto del usuario en el botón de apagado gira
  despacio.
- El mezclador de volumen se ve más vivo: insignia con degradado, apps en
  mosaicos, deslizadores que brillan, dispositivos predeterminados
  resaltados y un medidor de micrófono por segmentos.

## [0.1.53]

### English

- The panel of the app that is playing shows just its name, the ✕ to close
  it and the player; the player's bars always have room and move with the
  song, on every screen.
- The volume mixer lists the speakers and the microphones: a click makes
  one Windows' default. It also opens Windows' spatial sound setting and
  tests the microphone with a level bar (nothing is recorded or kept).
- The power button shows the user's picture. The pointer over it opens the
  session bubble beside it (a click keeps it open): who is signed in, sign
  out, shut down, sleep and restart in a row, and the system's main colour
  (the wallpaper's or one of eight). The session menu on the right edge is
  gone.

### Español

- El panel de la app que suena muestra solo su nombre, la ✕ para cerrarla y
  el reproductor; las barras del reproductor siempre tienen espacio y se
  mueven con la canción, en todas las pantallas.
- El mezclador de volumen lista los altavoces y los micrófonos: un clic
  hace uno el predeterminado de Windows. También abre el ajuste de sonido
  espacial de Windows y prueba el micrófono con una barra de nivel (no se
  graba ni se guarda nada).
- El botón de apagado muestra la foto del usuario. Al pasar el ratón por
  encima se abre la burbuja de sesión a su lado (un clic la deja abierta):
  quién ha iniciado sesión, cerrar sesión, apagar, suspender y reiniciar en
  fila, y el color principal del sistema (el del fondo de pantalla o uno de
  ocho). El menú de sesión del borde derecho ya no está.

## [0.1.52]

### English

- The panel beside a playing app's tile in the bar ends with a small
  player: the cover, the song and artist, the song's bars and the buttons.
- The times of the desktop music widget scale with the widget: a small
  player gets small numbers.

### Español

- El panel junto al icono de la app que suena en la barra termina con un
  reproductor pequeño: la portada, la canción y el artista, las barras de
  la canción y los botones.
- Los tiempos del widget de música del escritorio cambian de tamaño con el
  widget: un reproductor pequeño tiene números pequeños.

## [0.1.51]

### English

- The player buttons in an app's window panel are smaller.

### Español

- Los botones de reproducción del panel de ventanas de una app son más
  pequeños.

## [0.1.50]

### English

- Lyrics have two more sources: when lrclib.net has no synced version that
  fits the song, Norbanner looks it up on Better Lyrics' community lyrics
  (Unison) and on the Better Lyrics API, which time every word. With the
  lyrics island on, the song's title, artist, album and length are sent to
  them too.

### Español

- Las letras tienen dos fuentes más: cuando lrclib.net no tiene una versión
  sincronizada que cuadre con la canción, Norbanner la busca en las letras de
  la comunidad de Better Lyrics (Unison) y en la API de Better Lyrics, que
  sincronizan cada palabra. Con la isla de letras activada, también se les
  envían el título, el artista, el álbum y la duración de la canción.

## [0.1.49]

### English

- The panel that opens beside an app's tile in the bar now has the
  player's buttons (previous, play or pause, next) when that app is the one
  playing music, such as Spotify.

### Español

- El panel que se abre junto al icono de una app en la barra ahora tiene
  los botones de reproducción (anterior, reproducir o pausar, siguiente)
  cuando esa app es la que está sonando, como Spotify.

## [0.1.48]

### English

- Fixed maximized windows and apps opening at full-screen size under the
  bar and desktop frame: the hidden notification-area host now forwards
  AppBar shared memory into Explorer's process and returns its layout
  reply, so screen-edge reservations take effect properly.

### Español

- Corregido el problema por el que las ventanas y aplicaciones
  maximizadas se abrían al tamaño completo de la pantalla debajo de la
  barra y del marco del escritorio: el receptor oculto de iconos de
  bandeja ahora reenvía la memoria compartida de AppBar al proceso de
  Explorer y devuelve su respuesta, haciendo que la reserva de los
  bordes se aplique correctamente.

## [0.1.47]

### English

- Maximized windows fit inside the frame again instead of going under the
  bar and the frame (Brave's tabs were cut at the top): when Windows
  forgets the space reserved for the bar, Norbanner now registers it again
  instead of only asking for it, so it sticks.

### Español

- Las ventanas maximizadas vuelven a quedar dentro del marco en vez de
  meterse bajo la barra y el marco (las pestañas de Brave quedaban cortadas
  arriba): cuando Windows olvida el espacio reservado para la barra,
  Norbanner ahora lo registra de nuevo en vez de solo pedirlo, y se queda.

## [0.1.46]

### English

- Apps in the background apps bubble open like in Windows' tray: Open
  double-clicks the app's tray icon, and the menu has the app's own menu.
  Apps whose window only opens from their icon (such as a sound card's
  control panel) now open.
- Desktop icons and maximized windows no longer end up under the bar:
  when Windows drops the space reserved for it (after waking, a display
  change or another program), Norbanner reserves it again within a few
  seconds and lays the desktop out again.

### Español

- Las apps del globo de segundo plano se abren como en la bandeja de
  Windows: Abrir hace doble clic en el icono de la app, y el menú incluye
  el menú propio de la app. Las apps cuya ventana solo se abre desde su
  icono (como el panel de una tarjeta de sonido) ya se abren.
- Los iconos del escritorio y las ventanas maximizadas ya no quedan debajo
  de la barra: cuando Windows suelta el espacio reservado para ella (al
  despertar, al cambiar de pantalla o por otro programa), Norbanner lo
  vuelve a reservar en pocos segundos y reacomoda el escritorio.

## [0.1.45]

### English

- The dashboard's song in the cover style, as the music widget's: the
  cover fills a wider card with the title over it, a thin progress line
  and the controls. Settings → Panels → Music style switches back to the
  classic round cover.
- A click on a song's cover brings the open window of a Microsoft Store
  player (Spotify) forward instead of opening the app again.
- The front music widget shows the song's progress.
- The lyrics island keeps the Beautiful animation (it fell back to Sweep
  when the configuration loaded).

### Español

- La canción del panel superior con el estilo portada, como el widget de
  música: la carátula llena una tarjeta más ancha con el título encima,
  una línea fina de progreso y los controles. Configuración → Paneles →
  Estilo de la música vuelve a la carátula redonda clásica.
- Un clic en la portada de la canción trae al frente la ventana abierta
  de un reproductor de la Microsoft Store (Spotify) en lugar de abrir la
  app otra vez.
- El widget de música Portada muestra el progreso de la canción.
- La isla de letras conserva la animación Beautiful (volvía a Barrido al
  cargar la configuración).

## [0.1.44]

### English

- Wi-Fi panel: a click on the bar's network icon opens it beside the
  icon, with the networks around (signal, saved, open or secured), a
  password field for new ones (handed to Windows, never kept), connect,
  disconnect, forget and the radio's switch.
- Bluetooth panel: a click on the bar's Bluetooth icon shows the paired
  devices (connected first) and searches for new ones nearby; pair,
  remove, and connect or disconnect headphones and speakers.
- Volume mixer: a button under the volume slider opens a bubble with
  each app's volume on its own horizontal slider; a click on an app's
  icon mutes it.
- Each arrangement of screens keeps its own desktop: plugging a monitor
  in or out brings that arrangement's widgets back, and the first time
  they are fitted to the screens, inside them and without covering each
  other. The desktop menu can copy a layout to the other arrangements.
- A click on a song's cover (widgets and dashboard) brings its player
  forward.
- New music styles: Spectrum (bars of the song), Record (the whole disc)
  and Front (the cover fills the card). New notes styles: List, Sticky
  and Terminal.
- Side bubbles near the frame's top or bottom melt into it with a curve.
- The launcher's Settings gear breathes until Settings is first opened.
- A longer README with screenshots of the launcher, dashboard, desktop
  editor, menu and Settings.

### Español

- Panel de Wi-Fi: un clic en el icono de red de la barra lo abre a su
  lado, con las redes cercanas (señal, guardada, abierta o protegida), un
  campo de contraseña para las nuevas (va directa a Windows, no se
  guarda), conectar, desconectar, olvidar y el interruptor del Wi-Fi.
- Panel de Bluetooth: un clic en el icono de Bluetooth de la barra
  muestra los dispositivos vinculados (los conectados primero) y busca
  los nuevos cercanos; vincular, desvincular, y conectar o desconectar
  auriculares y altavoces.
- Mezclador de volumen: un botón bajo el volumen abre una burbuja con el
  volumen de cada app en su propio deslizador horizontal; un clic en el
  icono de una app la silencia.
- Cada configuración de pantallas guarda su propio escritorio: al
  conectar o desconectar un monitor vuelven los widgets de esa
  configuración, y la primera vez se ajustan a las pantallas, dentro de
  ellas y sin taparse. El menú del escritorio puede copiar un diseño a
  las demás configuraciones.
- Un clic en la portada de la canción (widgets y panel) trae al frente
  la app que la reproduce.
- Nuevos estilos de música: Espectro (barras de la canción), Disco (el
  vinilo entero) y Portada (la carátula llena la tarjeta). Nuevos estilos
  de notas: Lista, Pósit y Terminal.
- Las burbujas laterales cerca del borde superior o inferior del marco
  se funden con él en una curva.
- El engranaje de Ajustes del lanzador respira hasta que se abre
  Ajustes por primera vez.
- Un README más completo, con capturas del lanzador, el panel, el editor
  del escritorio, el menú y la configuración.

## [0.1.43]

### English

- Beautiful lyrics, for the lyrics widget and the island: large lines that
  glide on a spring like Apple Music, each word filling with light as it
  is sung, the lines around out of focus, three breathing dots through
  pauses and the cover's colours turning behind; drawn at 60 frames a
  second while a song plays.
- A desktop editor: a click chooses a widget and a glass inspector holds
  its style, colour (the theme's or twelve of your own), background, 3D
  tilt (shown live), font, parts, original size and removal.
- Liquid glass, a new background for every widget.
- Widgets on the bare wallpaper pick light or dark text to read over it,
  in either theme, and covers stay whole in every music style.
- Fonts you install on Windows join the widget fonts, and Faith
  Collapsing by nihilschiz ships with Norbanner.
- The background apps bubble shows only the icons, with a right-click
  menu to open, show in folder or close an app.
- Dragging icons lights the cells around the pointer brighter and
  farther, and the dragged icons look picked up.

### Español

- Letras Beautiful, para el widget de letra y la isla: líneas grandes que
  se deslizan con resorte como en Apple Music, cada palabra llenándose de
  luz al cantarla, las líneas de alrededor desenfocadas, tres puntos que
  respiran en las pausas y los colores de la carátula girando detrás; a
  60 imágenes por segundo mientras suena una canción.
- Un editor del escritorio: un clic elige un widget y un inspector de
  vidrio reúne su estilo, color (los del tema o doce propios), fondo,
  inclinación 3D (vista en vivo), fuente, partes, tamaño original y
  quitarlo.
- Vidrio líquido, un fondo nuevo para todos los widgets.
- Los widgets sobre el fondo de pantalla eligen texto claro u oscuro
  para leerse sobre él, en cualquier tema, y las carátulas se ven
  completas en todos los estilos de música.
- Las fuentes que instales en Windows se suman a las de los widgets, y
  Faith Collapsing de nihilschiz viene con Norbanner.
- La burbuja de apps en segundo plano muestra solo los iconos, con un
  menú de clic derecho para abrir, mostrar en la carpeta o cerrar.
- Al arrastrar iconos, las casillas alrededor del puntero se iluminan
  más y más lejos, y los iconos arrastrados se ven levantados.

## [0.1.42]

### English

- Lyrics come alive: the lyrics widget follows each word's timing with
  Karaoke (colour fills each word as it is sung), Pop, Wave, Neon and
  Typewriter effects, and each new line slides in. Long lines wrap and
  shrink to fit at the bottom instead of being cut.
- Desktop themes in Settings > Panels: Minimal, Neon, Magazine, Zen,
  Retro, Cyber 3D and Studio, each with its own colours, fonts, layout,
  tilt and hover effect, and the user's own, saved from the desktop.
- Music widgets move smoothly (the wave, the turning record, the
  equalizer), take the cover's colours as a soft blurred wash, and show
  the whole square cover, sharper.
- Each widget style has its own size, taken when it is chosen, and a
  minimum, so nothing looks cramped.
- Icons react to the pointer (lift, glow, a glass tile or nothing), and
  while they are dragged the cells around the pointer light up in a
  ripple, the one they will land in glowing.
- Clock and lyrics can use other fonts; folders take the theme's colours.

### Español

- La letra cobra vida: el widget de letra sigue el tiempo de cada
  palabra con los efectos Karaoke (el color llena cada palabra al
  cantarla), Pop, Ola, Neón y Máquina de escribir, y cada línea nueva
  entra deslizándose. Las líneas largas se ajustan y achican para caber
  abajo en vez de cortarse.
- Temas del escritorio en Ajustes > Paneles: Minimalista, Neón, Revista,
  Zen, Retro, Cyber 3D y Estudio, cada uno con sus colores, fuentes,
  distribución, inclinación y efecto, y los propios, guardados desde el
  escritorio.
- Los widgets de música se mueven con fluidez (la onda, el vinilo que
  gira, el ecualizador), toman los colores de la carátula como un velo
  difuminado y muestran la carátula cuadrada completa y más nítida.
- Cada estilo de widget tiene su propio tamaño, que toma al elegirlo, y
  un mínimo, para que nada se vea apretado.
- Los iconos reaccionan al pasar el ratón (elevar, brillo, tarjeta de
  vidrio o nada) y, al arrastrarlos, las casillas alrededor del puntero se
  iluminan en onda y la de destino brilla.
- El reloj y la letra pueden usar otras fuentes; las carpetas toman los
  colores del tema.

## [0.1.41]

### English

- Norbanner now has its own desktop, in place of Windows': it shows the
  wallpaper, the Desktop folder's files and shortcuts (placed at first
  where Windows had them) and widgets. It draws nothing while windows
  cover the screen. It can be turned off in Settings > Panels > Desktop.
- Widgets: clocks (digital, analog, stacked), music in five styles
  (Glass, Wave, Vinyl, Poster, Pill) with shuffle and repeat, synced
  lyrics, calendar, notes, system load and Claude Code's tokens (read
  from its local logs). Drag them anywhere; they never overlap, icons
  stay out from under them, and each one picks its style, the parts it
  shows, its colour, background and a 3D tilt from its menu. Edit mode
  adds them from a toolbar.
- Desktop icons: select several with a rectangle or Ctrl+click and move
  them together; sort them by name or type; or group them in boxes by
  category (guessed from what each item is, Steam and Epic games
  included), which can be moved, folded and given more columns.
- Right-click menus are drawn by Norbanner (rounded, in the theme's
  colours, with icons and submenus) and include Windows' own commands
  for files and the desktop: Open with, Send to, New, Paste...
- Some icons no longer show a white frame.

### Español

- Norbanner tiene ahora su propio escritorio en lugar del de Windows:
  muestra el fondo, los archivos y accesos directos de la carpeta
  Escritorio (al principio donde Windows los tenía) y widgets. No dibuja
  nada mientras las ventanas tapan la pantalla. Se puede desactivar en
  Ajustes > Paneles > Escritorio.
- Widgets: relojes (digital, analógico, apilado), música en cinco estilos
  (Cristal, Onda, Vinilo, Póster, Cápsula) con aleatorio y repetir, letra
  sincronizada, calendario, notas, uso del sistema y los tokens de Claude
  Code (leídos de sus registros locales). Se arrastran a cualquier lugar,
  nunca se encima uno sobre otro, los iconos no quedan debajo, y cada uno
  elige desde su menú estilo, partes que muestra, color, fondo e
  inclinación 3D. El modo edición los añade desde una barra.
- Iconos del escritorio: selección múltiple con un rectángulo o
  Ctrl+clic y moverlos juntos; ordenar por nombre o tipo; o agruparlos en
  cajas por categoría (deducida de qué es cada uno, juegos de Steam y Epic
  incluidos), que se pueden mover, contraer y ensanchar.
- Los menús de clic derecho los dibuja Norbanner (redondeados, con los
  colores del tema, iconos y submenús) e incluyen las opciones de Windows
  para archivos y el escritorio: Abrir con, Enviar a, Nuevo, Pegar...
- Algunos iconos ya no muestran un marco blanco.

## [0.1.40]

### English

- Apps can be pinned to the bar: right-click an app in the bar or the
  launcher and choose "Pin to bar" or "Unpin from bar". The bar starts
  with Windows' taskbar pins and keeps its own list from the first change.
- The same menu opens a new window of an open app or closes its windows.

### Español

- Las apps se pueden fijar en la barra: clic derecho sobre una app de la
  barra o del lanzador y elige "Fijar en la barra" o "Desfijar de la
  barra". La barra empieza con los fijados de la barra de Windows y lleva
  su propia lista desde el primer cambio.
- El mismo menú abre una ventana nueva de una app abierta o cierra sus
  ventanas.

## [0.1.39]

### English

- Windows' brightness indicator no longer flickers over the shell either:
  instead of hiding it once it shows, Norbanner makes it fully
  transparent, so it no longer appears at all, for brightness or volume.
  It comes back as usual when Norbanner's sliders are off or Norbanner
  closes.

### Español

- El indicador de brillo de Windows tampoco parpadea ya sobre el shell: en
  lugar de ocultarlo cuando aparece, Norbanner lo vuelve totalmente
  transparente, así que ya no aparece en absoluto, ni con el brillo ni
  con el volumen. Vuelve a verse como siempre cuando los controles de
  Norbanner están desactivados o Norbanner se cierra.

## [0.1.38]

### English

- Windows' volume indicator no longer flickers with keyboards whose media
  keys Windows receives through a driver or its HID service (most
  multimedia keyboards): 0.1.37 only took keys typed directly.

### Español

- El indicador de volumen de Windows ya no parpadea con teclados cuyas
  teclas multimedia llegan a Windows a través de un controlador o de su
  servicio HID (la mayoría de teclados multimedia): la 0.1.37 solo
  tomaba las teclas pulsadas directamente.

## [0.1.37]

### English

- Windows' volume indicator no longer flickers over the shell: while
  Norbanner's sliders are on, the volume keys go straight to the shell,
  which changes the volume itself, so Windows has nothing to show. The
  keys move by the step set in Settings (5 % unless changed).
- Quick presses or a held volume key no longer skip steps, and changing
  the volume unmutes, as Windows' keys do.
- Releases are published as soon as they are built, so the in-app update
  and the download link get them right away.

### Español

- El indicador de volumen de Windows ya no parpadea sobre el shell:
  mientras los controles de Norbanner están activos, las teclas de volumen
  van directo al shell, que cambia el volumen él mismo, y Windows no tiene
  nada que mostrar. Las teclas avanzan el paso elegido en Configuración
  (5 % si no se cambia).
- Las pulsaciones rápidas o una tecla de volumen sostenida ya no se saltan
  pasos, y cambiar el volumen quita el silencio, como las teclas de
  Windows.
- Las versiones se publican en cuanto se compilan, así que la
  actualización desde la app y el enlace de descarga las reciben de
  inmediato.

## [0.1.36]

### English

- A bubble tells you when a newer Norbanner is out: once a day, while you
  are away, Settings looks for one in the background. The bubble at the
  bar's lower end shows the version; Install opens Settings to install it,
  and ✕ keeps that version quiet. With automatic updates on, it installs
  by itself as before. The shell itself still never touches the network.

### Español

- Un globo avisa cuando sale una versión nueva de Norbanner: una vez al
  día, mientras no estás, Configuración la busca en segundo plano. El globo
  en el extremo inferior de la barra muestra la versión; Instalar abre
  Configuración para instalarla, y ✕ deja de avisar de esa versión. Con
  las actualizaciones automáticas activadas, se instala sola como antes.
  El shell sigue sin conectarse a la red.

## [0.1.35]

### English

- Windows' own volume and brightness indicator no longer pops up over the
  shell: while Norbanner's sliders are on, they show the level instead,
  brightness keys included.
- The lyrics and the song's progress no longer jump when pausing or
  resuming Spotify (and other players that report their position only on
  a seek, play or pause).
- Lyrics prefer the version timed on the very recording that plays: one as
  long as the song wins over versions a few seconds off, which may have a
  different intro.
- Dark themes outline the frame and the drawers with a thin line, so they
  stand out from dark windows and wallpapers.
- With several screens, each one's brightness is read again correctly.

### Español

- El indicador de volumen y brillo de Windows ya no aparece sobre el shell:
  mientras los controles de Norbanner están activos, ellos muestran el
  nivel, también con las teclas de brillo.
- La letra y el progreso de la canción ya no saltan al pausar o reanudar
  Spotify (y otros reproductores que solo informan su posición al saltar,
  reproducir o pausar).
- La letra prefiere la versión sincronizada con la grabación que suena: una
  que dura lo mismo que la canción gana a versiones unos segundos más
  largas o cortas, que pueden tener otra introducción.
- Los temas oscuros dibujan una línea fina en el borde del marco y los
  cajones, para que se distingan de ventanas y fondos oscuros.
- Con varias pantallas, el brillo de cada una se vuelve a leer bien.

## [0.1.34]

### English

- Popular songs get their lyrics: the lyrics service answers a search with
  every version of the song, often over 512 KB, and answers that large were
  rejected as failures. They are accepted now.
- The word sweep keeps pace with slow lines: a line is spread over most of
  the time until the next one instead of an assumed reading speed, which
  ran ahead of the voice.

### Español

- Las canciones populares ya tienen letra: el servicio de letras responde a
  una búsqueda con todas las versiones de la canción, a menudo más de
  512 KB, y las respuestas tan grandes se descartaban como fallos. Ahora se
  aceptan.
- El barrido de palabras sigue el ritmo de los versos lentos: el verso se
  reparte en casi todo el tiempo hasta el siguiente en lugar de una
  velocidad de lectura supuesta, que se adelantaba a la voz.

## [0.1.33]

### English

- Songs no longer stay without lyrics after a network hiccup: a lookup that
  could not reach the service is tried again every few seconds while the
  song plays, instead of counting as "no lyrics" for the whole session.
- The volume and brightness sliders on the right now include brightness
  for a laptop's built-in screen (external monitors keep using DDC/CI).
- The tray button in the bar opens the background apps bubble instead of
  Windows' tray, and the bubble's arrow to Windows' tray is gone.

### Español

- Las canciones ya no se quedan sin letra después de un fallo de red: una
  búsqueda que no pudo llegar al servicio se reintenta cada pocos segundos
  mientras suena la canción, en lugar de contar como "sin letra" toda la
  sesión.
- Los deslizadores de volumen y brillo de la derecha incluyen ahora el
  brillo de la pantalla integrada de los portátiles (los monitores externos
  siguen usando DDC/CI).
- El botón de la bandeja de la barra abre la burbuja de apps en segundo
  plano en lugar de la bandeja de Windows, y se quitó la flecha de la
  burbuja que llevaba a la bandeja de Windows.

## [0.1.32]

### English

- The lyrics island finds lyrics for more songs. Music video titles such as
  "Song (Official Video)" or "Artist - Song", and guest lists in the
  artist, are cleaned before the search, and a general search follows when
  the first finds nothing.
- Songs whose length differs from every version the service has (a video
  with a longer intro, a radio edit) now use the closest version up to
  20 seconds away instead of showing no lyrics; scrolling over the island
  corrects the timing if needed.

### Español

- La isla de letras encuentra la letra de más canciones. Los títulos de
  videoclips como «Canción (Official Video)» o «Artista - Canción», y las
  listas de invitados en el artista, se limpian antes de buscar, y si la
  primera búsqueda no encuentra nada se hace una búsqueda general.
- Las canciones cuya duración no coincide con ninguna versión del servicio
  (un videoclip con una intro más larga, una versión de radio) usan ahora
  la versión más cercana hasta 20 segundos de diferencia en lugar de no
  mostrar letra; girar la rueda sobre la isla corrige el tiempo si hace
  falta.

## [0.1.31]

### English

- The lyrics sweep no longer runs ahead of the voice: it moves through each
  word at the song's own position, from its start to the next word's,
  instead of filling it as soon as it starts. Lines appear 80 ms early
  instead of 200 ms.
- Apps in the tray bubble can be closed: hover one and press its ✕. The
  app is asked to close first; if it is still running three seconds later
  (tray apps often only hide), it is ended.

### Español

- El barrido de la letra ya no se adelanta a la voz: avanza dentro de cada
  palabra según la posición real de la canción, desde que empieza hasta que
  empieza la siguiente, en lugar de rellenarla en cuanto empieza. Los versos
  aparecen 80 ms antes en lugar de 200 ms.
- Las apps de la burbuja de la bandeja se pueden cerrar: pasa el puntero por
  una y pulsa su ✕. Primero se le pide que se cierre; si a los tres segundos
  sigue en marcha (las apps de la bandeja a menudo solo se esconden), se
  finaliza.

## [0.1.30]

### English

- The dashboard's size can be set in Settings → Panels (70–150 %).
- Lyrics stay in time after a song change: the lookup waits until the
  player reports the song's length, so another recording's timings are no
  longer taken and kept.
- Four lyrics animations, in Settings → Panels: sweep (word by word fill),
  word (the word being sung lights up), line (whole lines slide) and fade.
  The lyrics island can also be switched on or off there.
- Hovering the tray button opens a bubble with the apps running in the
  background. A click brings the app forward or opens it again; the last
  button opens Windows' tray, where each icon's own menu is.

### Español

- El tamaño del panel superior se ajusta en Configuración → Paneles
  (70–150 %).
- La letra sigue a tiempo después de cambiar de canción: la búsqueda espera
  a que el reproductor informe de la duración, así que ya no se toman ni se
  guardan los tiempos de otra grabación.
- Cuatro animaciones para la letra, en Configuración → Paneles: barrido
  (relleno palabra por palabra), palabra (se ilumina la que se canta), verso
  (versos enteros que suben) y fundido. Allí también se activa o desactiva
  la isla de letras.
- Al pasar el puntero por el botón de la bandeja se abre una burbuja con las
  apps en segundo plano. Un clic trae la app al frente o la vuelve a abrir;
  el último botón abre la bandeja de Windows, donde está el menú de cada
  icono.

## [0.1.29]

### English

- The windows panel shows a picture of each window beside its title,
  taken when the panel opens (minimized windows show the app's icon).
- Closing a window from the panel takes it off the list, and the panel
  closes with the app's last window instead of staying until the pointer
  leaves.
- The lyrics island shows only on the bare desktop: it tucks away while an
  app is in front and comes back with the desktop.
- The island shows the song's title and artist, small, beside a wave that
  moves while the song plays.

### Español

- El panel de ventanas muestra una imagen de cada ventana junto a su
  título, tomada al abrirse el panel (las ventanas minimizadas muestran el
  icono de la app).
- Cerrar una ventana desde el panel la quita de la lista, y el panel se
  cierra con la última ventana de la app en lugar de quedarse hasta que el
  puntero sale.
- La isla de letras solo aparece en el escritorio: se recoge mientras hay
  una app al frente y vuelve con el escritorio.
- La isla muestra el título y el artista de la canción, en pequeño, junto a
  una onda que se mueve mientras suena.

## [0.1.28]

### English

- The lyrics island keeps time with the song. Lyric services hold several
  volunteer timings of the same recording that can disagree by seconds;
  Norbanner now takes the one most of them agree on, using the song's
  album to break ties.
- A sweep of colour fills the line word by word as it is sung.
- Scrolling over the island moves the lyrics earlier or later by a quarter
  second, remembered for that song until the shell restarts.

### Español

- La isla de letras va al ritmo de la canción. Los servicios de letras
  guardan varias sincronizaciones de la misma grabación hechas por
  voluntarios que pueden diferir en segundos; Norbanner toma ahora aquella
  en la que más coinciden, y usa el álbum de la canción para desempatar.
- Un barrido de color rellena el verso palabra por palabra a medida que se
  canta.
- Girar la rueda del ratón sobre la isla adelanta o atrasa la letra un
  cuarto de segundo, y se recuerda para esa canción hasta reiniciar la
  shell.

## [0.1.27]

### English

- Lyrics island: a small island at the top shows the line of the playing
  song as it is sung, with a short slide between lines. Turn it on or off
  with the note button in the dashboard's media card; bringing the pointer
  to the top still opens the full dashboard over it. Off by default: when
  on, the song's title, artist and length are sent to lrclib.net to find
  its synced lyrics. Songs without synced lyrics show no island.
- `norbanner shell lyrics toggle` switches it from scripts.

### Español

- Isla de letras: una isla pequeña arriba muestra el verso de la canción que
  suena a medida que se canta, con un deslizamiento corto entre versos. Se
  activa o desactiva con el botón de la nota en la tarjeta de música del
  panel; al llevar el puntero arriba se sigue abriendo el panel completo
  encima. Apagada por defecto: al activarla, el título, el artista y la
  duración de la canción se envían a lrclib.net para buscar su letra
  sincronizada. Las canciones sin letra sincronizada no muestran la isla.
- `norbanner shell lyrics toggle` la activa o desactiva desde scripts.

## [0.1.26]

### English

- Settings reads well in light mode: titles and labels are dark, the
  Norbanner logo sits on a dark tile, and the selected options stand out.
  The scrollbar and dropdowns follow the light scheme too.

### Español

- Configuración se lee bien en modo claro: los títulos y textos salen
  oscuros, el logo de Norbanner va sobre una placa oscura y las opciones
  seleccionadas se distinguen. La barra de desplazamiento y los
  desplegables también siguen el tema claro.

## [0.1.25]

### English

- On the bare desktop, with no app in front, the bar shows "Norbanner"
  instead of an empty space.

### Español

- En el escritorio, sin ninguna app al frente, la barra muestra "Norbanner"
  en lugar de un espacio vacío.

## [0.1.24]

### English

First public release of Norbanner.

- A Caelestia-style desktop shell for Windows. A frame surrounds every screen
  with a vertical bar on the left; drawers melt out of the frame: a dashboard
  at the top (clock, calendar, resources, media), a launcher at the bottom
  (apps, `>` commands, calculator, wallpapers, colour variants), the session
  menu and volume and brightness sliders on the right. Maximized windows stay
  inside the frame.
- The whole shell is coloured with Material You from the wallpaper. Changing
  the wallpaper in any way (Windows Settings, a slideshow, Spotlight, another
  app, Norbanner) recolours the shell to match, without a flash of the
  default colours.
- Virtual desktops appear as workspaces in the bar, with the apps open on
  each one; the window list beside an app has a close button on each row.
  Tapping the Windows key on its own opens the launcher.
- `shell.json` configuration with live reload, and `norbanner shell …`
  commands for scripts.
- Settings app with wallpaper and style, bar, panels, appearance and general
  pages, in the shell's own colours, in eight languages. It picks the bar
  logo with Windows' file dialog (with a preview) and sets how many apps each
  workspace shows.
- Wallpaper gallery with six wallpapers, and "From my PC" to set any image on
  the computer as the wallpaper.
- Updates come from github.com/NobodyNot543/Norbanner, signed with
  Norbanner's own key.

### Español

Primera versión pública de Norbanner.

- Una shell de escritorio estilo Caelestia para Windows. Un marco rodea cada
  pantalla con una barra vertical a la izquierda; los paneles se funden hacia
  fuera del marco: un panel arriba (reloj, calendario, recursos, multimedia),
  un lanzador abajo (apps, comandos con `>`, calculadora, fondos, variantes de
  color), el menú de sesión y los deslizadores de volumen y brillo a la
  derecha. Las ventanas maximizadas quedan dentro del marco.
- Toda la shell toma sus colores del fondo con Material You. Cambiar el fondo
  de cualquier forma (Configuración de Windows, una presentación, Spotlight,
  otra app, Norbanner) vuelve a colorear la shell para que combine, sin pasar
  por los colores por defecto.
- Los escritorios virtuales aparecen como espacios de trabajo en la barra,
  con las apps abiertas en cada uno; la lista de ventanas junto a una app
  tiene un botón para cerrar cada ventana. Tocar la tecla Windows sola abre
  el lanzador.
- Configuración `shell.json` que se aplica al momento, y comandos
  `norbanner shell …` para scripts.
- App de Configuración con páginas de fondo y estilo, barra, paneles,
  apariencia y general, con los colores de la shell, en ocho idiomas. Elige
  el logo de la barra con el diálogo de Windows (con vista previa) y decide
  cuántas apps se ven por escritorio.
- Galería con seis fondos, y "Desde mi PC" para poner como fondo cualquier
  imagen del equipo.
- Las actualizaciones llegan desde github.com/NobodyNot543/Norbanner,
  firmadas con la clave propia de Norbanner.
