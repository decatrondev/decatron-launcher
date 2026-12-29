//! Instancias en disco. Cada una es una carpeta dentro de `instances/`:
//!
//! ```text
//! instances/mi-serie/
//!   instance.json   nombre, versión y ajustes propios
//!   minecraft/      la carpeta del juego (mundos, ajustes, capturas; mods desde L4)
//! ```
//!
//! Las versiones del juego, las bibliotecas y Java se comparten entre instancias (carpeta de datos).

use launcher_core::instance::{clean_name, folder_name, valid_folder, InstanceConfig, InstanceOptions, OptionsError, PackOrigin, SeriesLink};
use launcher_core::loader::LoaderRef;
use launcher_core::layout::{valid_id, Layout};
use std::collections::BTreeSet;
use std::io;
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("la instancia no existe")]
    NotFound,
    #[error("nombre no válido")]
    BadName,
    #[error("versión no válida")]
    BadVersion,
    #[error("loader no válido")]
    BadLoader,
    #[error("ajustes no válidos: {0:?}")]
    BadOptions(OptionsError),
    #[error("no se pudo mover a la papelera: {0}")]
    Trash(String),
    #[error("archivo dañado: {0}")]
    BadData(String),
    #[error("disco: {0}")]
    Io(#[from] io::Error),
}

impl Error {
    /// Código corto que traduce la interfaz.
    pub fn code(&self) -> &'static str {
        match self {
            Error::NotFound => "instance_not_found",
            Error::BadName => "bad_name",
            Error::BadVersion => "unknown_version",
            Error::BadLoader => "loader_unavailable",
            Error::BadOptions(e) => e.code(),
            Error::Trash(_) => "trash_failed",
            Error::BadData(_) => "bad_data",
            Error::Io(e) if e.kind() == io::ErrorKind::StorageFull => "no_space",
            Error::Io(_) => "disk",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instance {
    /// Nombre de la carpeta: el identificador de la instancia (no cambia al renombrar).
    pub folder: String,
    pub config: InstanceConfig,
}

/// Todas las instancias que se pueden leer, por nombre. Las carpetas dañadas o ajenas se saltan.
pub fn list(l: &Layout) -> Vec<Instance> {
    let Ok(dir) = std::fs::read_dir(l.instances_dir()) else { return Vec::new() };
    let mut out: Vec<Instance> = dir
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|f| valid_folder(f))
        .filter_map(|f| load(l, &f).ok())
        .collect();
    out.sort_by(|a, b| a.config.name.to_lowercase().cmp(&b.config.name.to_lowercase()).then(a.folder.cmp(&b.folder)));
    out
}

pub fn load(l: &Layout, folder: &str) -> Result<Instance, Error> {
    if !valid_folder(folder) {
        return Err(Error::NotFound);
    }
    let bytes = match std::fs::read(l.instance_config(folder)) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(Error::NotFound),
        Err(e) => return Err(e.into()),
    };
    let config: InstanceConfig = serde_json::from_slice(&bytes).map_err(|e| Error::BadData(e.to_string()))?;
    Ok(Instance { folder: folder.to_string(), config })
}

/// Prefijo de las carpetas a medio armar (copias e importaciones). No son instancias: `list` las salta.
const STAGING: [&str; 2] = [".copiando-", ".importando-"];

/// Carpetas que ya existen (también las que no son instancias y las que se están armando), para no
/// chocar con ninguna.
fn taken(l: &Layout) -> BTreeSet<String> {
    let names: BTreeSet<String> = std::fs::read_dir(l.instances_dir())
        .map(|d| d.filter_map(|e| e.ok()).filter_map(|e| e.file_name().into_string().ok()).collect())
        .unwrap_or_default();
    let staged: Vec<String> = names.iter().filter_map(|n| STAGING.iter().find_map(|p| n.strip_prefix(p)).map(str::to_string)).collect();
    names.into_iter().chain(staged).collect()
}

/// Una instancia que se está importando: se arma en una carpeta aparte y aparece recién al terminar.
pub struct Staged {
    pub folder: String,
    pub name: String,
}

impl Staged {
    pub fn dir(&self, l: &Layout) -> std::path::PathBuf {
        l.instances_dir().join(format!("{}{}", STAGING[1], self.folder))
    }

    /// La carpeta del juego dentro de la que se arma.
    pub fn game_dir(&self, l: &Layout) -> std::path::PathBuf {
        self.dir(l).join(l.instance_game_dir(&self.folder).file_name().expect("carpeta del juego"))
    }
}

/// Reserva la carpeta de una instancia que se va a importar y crea su carpeta temporal.
pub fn stage(l: &Layout, name: &str) -> Result<Staged, Error> {
    let name = clean_name(name).ok_or(Error::BadName)?;
    std::fs::create_dir_all(l.instances_dir())?;
    let folder = folder_name(&name, &taken(l));
    let s = Staged { folder, name };
    std::fs::create_dir(s.dir(l))?;
    std::fs::create_dir_all(s.game_dir(l))?;
    Ok(s)
}

