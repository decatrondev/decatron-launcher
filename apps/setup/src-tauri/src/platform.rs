//! Lo que cambia entre Linux y Windows: dónde se instala y cómo se crea un acceso.
//! Todo por usuario; las rutas salen del entorno (así las pruebas usan una carpeta temporal).

use std::path::{Path, PathBuf};

use crate::{SetupError, APP_IDENTIFIER, BRAND_NAME, BRAND_SLUG};

pub const UNINSTALL_ARG: &str = "--uninstall";

#[cfg(windows)]
pub const NAME: &str = "windows";
#[cfg(not(windows))]
pub const NAME: &str = "linux";

/// Rutas de una instalación.
#[derive(Debug, Clone)]
pub struct Layout {
    pub install_dir: PathBuf,
    /// Carpeta del menú de aplicaciones (menú Inicio en Windows).
    pub menu_dir: PathBuf,
    pub desktop_dir: Option<PathBuf>,
}

impl Layout {
    pub fn exe_name() -> String {
        if cfg!(windows) {
            format!("{BRAND_NAME}.exe")
        } else {
            BRAND_SLUG.to_string()
        }
    }
    pub fn exe(&self) -> PathBuf {
        self.install_dir.join(Self::exe_name())
    }
    /// El desinstalador: una copia del instalador, junto al programa.
    pub fn uninstaller(&self) -> PathBuf {
        self.install_dir.join(if cfg!(windows) { "uninstall.exe" } else { "uninstall" })
    }
    pub fn icon_file(&self) -> PathBuf {
        self.install_dir.join("icon.png")
    }
    /// Solo Linux necesita el ícono como archivo aparte (Windows lo toma del `.exe`).
    pub fn uses_icon_file(&self) -> bool {
        !cfg!(windows)
    }
    pub fn entry_name() -> String {
        if cfg!(windows) {
            format!("{BRAND_NAME}.lnk")
        } else {
            format!("{APP_IDENTIFIER}.desktop")
        }
    }
    pub fn menu_entry(&self) -> Option<PathBuf> {
        Some(self.menu_dir.join(Self::entry_name()))
    }
    pub fn desktop_entry(&self) -> Option<PathBuf> {
        self.desktop_dir.as_ref().map(|d| d.join(Self::entry_name()))
    }
}

#[cfg(unix)]
impl Layout {
    /// Dónde instala este usuario: `~/.local/opt/<slug>`, accesos en `~/.local/share/applications`.
    pub fn for_user() -> Result<Layout, SetupError> {
        let home = std::env::var_os("HOME")
            .filter(|h| !h.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| SetupError::Io("HOME no está definido".into()))?;
        let xdg = |var: &str, fallback: &str| {
            std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home.join(fallback))
        };
        let (data_home, config_home) = (xdg("XDG_DATA_HOME", ".local/share"), xdg("XDG_CONFIG_HOME", ".config"));
        Ok(Layout::for_user_with(&home, &config_home, &data_home))
    }

    pub fn for_user_with(home: &Path, config_home: &Path, data_home: &Path) -> Layout {
        Layout {
            install_dir: home.join(".local/opt").join(BRAND_SLUG),
            menu_dir: data_home.join("applications"),
            desktop_dir: linux_desktop_dir(home, config_home),
        }
    }
}

/// `XDG_DESKTOP_DIR` de `user-dirs.dirs` (puede llamarse «Escritorio»); si no, `~/Desktop` si existe.
#[cfg(unix)]
fn linux_desktop_dir(home: &Path, config_home: &Path) -> Option<PathBuf> {
    let from_file = std::fs::read_to_string(config_home.join("user-dirs.dirs")).ok().and_then(|s| {
        s.lines().find_map(|l| {
            let v = l.trim().strip_prefix("XDG_DESKTOP_DIR=")?.trim().trim_matches('"');
            Some(PathBuf::from(v.replace("$HOME", &home.to_string_lossy())))
        })
    });
    from_file.or_else(|| Some(home.join("Desktop"))).filter(|d| d.is_dir())
}

