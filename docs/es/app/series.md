# Series

[English](../../app/series.md)

Una serie es un servidor de Minecraft que organiza un streamer con Decatron. En **Series** ves las que hay, pides
entrar y sigues tu solicitud. El streamer decide quién juega.

## Qué necesitas
- Tu cuenta de Decatron conectada, para que el streamer sepa quién pide entrar.
- Tu cuenta de Minecraft: Java Edition en uso ([cuentas](cuentas.md)).

Si conectaste Decatron antes de que existieran las series, el launcher te pide entrar otra vez para aceptar el permiso
nuevo. No es un error.

## Pedir entrar
1. En **Series**, elige una de **Abiertas a todos** o escribe el código que te dio el streamer. También sirve un enlace
   que termine en el código.
2. Mira quién puede entrar, la versión, las fechas y las reglas, y pulsa **Pedir entrar**.
3. Comprueba con qué cuenta de Minecraft vas a jugar, acepta las reglas y responde la pregunta, si las hay.
4. Pulsa **Enviar solicitud**.

En cada serie se entra con una sola cuenta de Minecraft por cuenta de Decatron.

## Qué significa cada estado

| Estado | Qué pasa |
|--------|----------|
| En revisión | El streamer todavía no respondió. Puedes cerrar el launcher: la solicitud queda guardada. |
| Aceptado | Estás dentro. Cuando el streamer tenga listo el servidor, podrás jugar. |
| No aceptado | El streamer dijo que no. Solo él puede cambiarlo. |
| Fuera de la serie | Estabas dentro y el streamer te sacó. |
| Terminada | La serie acabó y ya no se entra a su servidor. |

**Retirar solicitud** y **Salir de la serie** dejan tu lugar libre. Después puedes volver a pedir entrar.

## Jugar
1. Cuando te acepten, abre la serie y pulsa **Preparar para jugar**. El launcher crea una instancia aparte, con el
   modpack y la versión de la serie. Tus otras instancias no se tocan.
2. Pulsa **Jugar**: se abre Minecraft y entra directo al servidor. Desde la instancia funciona igual.

Hay que jugar con la misma cuenta de Minecraft con la que pediste entrar. 

La dirección del servidor no se muestra. Si el streamer instaló la puerta del servidor, solo se entra con **Jugar**: ni
copiando la dirección en Multijugador ni desde otro launcher. Mientras el juego siga abierto puedes salir y volver a
conectarte; deja también abierto el launcher. Al cerrar el juego, para volver a entrar hay que pulsar **Jugar** otra vez.

**Si la serie cambia** de versión o de modpack, hay que actualizar antes de jugar: el botón **Actualizar** aparece en la
serie. Tus ajustes, shaders y paquetes de recursos se quedan. Si pasa a usar otro modpack, se crea una instancia nueva y
la anterior queda como una instancia más.

### Si el modpack trae archivos del streamer
Casi todos los mods se bajan de Modrinth. Un streamer también puede subir los suyos: antes de instalarlos, el launcher te
enseña la lista y te pregunta. Un mod es un programa que se ejecuta en tu equipo y nadie revisó esos, así que acepta solo si
confías en el streamer. Si cancelas, no se instala nada. Si más adelante cambia alguno, te pregunta otra vez.

Cuando el streamer publica un cambio, verás qué cambió junto al botón **Actualizar**.

## La instancia de la serie
- La versión, el loader y los mods los decide el streamer: el launcher no deja cambiarlos ahí.
- Puedes agregar [paquetes de recursos y shaders](paquetes.md). Los shaders necesitan que el modpack traiga Iris u Oculus.
- Si la quieres a tu manera, duplícala: la copia ya no es de la serie.
- Si la serie termina o ya no estás dentro, la instancia se queda en tu equipo, pero no entra al servidor. Bórrala
  cuando quieras.

Si **Jugar** abre Minecraft sin entrar al servidor, el launcher te dice por qué: falta la dirección, la serie terminó,
hay que entrar otra vez con Decatron o Decatron no respondió.

## El aspecto de la serie
Cada streamer le da a su serie su propio aspecto: logo, color, banner, fondo y redes. Lo ves en la serie y también en
**Inicio** cuando tienes elegida su instancia, con el botón **Jugar** en su color. Los botones de las redes se abren en tu
navegador. Al elegir otra instancia, el launcher vuelve a verse como siempre.

Si el streamer eligió un color difícil de leer, el launcher lo aclara u oscurece. Sin conexión se ven el nombre, el color y las
redes, pero no las imágenes. No es un error.

## El aspecto dentro de Minecraft
El streamer también puede diseñar cómo se ve Minecraft en su serie: la carga, la entrada, el menú, la pausa y la pantalla
que sale al desconectarse. Lo ves al pulsar **Jugar**; no tienes que instalar nada a mano.

- Funciona en series con Fabric o sin mods (26.4.1, 1.21.1 y 1.20.1), NeoForge (26.4.1 y 1.21.1) y Forge (1.20.1). En las demás, Minecraft se ve como siempre.
- Con Forge y NeoForge, al abrir sale primero su propia pantalla de carga y después la de la serie.
- En una serie sin mods, el launcher agrega Fabric a la instancia, solo y una vez: al prepararla o al pulsar **Jugar**. Tus
  mundos y ajustes se quedan. Si no se puede, Minecraft se abre sin el aspecto y se intenta la próxima vez.
