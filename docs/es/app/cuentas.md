# Cuentas

[English](../../app/accounts.md)

Para jugar hace falta una **cuenta de Microsoft** con **Minecraft: Java Edition** comprado. Se agrega una vez y el
launcher la recuerda.

## Agregar una cuenta
1. Abre **Cuentas → Mis cuentas** y pulsa **Agregar cuenta**.
2. Pulsa **Entrar con el navegador**: se abre la página de Microsoft. Entra con la cuenta que usas para Minecraft.
   Tienes 10 minutos.
3. Vuelve al launcher: tu nombre de jugador aparece en la lista y en el panel de la derecha, y la cuenta queda en uso.

Si el navegador no sirve, pulsa **Usar un código**: el launcher muestra un código y una dirección, que puedes abrir
en cualquier navegador (también el de tu teléfono). **No compartas ese código ni escribas uno que te mande otra
persona:** es una estafa conocida para entrar en cuentas ajenas.

## Varias cuentas
Puedes agregar todas las que quieras. Se juega con la que dice **En uso**; para cambiarla, pulsa **Usar** en otra.

## Tu cuenta de Decatron (opcional)
Va aparte de las de Microsoft y no hace falta para jugar. Sirve para pedir entrar a las
[series](series.md) de los streamers. Es una sola: si entras con otra, reemplaza a la anterior.

1. En **Cuentas → Mis cuentas**, baja hasta **Decatron** y pulsa **Entrar con Decatron**.
2. Se abre decatron.net en tu navegador. Entra si te lo pide y acepta. El launcher pide ver tu perfil (nombre y avatar),
   y entrar o salir de series en tu nombre. Tienes 10 minutos.
3. Vuelve al launcher: tu nombre aparece como **Conectada**.

**Salir** borra la sesión de tu equipo y le avisa a Decatron para que deje de valer. Si no hay internet en ese momento,
se borra igual de tu equipo y vence sola a los 30 días.

## Quitar una cuenta
**Quitar** hace que el launcher olvide la sesión en este equipo. Tus instancias y mundos no se tocan. Si además quieres
retirarle el permiso, se hace en la página de Microsoft: la ventana de confirmación tiene el enlace.

## Tu sesión
- Tu contraseña solo la escribes en la página de Microsoft: el launcher nunca la ve.
- La sesión se guarda **cifrada en tu equipo**, en `accounts.json`. La llave que la abre está en el almacén seguro del
  sistema: el Administrador de credenciales en Windows o el llavero en Linux.
- Si un Linux no tiene llavero, la llave queda en `accounts.key`, que solo tu usuario puede leer, y la app lo avisa. Al
  instalar un llavero (por ejemplo GNOME Keyring o KWallet), el launcher lo usa solo.
- La sesión de Microsoft solo se usa con Microsoft, Xbox y Mojang. No pasa por nuestros servidores.
- La de Decatron solo se usa con decatron.net. Se renueva sola al abrir el launcher y al usar las series; si pasas
  30 días sin abrirlo, hay que entrar de nuevo.
- Se renueva sola al jugar y, si lleva un día sin comprobarse, al abrir el launcher. Si pasas mucho tiempo sin abrirlo
  o cambias tu contraseña, Microsoft puede pedirte entrar de nuevo. No es un error.

## Si algo falla
La app explica cada problema. Los más comunes:

| Aviso | Qué hacer |
|-------|-----------|
| Esta cuenta no tiene Minecraft: Java Edition | Puede que hayas entrado con otra cuenta. Si es la correcta, hay que comprar el juego. |
| Falta elegir tu nombre de jugador | Abre una vez el launcher oficial de Minecraft. Con Game Pass es obligatorio la primera vez. |
| Esta cuenta no tiene perfil de Xbox | Entra una vez en xbox.com con esa cuenta. |
| Es una cuenta de menor | Un adulto tiene que agregarla a su familia de Microsoft y permitirle jugar. |
| El almacén seguro está bloqueado | Desbloquea el llavero de tu equipo y pulsa **Reintentar**. Tus cuentas siguen guardadas. |

Para abrir el juego, mira [Jugar](jugar.md).