#[cfg(windows)]
impl Layout {
    /// `%LOCALAPPDATA%\Programs\<Marca>`; accesos en el menú Inicio del usuario.
    pub fn for_user() -> Result<Layout, SetupError> {
        let env = |k: &str| {
            std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from).ok_or_else(|| SetupError::Io(format!("{k} no está definido")))
        };
        let local = env("LOCALAPPDATA")?;
        let roaming = env("APPDATA")?;
        let programs = roaming.join(r"Microsoft\Windows\Start Menu\Programs");
        Ok(Layout {
            install_dir: local.join("Programs").join(BRAND_NAME),
            menu_dir: programs,
            desktop_dir: windows_special_folder("Desktop"),
        })
    }
}

/// Carpeta especial del usuario según Windows (respeta un Escritorio redirigido, p. ej. OneDrive).
#[cfg(windows)]
fn windows_special_folder(name: &str) -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", "[Console]::OutputEncoding=[Text.Encoding]::UTF8;[Environment]::GetFolderPath($env:SETUP_FOLDER)"])
        .env("SETUP_FOLDER", name)
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !s.is_empty()).then(|| PathBuf::from(s)).filter(|p| p.is_dir())
}

#[cfg(unix)]
pub fn make_executable(path: &Path) -> Result<(), SetupError> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}

#[cfg(windows)]
pub fn make_executable(_path: &Path) -> Result<(), SetupError> {
    Ok(())
}

/// Texto del `.desktop` de un acceso (Linux). Aparte para poder probarlo.
#[cfg_attr(windows, allow(dead_code))]
pub fn desktop_entry_text(name: &str, comment: &str, exe: &Path, icon: &Path, uninstaller: &Path) -> String {
    let exec = exec_quote(exe);
    // Clic derecho sobre el acceso: «Desinstalar» (en Linux no hay «Aplicaciones instaladas»).
    format!(
        "[Desktop Entry]\nType=Application\nName={name}\nComment={comment}\nExec={exec}\nIcon={}\nTerminal=false\nCategories=Game;\nStartupWMClass={}\nActions=Uninstall;\n\n[Desktop Action Uninstall]\nName=Uninstall {name}\nName[es]=Desinstalar {name}\nExec={} {UNINSTALL_ARG}\n",
        icon.display(),
        exe.file_name().and_then(|n| n.to_str()).unwrap_or(name),
        exec_quote(uninstaller),
    )
}

/// Ruta entre comillas para `Exec=`, con \ ` $ " escapados; en un .desktop la barra se duplica.
fn exec_quote(path: &Path) -> String {
    let quoted: String = path
        .to_string_lossy()
        .chars()
        .flat_map(|c| match c {
            '"' | '`' | '$' | '\\' => vec!['\\', c],
            _ => vec![c],
        })
        .collect();
    format!("\"{quoted}\"").replace('\\', "\\\\")
}

#[cfg(unix)]
pub fn create_launcher(layout: &Layout, path: &Path) -> Result<(), SetupError> {
    use std::os::unix::fs::PermissionsExt;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = desktop_entry_text(BRAND_NAME, BRAND_NAME, &layout.exe(), &layout.icon_file(), &layout.uninstaller());
    crate::write_atomic(path, text.as_bytes())?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}

#[cfg(windows)]
pub fn create_launcher(layout: &Layout, path: &Path) -> Result<(), SetupError> {
    use std::os::windows::process::CommandExt;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Los valores viajan por variables de entorno, nunca dentro del texto del guion.
    const SCRIPT: &str = "$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:SETUP_LNK);\
        $s.TargetPath=$env:SETUP_TARGET;$s.WorkingDirectory=Split-Path $env:SETUP_TARGET;\
        $s.IconLocation=$env:SETUP_TARGET;$s.Description=$env:SETUP_DESC;$s.Save()";
    let status = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .env("SETUP_LNK", path)
        .env("SETUP_TARGET", layout.exe())
        .env("SETUP_DESC", BRAND_NAME)
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .status()?;
    if !status.success() || !path.exists() {
        return Err(SetupError::Io(format!("no se pudo crear el acceso {}", path.display())));
    }
    Ok(())
}