/// Termina la importación: guarda la configuración y le pone su nombre final a la carpeta.
pub fn commit(l: &Layout, s: &Staged, version: &str, loader: Option<LoaderRef>, options: InstanceOptions, pack: Option<PackOrigin>, now: u64) -> Result<Instance, Error> {
    if !valid_id(version) {
        return Err(Error::BadVersion);
    }
    check_loader(version, loader.as_ref())?;
    options.validate().map_err(Error::BadOptions)?;
    let config = InstanceConfig { format: 1, name: s.name.clone(), version: version.to_string(), loader, created: now, options, pack, series: None };
    let dir = s.dir(l);
    let path = dir.join(l.instance_config(&s.folder).file_name().expect("instance.json"));
    std::fs::write(&path, serde_json::to_vec_pretty(&config).map_err(|e| Error::BadData(e.to_string()))?)?;
    std::fs::rename(&dir, l.instance_dir(&s.folder))?;
    Ok(Instance { folder: s.folder.clone(), config })
}

/// Borra la carpeta temporal de una importación que falló o se canceló (no tiene nada de la persona).
pub fn abort(l: &Layout, s: &Staged) {
    let _ = std::fs::remove_dir_all(s.dir(l));
}

/// Al abrir la app no hay tareas: lo que quedó a medio armar (la app se cerró a la fuerza) se borra.
pub fn clean_staging(l: &Layout) {
    let Ok(dir) = std::fs::read_dir(l.instances_dir()) else { return };
    for e in dir.filter_map(|e| e.ok()) {
        let is_staging = e.file_name().to_str().is_some_and(|n| STAGING.iter().any(|p| n.starts_with(p)));
        if is_staging && e.file_type().is_ok_and(|t| t.is_dir()) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

fn save(l: &Layout, folder: &str, c: &InstanceConfig) -> Result<(), Error> {
    let path = l.instance_config(folder);
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(c).map_err(|e| Error::BadData(e.to_string()))?)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

fn check_loader(version: &str, loader: Option<&LoaderRef>) -> Result<(), Error> {
    match loader {
        Some(lr) if !lr.is_valid() || !valid_id(&lr.profile_id(version)) => Err(Error::BadLoader),
        _ => Ok(()),
    }
}

/// Crea una instancia vacía, con o sin loader. `now`: segundos desde 1970 (por parámetro, para poder probarlo).
pub fn create(l: &Layout, name: &str, version: &str, loader: Option<LoaderRef>, now: u64) -> Result<Instance, Error> {
    let name = clean_name(name).ok_or(Error::BadName)?;
    if !valid_id(version) {
        return Err(Error::BadVersion);
    }
    check_loader(version, loader.as_ref())?;
    std::fs::create_dir_all(l.instances_dir())?;
    let folder = folder_name(&name, &taken(l));
    let config = InstanceConfig { format: 1, name, version: version.to_string(), loader, created: now, options: InstanceOptions::default(), pack: None, series: None };
    std::fs::create_dir(l.instance_dir(&folder))?;
    let made = std::fs::create_dir_all(l.instance_game_dir(&folder)).map_err(Error::from).and_then(|_| save(l, &folder, &config));
    if let Err(e) = made {
        let _ = std::fs::remove_dir_all(l.instance_dir(&folder));
        return Err(e);
    }
    Ok(Instance { folder, config })
}

/// Cambia el nombre que se ve. La carpeta queda igual (puede haber accesos directos o el juego abierto).
pub fn rename(l: &Layout, folder: &str, name: &str) -> Result<Instance, Error> {
    let name = clean_name(name).ok_or(Error::BadName)?;
    let mut i = load(l, folder)?;
    i.config.name = name;
    save(l, folder, &i.config)?;
    Ok(i)
}

/// Cambia o quita el loader (`None`: Vanilla). Los mundos y ajustes quedan; los mods de un loader no
/// sirven en otro (la interfaz lo avisa antes).
pub fn set_loader(l: &Layout, folder: &str, loader: Option<LoaderRef>) -> Result<Instance, Error> {
    let mut i = load(l, folder)?;
    check_loader(&i.config.version, loader.as_ref())?;
    i.config.loader = loader;
    save(l, folder, &i.config)?;
    Ok(i)
}

/// Después de actualizar un modpack: su versión de Minecraft, su loader y de qué versión del pack viene.
pub fn set_pack(l: &Layout, folder: &str, version: &str, loader: Option<LoaderRef>, pack: PackOrigin) -> Result<Instance, Error> {
    if !valid_id(version) {
        return Err(Error::BadVersion);
    }
    check_loader(version, loader.as_ref())?;
    let mut i = load(l, folder)?;
    i.config.version = version.to_string();
    i.config.loader = loader;
    i.config.pack = Some(pack);
    save(l, folder, &i.config)?;
    Ok(i)
}

/// Une la instancia a una serie de Decatron, o la suelta (`None`).
pub fn set_series(l: &Layout, folder: &str, series: Option<SeriesLink>) -> Result<Instance, Error> {
    let mut i = load(l, folder)?;
    i.config.series = series;
    save(l, folder, &i.config)?;
    Ok(i)
}

/// La instancia de una serie, si ya se preparó.
pub fn of_series(l: &Layout, code: &str) -> Option<Instance> {
    list(l).into_iter().find(|i| i.config.series.as_ref().is_some_and(|s| s.code == code))
}

/// Cambia la versión de Minecraft y el loader de una instancia sin modpack.
pub fn set_version(l: &Layout, folder: &str, version: &str, loader: Option<LoaderRef>) -> Result<Instance, Error> {
    if !valid_id(version) {
        return Err(Error::BadVersion);
    }
    check_loader(version, loader.as_ref())?;
    let mut i = load(l, folder)?;
    (i.config.version, i.config.loader) = (version.to_string(), loader);
    save(l, folder, &i.config)?;
    Ok(i)
}

/// ¿La carpeta del juego está vacía? (Queda así hasta jugar por primera vez.)
pub fn game_dir_empty(l: &Layout, folder: &str) -> bool {
    std::fs::read_dir(l.instance_game_dir(folder)).map(|mut d| d.next().is_none()).unwrap_or(true)
}

pub fn set_options(l: &Layout, folder: &str, options: InstanceOptions) -> Result<Instance, Error> {
    options.validate().map_err(Error::BadOptions)?;
    let mut i = load(l, folder)?;
    i.config.options = options;
    save(l, folder, &i.config)?;
    Ok(i)
}

/// Copia la instancia entera (mundos incluidos) con otro nombre. La copia de una instancia de una serie ya no es de la serie. Se copia primero a una carpeta
/// temporal y se le pone su nombre al final: si algo falla, no queda una copia a medias.
pub fn duplicate(l: &Layout, folder: &str, new_name: &str, now: u64) -> Result<Instance, Error> {
    let name = clean_name(new_name).ok_or(Error::BadName)?;
    let src = load(l, folder)?;
    let new_folder = folder_name(&name, &taken(l));
    let tmp = l.instances_dir().join(format!("{}{new_folder}", STAGING[0]));
    if tmp.exists() {
        std::fs::remove_dir_all(&tmp)?;
    }
    let result = copy_dir(&l.instance_dir(folder), &tmp).and_then(|_| {
        std::fs::rename(&tmp, l.instance_dir(&new_folder))?;
        Ok(())
    });
    if let Err(e) = result {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(e.into());
    }
    let config = InstanceConfig { name, created: now, series: None, ..src.config };
    save(l, &new_folder, &config)?;
    Ok(Instance { folder: new_folder, config })
}

/// Copia una carpeta. Los enlaces simbólicos no se siguen (no se copia nada de fuera).
fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let dest = to.join(entry.file_name());
        if kind.is_dir() {
            copy_dir(&entry.path(), &dest)?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), &dest)?;
        }
    }
    Ok(())
}

