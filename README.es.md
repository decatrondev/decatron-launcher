# Decatron Launcher

> Nombre provisional. El nombre vive solo en `brand.json`.

Launcher de código abierto para Minecraft: Java Edition, para Windows y Linux, hecho con Tauri y Rust.
Pensado para jugar en comunidad: instancias, mod loaders, mods y modpacks, varias cuentas Microsoft y
series que los streamers crean desde Decatron.

**Estado:** en desarrollo. Existe la web (https://launcher.decatron.net) y la app ya crea instancias
([cómo funcionan](docs/es/app/instancias.md)) e instala versiones de Minecraft y su Java desde Mojang, con la huella
de cada archivo verificada ([cómo funciona](docs/es/app/versiones.md)), además de los loaders Fabric, Quilt, Forge
y NeoForge ([loaders](docs/es/app/loaders.md)), mods de Modrinth ([mods](docs/es/app/mods.md)), paquetes de recursos y shaders ([detalle](docs/es/app/paquetes.md)) e importa modpacks de
Modrinth e instancias de MultiMC/Prism ([importar](docs/es/app/importar.md)). Los modpacks de Modrinth se actualizan sin perder lo tuyo ([cómo](docs/es/app/actualizar-modpacks.md)).
También abre el juego ([jugar](docs/es/app/jugar.md)) con una o varias cuentas de Microsoft ([cuentas](docs/es/app/cuentas.md)) y permite pedir entrar a las series de los streamers y jugar en su servidor ([series](docs/es/app/series.md)).
Las [actualizaciones](docs/es/app/actualizaciones.md) el [instalador de Windows](docs/es/app/instalar.md) y el Flatpak para Linux ya están hechos. Todavía no se puede descargar: lo que sigue es la página de descarga.

[English](README.md)

## Estructura del repo
| Ruta | Qué es |
|------|--------|
| `apps/landing` | Web (React + Vite) |
| `apps/launcher` | App de escritorio: interfaz React en `src/`, programa Tauri + Rust en `src-tauri/` |
| `apps/setup` | Instalador y desinstalador de Windows, con ventana propia |
| `packaging/flatpak` | Flatpak para Linux (`build.sh`) |
| `crates/core` | Reglas puras: archivos de Mojang, reglas por sistema, bibliotecas, Java y argumentos de arranque (sin red ni disco) |
| `crates/meta` | Descargas desde Mojang con huella verificada, reintentos y cancelación; instalar, reparar y quitar versiones y Java |
| `crates/loaders` | Loaders: listas de versiones, perfiles de Fabric y Quilt, y los instaladores oficiales de Forge y NeoForge (sin ventana) |
| `crates/mods` | Mods de Modrinth: buscar, instalar con dependencias obligatorias, reconocer archivos por huella, actualizar, encender/apagar y quitar |
| `crates/auth` | Cuentas de Microsoft: entrar con el navegador o un código, Xbox y Minecraft, comprobar la compra, y la sesión cifrada en el equipo; y la cuenta de Decatron, opcional |
| `crates/release` | Lista de versiones del launcher: formato, firma y verificación |
| `crates/updater` | Actualizador: descarga verificada, reemplazo y vuelta atrás si la versión nueva no abre |
| `crates/import` | Importar: modpacks de Modrinth (`.mrpack`) e instancias de MultiMC/Prism, con rutas, servidores y huellas revisados |
| `crates/instances` | Instancias en disco: crear, renombrar, duplicar, borrar a la papelera y guardar sus ajustes |
| `packages/ui` | Tokens de diseño y componentes React compartidos por la web y el launcher |
| `packages/i18n` | Textos en español e inglés |
| `services/web` | API de la web (Rust + Axum + PostgreSQL) |
| `brand.json` | Nombre, dominio y contacto: el único lugar donde se escriben |

## Desarrollo
```sh
npm install
npm run dev        # web en http://localhost:5194
npm run check      # traducciones, marca, tipos y build
cargo build -p launcher-web
```
La API necesita `services/web/.env` (ver `.env.example`).

### App de escritorio
```sh
npm run dev:app    # abre la app; la interfaz se sirve en http://localhost:5195
npm run check:app  # traducciones, marca, tipos y build de la interfaz
cargo test -p launcher-app -p launcher-core -p launcher-meta -p launcher-instances -p launcher-loaders -p launcher-mods -p launcher-import -p launcher-auth -p launcher-release -p launcher-updater -p launcher-setup
```
Una prueba aparte baja una versión y su Java reales desde Mojang (cientos de MB), solo si se pide:
`LAUNCHER_REAL_DIR=/carpeta/temporal cargo test -p launcher-meta --test real_mojang -- --ignored`.
En Linux hacen falta las librerías de sistema de Tauri (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, entre otras).
La ventana no usa el marco del sistema: la barra de título y sus botones son parte de la interfaz.
Cada cambio en la app se compila en Windows y Linux en GitHub Actions (`.github/workflows/app.yml`).

### Panel `/admin`
Panel interno con login propio (argon2 + sesiones de 12 horas), roles `VIEWER`, `ADMIN` y `SUPERADMIN`
y documentos en Markdown leídos de `DOCS_ROOT`. Cada carpeta puede llevar un `_meta.json` con
`title`, `role` (rol mínimo), `order` y `files` (orden de los archivos). Los usuarios se crean desde el panel
(solo `SUPERADMIN`) o por consola; la clave temporal sale por la salida estándar y se cambia al entrar:
```sh
launcher-web create-user <correo> <VIEWER|ADMIN|SUPERADMIN>
launcher-web reset-password <correo>
```
Pruebas: `cargo test` (reglas) y `cargo test -- --ignored` (de punta a punta contra la base de pruebas
de `TEST_DATABASE_URL`, que debe terminar en `_test`).

## Licencia
[AGPL-3.0](LICENSE).

No es un producto oficial de Minecraft. No está aprobado por Mojang ni Microsoft, ni asociado con ellos.
