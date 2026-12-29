# Jugar

[English](../../app/playing.md)

## Abrir el juego
1. Agrega tu cuenta de Microsoft en **Cuentas** ([cuentas](cuentas.md)).
2. Elige una instancia en **Instancias** ([instancias](instancias.md)).
3. Pulsa **JUGAR** en el panel de la derecha, o **Jugar** en la instancia.

Antes de abrir, el launcher revisa los archivos del juego, Java y tu cuenta. Si faltan archivos, los baja; si falta
Java, te pregunta si lo instala. Mientras dice **Preparando…** puedes cancelar.

Para abrir el juego hace falta conexión, porque hay que comprobar la cuenta. Jugar sin conexión todavía no está disponible.

La instancia de una [serie](series.md) entra directo a su servidor.

## Mientras juegas
- El launcher se minimiza y vuelve cuando cierras el juego. Se cambia en **Ajustes → Minimizar al jugar**.
- Puedes abrir **varias instancias a la vez**, pero no la misma dos veces.
- Lo que usa una instancia abierta (su versión, su loader, sus mods) no se puede cambiar ni borrar hasta cerrarla.
- Con Discord abierto, tu perfil muestra la instancia y el tiempo jugando. Se apaga en **Ajustes → Presencia en Discord**.
- Si cierras el launcher, el juego sigue abierto, pero el resto de esa partida no queda en el registro.

## Detener
**Detener** cierra el juego de golpe, después de preguntarte: puedes perder lo que no se haya guardado. Si el juego
responde, es mejor salir desde su menú.

## Si el juego se cierra por un error
La app avisa y ofrece **Ver el registro**. Si usas mods, prueba a apagar los últimos que agregaste.

| Aviso | Qué hacer |
|-------|-----------|
| Faltan archivos del juego | El launcher los baja de nuevo. Cuando termine, pulsa **JUGAR**. |
| Falta Java | Instálalo con el botón que aparece y pulsa **JUGAR**. |
| El Java elegido no funciona, o es muy viejo | Elige otro o vuelve a **Automático**, en la instancia o en **Ajustes**. |
| No se pudo abrir el juego | Repara la versión en **Instancias → Versiones**. |

## El registro del juego
**Registro del juego**, en la instancia, muestra lo último que escribió el juego. Se guarda en
`instances/<instancia>/game.log`, solo en tu equipo: se reemplaza en cada partida y ocupa hasta 20 MB.

El permiso de tu sesión se tapa antes de guardarlo. Aun así, revísalo antes de compartirlo: puede tener tu nombre de
jugador y rutas de tu equipo. El juego también escribe sus propios registros en `minecraft/logs`, y en esos el launcher
no tapa nada.
