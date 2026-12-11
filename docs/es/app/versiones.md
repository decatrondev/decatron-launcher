# Versiones y Java

[English](../../app/versions.md)

Una **versión** es Minecraft tal como lo publica Mojang (por ejemplo 1.21.4 o 26.3). Instalarla deja en tu
equipo todo lo que necesita: el juego, sus bibliotecas, sus sonidos e idiomas y la configuración de registros.

## Instalar una versión
1. Abre **Instancias → Versiones**.
2. Elige el tipo: **Oficiales**, **Previas** (versiones de prueba de Mojang, pueden tener errores) o **Antiguas**
   (beta y alfa). La búsqueda por número incluye todos los tipos.
3. Pulsa **Instalar**.
4. Si la versión necesita un Java que todavía no tienes, el launcher te pregunta antes:
   - **Instalar Java y el juego**: baja los dos a la vez.
   - **Solo el juego**: baja solo el juego; te lo vuelve a preguntar la próxima vez que instales o repares esa versión.
5. El avance se ve a la derecha, en **Descargas**. Puedes cancelar en cualquier momento; lo ya bajado se conserva.

## Reparar y quitar
- **Reparar** revisa la huella de cada archivo de la versión y vuelve a bajar solo los que faltan o están dañados.
- **Quitar** borra el juego de esa versión. Las bibliotecas, los sonidos y Java se quedan, porque los comparten
  otras versiones.

## Java
Cada versión pide un Java distinto (por ejemplo, Java 8 para 1.16.5 y anteriores, Java 21 para 1.21.4 y Java 25
para 26.3). En **Ajustes → Java**:
- **Automático** (por defecto): se usa el Java que pide cada versión. Se baja de los servidores de Mojang, el
  mismo que usa el launcher oficial, y se pregunta antes de instalarlo.
- **Elegir uno**: eliges un programa de Java de tu equipo (`java`, o `javaw.exe` en Windows). El launcher
  comprueba que funciona y te avisa al instalar una versión si pide otro Java.

En equipos para los que Mojang no publica Java (por ejemplo, Linux en ARM) el modo automático no puede
instalarlo: la app lo explica y hay que elegir uno a mano.

## Seguridad
- El juego y Java se bajan **siempre de los servidores oficiales de Mojang**; el launcher no los redistribuye.
- Cada archivo se comprueba con su huella (SHA-1) publicada por Mojang. Si llega distinto, se rechaza y se
  vuelve a pedir (hasta 3 veces); si sigue mal, la instalación se detiene y la versión no queda como instalada.
- Antes de empezar se comprueba que haya espacio en el disco.

## Sin conexión
Sin internet se muestra la última lista de versiones guardada (con un aviso) o, si no hay ninguna, solo las
versiones instaladas. Para instalar algo nuevo hace falta conexión.

## Carpeta de datos
**Ajustes → Carpeta de datos** muestra dónde se guarda todo y permite cambiarla o abrirla. Al cambiarla, lo ya
descargado se queda en la carpeta anterior. Dentro se usa el mismo orden de carpetas que Minecraft:
`versions/`, `libraries/`, `assets/` y `runtime/` (Java).

## Presencia en Discord
Con Discord abierto en el mismo equipo, tu perfil muestra «En el launcher» (o «Jugando», con el tiempo), la instancia (nombre, versión de Minecraft y loader) y un botón para descargarlo.
Se apaga en **Ajustes → Presencia en Discord**. Si Discord no está abierto, el launcher espera y reintenta solo.

## Jugar
Para abrir el juego hacen falta una cuenta de Microsoft ([cuentas](cuentas.md)) y una instancia con esa versión
([instancias](instancias.md)). Cómo se juega: [jugar](jugar.md).