/// Carpetas de la app en este equipo, aparte del programa.
#[derive(Debug, Clone)]
pub struct AppDirs {
    /// Ajustes y cuentas (`settings.json`, `accounts.json`).
    pub config: PathBuf,
    /// Carpeta de datos por defecto: instancias y archivos del juego.
    pub data: PathBuf,
    /// Lo que guarda el navegador incrustado (idioma, tema, caché). En Windows está aparte.
    pub webview: Option<PathBuf>,
}

impl AppDirs {
    /// Las mismas que usa Tauri (`app_config_dir`, `app_data_dir`, `app_local_data_dir`).
    pub fn for_user() -> Option<AppDirs> {
        let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        #[cfg(windows)]
        {
            let roaming = var("APPDATA")?.join(APP_IDENTIFIER);
            Some(AppDirs { config: roaming.clone(), data: roaming, webview: var("LOCALAPPDATA").map(|d| d.join(APP_IDENTIFIER)) })
        }
        #[cfg(not(windows))]
        {
            let home = var("HOME")?;
            let dir = |k: &str, d: &str| var(k).unwrap_or_else(|| home.join(d)).join(APP_IDENTIFIER);
            Some(AppDirs { config: dir("XDG_CONFIG_HOME", ".config"), data: dir("XDG_DATA_HOME", ".local/share"), webview: None })
        }
    }
}

/// Registro en «Aplicaciones instaladas» de Windows (solo el usuario actual: HKCU, sin administrador).
#[cfg(windows)]
pub fn register_uninstall(layout: &Layout) -> Result<(), SetupError> {
    let key = format!(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{APP_IDENTIFIER}");
    let uninstall = format!("\"{}\" {UNINSTALL_ARG}", layout.uninstaller().display());
    let size_kb = [layout.exe(), layout.uninstaller()].iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum::<u64>() / 1024;
    let values: [(&str, &str, String); 11] = [
        ("DisplayName", "REG_SZ", BRAND_NAME.to_string()),
        ("DisplayVersion", "REG_SZ", crate::VERSION.to_string()),
        ("Publisher", "REG_SZ", crate::BRAND_ORG.to_string()),
        ("InstallLocation", "REG_SZ", layout.install_dir.display().to_string()),
        ("DisplayIcon", "REG_SZ", layout.exe().display().to_string()),
        ("QuietUninstallString", "REG_SZ", format!("{uninstall} --silent")),
        ("UninstallString", "REG_SZ", uninstall),
        ("EstimatedSize", "REG_DWORD", size_kb.to_string()),
        ("URLInfoAbout", "REG_SZ", crate::BRAND_WEBSITE.to_string()),
        ("NoModify", "REG_DWORD", "1".into()),
        ("NoRepair", "REG_DWORD", "1".into()),
    ];
    for (name, kind, data) in values {
        reg(&["add", &key, "/v", name, "/t", kind, "/d", &data, "/f"])?;
    }
    Ok(())
}

#[cfg(windows)]
pub fn unregister_uninstall() {
    let key = format!(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{APP_IDENTIFIER}");
    let _ = reg(&["delete", &key, "/f"]);
    // Con qué nombre e icono salen sus avisos: lo escribe el launcher al mostrar el primero.
    let _ = reg(&["delete", &format!(r"HKCU\Software\Classes\AppUserModelId\{APP_IDENTIFIER}"), "/f"]);
}

#[cfg(windows)]
fn reg(args: &[&str]) -> Result<(), SetupError> {
    use std::os::windows::process::CommandExt;
    let status = std::process::Command::new("reg").args(args).creation_flags(0x0800_0000).status()?; // CREATE_NO_WINDOW
    if status.success() {
        Ok(())
    } else {
        Err(SetupError::Io(format!("reg {} falló", args.first().copied().unwrap_or(""))))
    }
}

#[cfg(not(windows))]
pub fn register_uninstall(_layout: &Layout) -> Result<(), SetupError> {
    Ok(())
}

#[cfg(not(windows))]
pub fn unregister_uninstall() {}
