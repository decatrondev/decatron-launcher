//! Instancias en disco. Cada una es una carpeta dentro de `instances/`:
//!
//! ```text
//! instances/mi-serie/
//!   instance.json   nombre, versión y ajustes propios
//!   minecraft/      la carpeta del juego (mundos, ajustes, capturas; mods desde L4)
//! ```
//!
//! Las versiones del juego, las bibliotecas y Java se comparten entre instancias (carpeta de datos).

use launcher_core::instance::{clean_name, folder_name, valid_folder, InstanceConfig, InstanceOptions, OptionsError};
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

/// Carpetas que ya existen (también las que no son instancias), para no chocar con ninguna.
fn taken(l: &Layout) -> BTreeSet<String> {
    std::fs::read_dir(l.instances_dir())
        .map(|d| d.filter_map(|e| e.ok()).filter_map(|e| e.file_name().into_string().ok()).collect())
        .unwrap_or_default()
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
    let config = InstanceConfig { format: 1, name, version: version.to_string(), loader, created: now, options: InstanceOptions::default() };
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

/// Copia la instancia entera (mundos incluidos) con otro nombre. Se copia primero a una carpeta
/// temporal y se le pone su nombre al final: si algo falla, no queda una copia a medias.
pub fn duplicate(l: &Layout, folder: &str, new_name: &str, now: u64) -> Result<Instance, Error> {
    let name = clean_name(new_name).ok_or(Error::BadName)?;
    let src = load(l, folder)?;
    let new_folder = folder_name(&name, &taken(l));
    let tmp = l.instances_dir().join(format!(".copiando-{new_folder}"));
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
    let config = InstanceConfig { name, created: now, ..src.config };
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
    delete_with(l, folder, |p| trash::delete(p).map_err(|e| Error::Trash(e.to_string())))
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