- Solo cambia la instancia de la serie. Los botones del juego siguen ahí: los que el streamer no puso están en **Más**.
- El diseño se actualiza solo al jugar. Sin conexión se usa el último que bajaste.
- Puede mostrar datos en vivo: si el servidor está encendido y cuántos juegan, la última noticia, las reglas, las redes y el
  próximo evento, en tu hora. El launcher los renueva cada minuto con Minecraft abierto. Sin conexión se ve lo último que bajaste, sin el estado del servidor.
- Puede tener una canción, en lugar de la música del menú de Minecraft. Empieza cuando el juego termina de cargar y baja sola
  al entrar al mundo. Para apagarla, pulsa **Música** en el menú: el launcher lo recuerda en esa serie. El volumen se ajusta
  con **Música** en las opciones de sonido de Minecraft. Si haces directos, pregunta al streamer si la canción tiene derechos.

Si Minecraft se cierra con un error al poco de abrir, la próxima vez se abre sin el aspecto de la serie y el launcher te lo
dice.

## Probar un borrador (para el streamer)
Si subiste tu propio modpack en el panel de Decatron, puedes abrirlo antes de publicarlo:

1. Abre tu serie con la misma cuenta de Decatron. Arriba sale **Tu borrador**, que solo ves tú.
2. Pulsa **Probar borrador**. Se instala en una instancia aparte; la de la serie no se toca.
3. Pulsa **Jugar** y deja Minecraft unos 30 segundos en el menú. El panel lo marca como probado.

El borrador no entra al servidor de la serie. Que llegue al menú indica que los mods cargan juntos, pero no garantiza que todo
funcione dentro del mundo ni en todos los equipos. Cuando ya no la necesites, borra esa instancia desde **Instancias**.

## Calendario
Si el streamer puso eventos, en la ficha sale **Próximo evento** con su día, su hora y cuánto falta, y debajo los siguientes.
El próximo también sale en **Inicio** cuando la instancia de la serie es la elegida.

- La hora es la de tu equipo. Si no coincide con la que dijo el streamer, es porque están en países distintos.
- **Cambió de hora**: esa fecha se movió. **Cancelado**: ese día no hay evento; los demás siguen igual.
- Se pone al día cada cinco minutos con el launcher abierto. Sin conexión se ve lo último que bajaste.

Si no ves esta parte, el streamer no agregó eventos o ya terminaron. No es un error.

### Avisos antes de un evento
Si el streamer los encendió y te aceptó en la serie, el launcher te avisa 10, 30 o 60 minutos antes, según lo que haya elegido.

- El aviso sale arriba, en cualquier pantalla del launcher, y se va solo cuando empieza el evento. Si el launcher está
  minimizado o detrás de otra ventana, también sale como aviso de Windows o de Linux.
- El launcher tiene que estar abierto. Si lo cierras, no avisa.
- Para no recibir los de una serie, desmarca **Avisarme 30 minutos antes de cada evento** (o los que toquen) en su calendario. Para no recibir ninguno,
  apágalos en **Ajustes** → **Avisos de las series**.
- Si solo lo ves dentro del launcher, tu sistema tiene apagados los avisos o está en modo «No molestar». No es un error.

## Noticias y patrocinadores
En la ficha de la serie, el streamer puede publicar noticias. La que fijó sale primero, con la marca **Fijada**; las demás, de
la más nueva a la más vieja. Si hay más de tres, pulsa **Ver las noticias** para leerlas todas.

Al final de la ficha pueden salir los patrocinadores de la serie. Los que tienen página se abren en tu navegador. Los elige el
streamer, y solo se muestran en el launcher: nunca dentro de Minecraft.

Si no ves estas partes, el streamer no agregó ninguna. No es un error.

## Qué se envía
- A Decatron: tu nombre e identificador de Minecraft, tu respuesta y si aceptaste las reglas.
- A Mojang: una comprobación de que la cuenta es tuya, la misma que se hace al entrar a cualquier servidor.
- Tu sesión de Microsoft no se envía a Decatron.
- El streamer y su equipo ven tu nombre de Decatron, tu nombre de Minecraft y tu respuesta.

## Si algo falla

Si al entrar el servidor dice que se entra con «Jugar» y acabas de pulsarlo, espera unos segundos y vuelve a conectarte. No
es un error.

| Aviso | Qué hacer |
|-------|-----------|
| No cumples el requisito | Se revisa con las cuentas de Twitch y Kick vinculadas en Decatron. Comprueba que sean las que usas en ese canal. |
| No encontramos esa serie | Revisa el código con el streamer. |
| Esa cuenta de Minecraft ya pidió entrar | Otra cuenta de Decatron la usó en esa serie. Entra con esa, o usa otra cuenta de Minecraft. |
| Tu cuenta no permite jugar en línea | Revisa la privacidad de tu cuenta de Xbox. Si es de un menor, tiene que permitirlo un adulto de la familia. |
| Mojang no responde | Inténtalo en unos minutos. |