/// Manda la carpeta de la instancia a la papelera del sistema (se puede recuperar desde ahí).
pub fn delete(l: &Layout, folder: &str) -> Result<(), Error> {
    delete_with(l, folder, |p| to_trash(p).map_err(Error::Trash))
}

/// A la papelera del sistema. Dentro de un Flatpak la papelera normal quedaría escondida en la carpeta
/// de la app: ahí se usa la del sistema por medio de `gio`, que pasa por el portal.
pub fn to_trash(p: &Path) -> Result<(), String> {
    if !Path::new("/.flatpak-info").exists() {
        return trash::delete(p).map_err(|e| e.to_string());
    }
    let out = std::process::Command::new("gio").arg("trash").arg("--").arg(p).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Igual que `delete`, con otra forma de quitar la carpeta (para las pruebas).
pub fn delete_with(l: &Layout, folder: &str, remove: impl FnOnce(&Path) -> Result<(), Error>) -> Result<(), Error> {
    load(l, folder)?;
    remove(&l.instance_dir(folder))
}

/// Cuántas instancias usan una versión (para avisar antes de quitarla).
pub fn using_version(l: &Layout, version: &str) -> usize {
    list(l).iter().filter(|i| i.config.version == version).count()
}

/// Cuántas instancias usan un loader instalado (por la carpeta de `versions/`).
pub fn using_profile(l: &Layout, profile_id: &str) -> usize {
    list(l).iter().filter(|i| i.config.loader.is_some() && i.config.profile_id() == profile_id).count()
}
