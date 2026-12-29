# Actualizaciones

[English](../../app/updates.md)

El launcher busca versiones nuevas al abrirse y cada 6 horas, y las descarga mientras lo usas. **Nunca se instalan solas:**
cuando una está lista, aparece un aviso con **Actualizar ahora** y **Después**.

- **Actualizar ahora** cierra el launcher y lo abre con la versión nueva. Tarda unos segundos.
- **Después** quita el aviso hasta la próxima vez que abras el launcher. También puedes actualizar desde
  **Ajustes → Actualizaciones**.

Con un juego abierto o descargas en curso no se puede actualizar: el aviso espera a que terminen. Tus instancias, mundos
y cuentas no se tocan.

## Si la versión nueva no abre
El launcher vuelve solo a la versión anterior y deja de ofrecer la que falló durante 24 horas. Se ve en **Ajustes →
Actualizaciones**. Puedes seguir jugando.

## Canales
En **Ajustes → Actualizaciones**:
- **Estable**: solo versiones terminadas.
- **Pruebas**: versiones nuevas antes que nadie; pueden tener errores.

Al cambiar de canal se busca al momento. Pulsar el que ya tienes no hace nada.

Si una versión vieja deja de servir, la actualización es obligatoria y el aviso no ofrece **Después**.

## Seguridad
- La lista de versiones va firmada. Si la firma no es la nuestra, no se instala nada.
- Cada descarga se comprueba con su tamaño y su huella (SHA-256), al bajarla y otra vez antes de instalarla.

## Qué copias se actualizan
En Windows, las que puso el instalador. En Linux (Flatpak) el launcher solo avisa de la versión nueva:
se instala desde tu tienda de apps o con `flatpak update net.decatron.launcher`, y el canal es el que instalaste.

Una copia suelta o compilada por ti muestra un aviso en Ajustes: no es un error.

Cada paso queda anotado en `logs/updates.log`, dentro de la carpeta de datos de siempre.
