//! Actualizar un modpack (L12): qué cambia en una instancia al pasar de una versión del pack a otra.
//! Se comparan tres lados: lo que traía la versión instalada, lo que trae la nueva y lo que hay en el disco.
//! Solo reglas, sin red ni disco (eso está en `launcher-import`).

use crate::import::{Need, PackPlan};
use crate::loader::{compare_versions, release_parts};
use crate::modrinth::{mod_file, safe_content_name, Content, MrVersion, DISABLED_SUFFIX};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Carpeta (dentro de la del juego) donde quedan los archivos de la persona que la actualización cambió.
pub const SAVED_DIR: &str = "launcher-backup";

// ---------------------------------------------------------------------------------------------
// Qué versiones se ofrecen
// ---------------------------------------------------------------------------------------------

/// ¿Alguna versión de Minecraft de `v` no es anterior a `mc`? Las de prueba no se pueden comparar: solo
/// valen si son la misma.
fn mc_ok(v: &MrVersion, mc: &str) -> bool {
    v.game_versions.iter().any(|g| g == mc || (release_parts(g).is_some() && release_parts(mc).is_some() && compare_versions(g, mc).is_gt()))
}

/// Versiones más nuevas que la instalada, de la más nueva a la más vieja. Nunca para un Minecraft anterior
/// (muchos packs siguen publicando arreglos para los viejos): un mundo no abre bien hacia atrás.
/// `None`: Modrinth ya no tiene la versión instalada y no hay con qué comparar.
pub fn newer<'a>(all: &'a [MrVersion], current: &str, mc: &str) -> Option<Vec<&'a MrVersion>> {
    let cur = all.iter().find(|v| v.id == current)?;
    let mut out: Vec<&MrVersion> =
        all.iter().filter(|v| v.id != cur.id && v.date_published > cur.date_published && mc_ok(v, mc) && crate::import::pack_file(v).is_some()).collect();
    out.sort_by(|a, b| b.date_published.cmp(&a.date_published));
    Some(out)
}

/// La que se propone: del Minecraft más nuevo y, entre iguales, la última. Quien tiene una estable no recibe
/// una de prueba (la puede elegir).
pub fn suggested<'a>(newer: &[&'a MrVersion], current_type: &str) -> Option<&'a MrVersion> {
    let top = |v: &MrVersion| v.game_versions.iter().filter(|g| release_parts(g).is_some()).max_by(|a, b| compare_versions(a, b)).cloned().unwrap_or_default();
    newer
        .iter()
        .copied()
        .filter(|v| current_type != "release" || v.version_type == "release")
        .max_by(|a, b| compare_versions(&top(a), &top(b)).then_with(|| a.date_published.cmp(&b.date_published)))
}

// ---------------------------------------------------------------------------------------------
// Los tres lados
// ---------------------------------------------------------------------------------------------

/// De dónde sale un archivo del pack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Src {
    Url(String),
    /// Nombre de la entrada dentro del `.mrpack`.
    Entry(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackItem {
    /// Ruta en la carpeta del juego; en un mod apagado, sin «.disabled».
    pub path: String,
    pub off: bool,
    pub sha1: String,
    pub size: u64,
    pub need: Need,
    /// Proyecto de Modrinth, si se sabe: reconoce el mismo mod aunque cambie el nombre del archivo.
    pub project: Option<String>,
    pub src: Src,
}

/// Un archivo que el pack trae dentro (`overrides/`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Override {
    pub entry: String,
    pub layer: usize,
    pub path: String,
    pub sha1: String,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskItem {
    /// Ruta real en la carpeta del juego (con «.disabled» si está apagado).
    pub path: String,
    pub off: bool,
    pub sha1: String,
    pub project: Option<String>,
}

/// Por [`key`].
pub type Items = BTreeMap<String, PackItem>;
pub type Disk = BTreeMap<String, DiskItem>;

/// Mods, paquetes de recursos y shaders sueltos en su carpeta. Lo demás se trata como ajustes.
pub fn content_of(path: &str) -> Option<Content> {
    let (dir, file) = path.split_once('/')?;
    let kind = Content::ALL.into_iter().find(|k| dir.eq_ignore_ascii_case(k.dir()))?;
    let ok = match kind {
        Content::Mod => mod_file(file).is_some(),
        _ => safe_content_name(file, kind),
    };
    ok.then_some(kind)
}

/// La ruta sin «.disabled» y si está apagado.
pub fn on_off(path: &str) -> (&str, bool) {
    match path.strip_suffix(DISABLED_SUFFIX) {
        Some(p) if content_of(path) == Some(Content::Mod) => (p, true),
        _ => (path, false),
    }
}

/// Con qué nombre se compara: sin «.disabled» ni mayúsculas (Windows no las distingue).
pub fn key(path: &str) -> String {
    on_off(path).0.to_lowercase()
}

/// Lo que nunca se toca, aunque el pack lo traiga.
pub fn protected(path: &str) -> bool {
    let p = path.to_lowercase();
    let first = p.split('/').next().unwrap_or("");
    ["saves", "screenshots", SAVED_DIR].contains(&first) || ["options.txt", "servers.dat", "servers.dat_old"].contains(&p.as_str())
}

/// El proyecto en una dirección de Modrinth (`https://cdn.modrinth.com/data/<proyecto>/versions/…`).
pub fn project_in_url(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://cdn.modrinth.com/data/")?;
    let id = rest.split('/').next()?;
    (!id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric())).then(|| id.to_string())
}

/// Todo lo que deja una versión del pack: lo que se baja y, encima, lo que trae dentro.
pub fn items(plan: &PackPlan, overrides: &[Override]) -> Items {
    let mut out = Items::new();
    let mut put = |path: &str, sha1: &str, size, need, project, src| {
        if !protected(path) {
            let (p, off) = on_off(path);
            out.insert(key(path), PackItem { path: p.to_string(), off, sha1: sha1.to_ascii_lowercase(), size, need, project, src });
        }
    };
    for f in &plan.files {
        put(&f.path, &f.sha1, f.size, f.need, project_in_url(&f.url), Src::Url(f.url.clone()));
    }
    let mut layers: Vec<&Override> = overrides.iter().collect();
    layers.sort_by_key(|o| o.layer);
    for o in layers {
        put(&o.path, &o.sha1, o.size, Need::Required, None, Src::Entry(o.entry.clone()));
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Qué cambia
// ---------------------------------------------------------------------------------------------

/// Un archivo del pack que se pone en su lugar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Put {
    /// Ruta final (con «.disabled» si queda apagado).
    pub path: String,
    pub item: PackItem,
}

/// Un mod, paquete o shader en el resumen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub project: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub put: Vec<Put>,
    /// Archivos del disco que salen de su lugar (se reemplazan o se van).
    pub take: BTreeSet<String>,
    /// De esos, los que cambió la persona y no se pueden volver a bajar: se guarda una copia.
    pub save: Vec<String>,
    /// Paquetes de recursos y shaders que cambian de nombre: (tipo, antes, después). Siguen activos.
    pub renamed: Vec<(Content, String, String)>,
    pub updated: Vec<Line>,
    pub added: Vec<Line>,
    pub removed: Vec<Line>,
    /// Del pack, pero la persona los había quitado: no vuelven.
    pub left_out: Vec<Line>,
    /// Opcionales del pack que no están: (ruta, tamaño). Se ponen solo si se eligen.
    pub optional: Vec<(String, u64)>,
    /// Mods, paquetes y shaders que agregó la persona y se quedan ([`key`]).
    pub own: Vec<String>,
    /// Cuántos archivos de ajustes cambian.
    pub settings: usize,
}

fn file_name(path: &str) -> String {
    on_off(path).0.rsplit('/').next().unwrap_or(path).to_string()
}

/// Proyectos que aparecen una sola vez por tipo: solo esos sirven para reconocer un archivo que cambió de
/// nombre (un pack puede traer dos archivos del mismo proyecto).
fn by_project(items: &Items) -> HashMap<(Content, &str), &str> {
    let mut out: HashMap<(Content, &str), Option<&str>> = HashMap::new();
    for (k, i) in items {
        if let (Some(c), Some(p)) = (content_of(&i.path), i.project.as_deref()) {
            out.entry((c, p)).and_modify(|v| *v = None).or_insert(Some(k));
        }
    }
    out.into_iter().filter_map(|(k, v)| Some((k, v?))).collect()
}

/// Compara y decide. `blocked`: [`key`] de lo que la versión nueva trae pero no se puede bajar (si ya
/// estaba, se deja). `chosen`: rutas de los opcionales elegidos.
pub fn diff(old: &Items, new: &Items, blocked: &HashSet<String>, disk: &Disk, chosen: &[String]) -> Changes {
    let mut c = Changes::default();
    let wanted = |n: &PackItem| n.need != Need::Optional || chosen.contains(&n.path);

    let (old_by, new_by) = (by_project(old), by_project(new));
    let mut on_disk: HashMap<(Content, &str), Vec<&str>> = HashMap::new();
    for (k, d) in disk {
        if let (Some(kind), Some(p)) = (content_of(&d.path), d.project.as_deref()) {
            on_disk.entry((kind, p)).or_default().push(k);
        }
    }
    // Lo del disco que ya se sabe de qué es.
    let mut claimed: HashSet<&str> = HashSet::new();
    let mut matched_old: HashSet<&str> = HashSet::new();
    let mut own: BTreeSet<&str> = disk.iter().filter(|(_, d)| content_of(&d.path).is_some()).map(|(k, _)| k.as_str()).collect();

    // Primero los que están con el mismo nombre: así otro del mismo proyecto no se los lleva.
    let mut order: Vec<(&String, &PackItem, Content)> = new.iter().filter_map(|(k, n)| Some((k, n, content_of(&n.path)?))).collect();
    order.sort_by_key(|(k, ..)| !disk.contains_key(*k));
    for (nk, n, kind) in order {
        let id = n.project.as_deref().filter(|p| new_by.contains_key(&(kind, *p)));
        let ok: Option<&str> = match old.get_key_value(nk) {
            Some((k, _)) => Some(k),
            None => id.and_then(|p| old_by.get(&(kind, p)).copied()).filter(|k| !new.contains_key(*k)),
        };
        let o = ok.map(|k| &old[k]);
        matched_old.extend(ok);
        // El mismo proyecto en el disco con otro nombre: lo actualizó o lo agregó la persona.
        let same: Vec<&str> = id
            .and_then(|p| on_disk.get(&(kind, p)))
            .into_iter()
            .flatten()
            .copied()
            .filter(|k| *k == nk || Some(*k) == ok || !(new.contains_key(*k) || old.contains_key(*k)))
            .collect();
        let dk = [Some(nk.as_str()), ok].into_iter().flatten().chain(same.iter().copied()).find(|k| disk.contains_key(*k) && !claimed.contains(k));
        let line = |from: Option<&str>| Line { project: n.project.clone(), from: from.map(file_name), to: Some(file_name(&n.path)) };
        let Some(dk) = dk else {
            match o {
                // La persona lo quitó.
                Some(o) if o.need != Need::Optional => c.left_out.push(line(None)),
                _ if !wanted(n) => c.optional.push((n.path.clone(), n.size)),
                _ => {
                    c.added.push(line(None));
                    c.put.push(put(n, n.off));
                }
            }
            continue;
        };
        let d = &disk[dk];
        claimed.insert(dk);
        if o.is_none() && !wanted(n) {
            continue; // Es de la persona y en el pack es opcional: se queda el suyo.
        }
        own.remove(dk);
        // Apagado o encendido como lo dejó la persona; si no lo cambió, como lo trae el pack.
        let off = if o.is_some_and(|o| o.off == d.off) { n.off } else { d.off };
        if !(d.sha1 == n.sha1 && dk == nk && off == d.off) {
            if d.sha1 != n.sha1 || dk != nk {
                c.updated.push(line(Some(&d.path)));
            }
            take(&mut c, d, o);
            c.put.push(put(n, off));
            if kind != Content::Mod && dk != nk {
                c.renamed.push((kind, file_name(&d.path), file_name(&n.path)));
            }
        }
        // Otra copia del mismo mod: dos a la vez no dejan abrir el juego.
        if kind == Content::Mod {
            for k in ok.into_iter().chain(same) {
                if let Some(x) = disk.get(k).filter(|_| !claimed.contains(k)) {
                    claimed.insert(disk.get_key_value(k).expect("está").0);
                    own.remove(k);
                    c.removed.push(Line { project: x.project.clone(), from: Some(file_name(&x.path)), to: None });
                    take(&mut c, x, old.get(k));
                }
            }
        }
    }

    // Lo que el pack ya no trae.
    for (ok, o) in old {
        let Some(kind) = content_of(&o.path) else { continue };
        if matched_old.contains(ok.as_str()) {
            continue;
        }
        let same = o.project.as_deref().filter(|p| old_by.contains_key(&(kind, *p)) && !new_by.contains_key(&(kind, *p))).and_then(|p| on_disk.get(&(kind, p)));
        let dk = std::iter::once(ok.as_str()).chain(same.into_iter().flatten().copied()).find(|k| disk.contains_key(*k) && !claimed.contains(k));
        let Some((dk, d)) = dk.and_then(|k| disk.get_key_value(k)) else { continue };
        claimed.insert(dk);
        own.remove(dk.as_str());
        if blocked.contains(ok) {
            continue;
        }
        c.removed.push(Line { project: d.project.clone().or(o.project.clone()), from: Some(file_name(&d.path)), to: None });
        take(&mut c, d, Some(o));
    }
    c.own = own.into_iter().map(str::to_string).collect();

    // Ajustes y demás: solo lo que el autor cambió. Si la persona (o el juego) también, gana el del pack y se
    // guarda el suyo.
    let rest: BTreeSet<&String> = old.iter().chain(new).filter(|(_, i)| content_of(&i.path).is_none()).map(|(k, _)| k).collect();
    for k in rest {
        let (o, n, d) = (old.get(k), new.get(k), disk.get(k));
        match (o, n) {
            (Some(o), Some(n)) if o.sha1 == n.sha1 => {}
            (_, Some(n)) => {
                let unchosen = n.need == Need::Optional && d.is_none() && o.is_none_or(|o| o.need == Need::Optional);
                if unchosen && !wanted(n) {
                    c.optional.push((n.path.clone(), n.size));
                } else if d.is_none_or(|d| d.sha1 != n.sha1) {
                    if let Some(d) = d {
                        take(&mut c, d, o);
                    }
                    c.put.push(put(n, false));
                    c.settings += 1;
                }
            }
            (Some(o), None) => {
                if let Some(d) = d.filter(|_| !blocked.contains(k)) {
                    take(&mut c, d, Some(o));
                    c.settings += 1;
                }
            }
            (None, None) => {}
        }
    }
    c.optional.sort();
    c
}

fn put(n: &PackItem, off: bool) -> Put {
    Put { path: if off { format!("{}{DISABLED_SUFFIX}", n.path) } else { n.path.clone() }, item: n.clone() }
}

fn take(c: &mut Changes, d: &DiskItem, o: Option<&PackItem>) {
    if d.project.is_none() && o.is_none_or(|o| o.sha1 != d.sha1) {
        c.save.push(d.path.clone());
    }
    c.take.insert(d.path.clone());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sha(s: &str) -> String {
        s.to_string()
    }

    /// «ruta|contenido|proyecto», con «?» adelante si es opcional.
    fn pack(list: &[&str]) -> Items {
        list.iter()
            .map(|s| {
                let need = if s.starts_with('?') { Need::Optional } else { Need::Required };
                let mut p = s.trim_start_matches('?').split('|');
                let (path, sha1, project) = (p.next().unwrap(), p.next().unwrap(), p.next());
                let (on, off) = on_off(path);
                (key(path), PackItem { path: on.into(), off, sha1: sha(sha1), size: 1, need, project: project.map(str::to_string), src: Src::Entry(path.into()) })
            })
            .collect()
    }

    fn disk(list: &[&str]) -> Disk {
        list.iter()
            .map(|s| {
                let mut p = s.split('|');
                let (path, sha1, project) = (p.next().unwrap(), p.next().unwrap(), p.next());
                (key(path), DiskItem { path: path.into(), off: on_off(path).1, sha1: sha(sha1), project: project.map(str::to_string) })
            })
            .collect()
    }

    fn go(old: &[&str], new: &[&str], d: &[&str]) -> Changes {
        diff(&pack(old), &pack(new), &HashSet::new(), &disk(d), &[])
    }

    fn puts(c: &Changes) -> Vec<&str> {
        c.put.iter().map(|p| p.path.as_str()).collect()
    }

    fn takes(c: &Changes) -> Vec<&str> {
        c.take.iter().map(String::as_str).collect()
    }

    #[test]
    fn mods_change_enter_and_leave() {
        let c = go(
            &["mods/a-1.jar|a1|A", "mods/b.jar|b|B", "mods/viejo.jar|v|V", "mods/igual.jar|i|I"],
            &["mods/a-2.jar|a2|A", "mods/b.jar|b2|B", "mods/nuevo.jar|n|N", "mods/igual.jar|i|I"],
            &["mods/a-1.jar|a1|A", "mods/b.jar|b|B", "mods/viejo.jar|v|V", "mods/igual.jar|i|I", "mods/mio.jar|m"],
        );
        assert_eq!(puts(&c), ["mods/b.jar", "mods/a-2.jar", "mods/nuevo.jar"]);
        assert_eq!(takes(&c), ["mods/a-1.jar", "mods/b.jar", "mods/viejo.jar"]);
        assert_eq!((c.updated.len(), c.added.len(), c.removed.len()), (2, 1, 1));
        assert_eq!(c.own, ["mods/mio.jar"]);
        assert!(c.save.is_empty() && c.left_out.is_empty() && c.settings == 0);
    }

    #[test]
    fn removed_by_the_person_stay_out_and_disabled_stay_disabled() {
        let c = go(
            &["mods/a-1.jar|a1|A", "mods/b-1.jar|b1|B", "mods/c.jar|c"],
            &["mods/a-2.jar|a2|A", "mods/b-2.jar|b2|B", "mods/c.jar|c"],
            &["mods/b-1.jar.disabled|b1|B"],
        );
        assert_eq!(puts(&c), ["mods/b-2.jar.disabled"]);
        assert_eq!(takes(&c), ["mods/b-1.jar.disabled"]);
        assert_eq!(c.left_out.len(), 2);
    }

    #[test]
    fn a_mod_the_pack_ships_disabled_follows_the_pack_unless_changed() {
        let old = &["mods/a.jar.disabled|a1|A"];
        assert_eq!(puts(&go(old, &["mods/a.jar|a2|A"], &["mods/a.jar.disabled|a1|A"])), ["mods/a.jar"]);
        // La persona lo encendió: sigue encendido.
        assert_eq!(puts(&go(old, &["mods/a.jar.disabled|a2|A"], &["mods/a.jar|a1|A"])), ["mods/a.jar"]);
        // Nada que cambiar.
        assert_eq!(go(old, old, &["mods/a.jar|a1|A"]), Changes::default());
    }

    #[test]
    fn updated_by_the_person_goes_to_the_pack_version() {
        let c = go(&["mods/a-1.jar|a1|A"], &["mods/a-2.jar|a2|A"], &["mods/a-3.jar|a3|A"]);
        assert_eq!((puts(&c), takes(&c)), (vec!["mods/a-2.jar"], vec!["mods/a-3.jar"]));
        assert!(c.save.is_empty(), "se puede volver a bajar");
        // También si el pack no lo cambió: queda la versión que trae.
        let c = go(&["mods/a-1.jar|a1|A"], &["mods/a-1.jar|a1|A"], &["mods/a-3.jar|a3|A"]);
        assert_eq!((puts(&c), takes(&c)), (vec!["mods/a-1.jar"], vec!["mods/a-3.jar"]));
        // Y si el pack lo sacó, se va.
        assert_eq!(takes(&go(&["mods/a-1.jar|a1|A"], &[], &["mods/a-3.jar|a3|A"])), ["mods/a-3.jar"]);
    }

    #[test]
    fn a_mod_the_person_added_that_now_comes_in_the_pack_is_not_duplicated() {
        let c = go(&[], &["mods/a-2.jar|a2|A"], &["mods/a-1.jar.disabled|a1|A", "mods/a-1b.jar|a1b|A"]);
        assert_eq!(puts(&c), ["mods/a-2.jar.disabled"]);
        assert_eq!(takes(&c), ["mods/a-1.jar.disabled", "mods/a-1b.jar"]);
        assert!(c.own.is_empty());
        // Opcional sin elegir: se queda el de la persona.
        let c = go(&[], &["?mods/a-2.jar|a2|A"], &["mods/a-1.jar|a1|A"]);
        assert!(c.put.is_empty() && c.take.is_empty());
        assert_eq!(c.own, ["mods/a-1.jar"]);
    }

    #[test]
    fn a_hand_made_file_in_the_way_is_saved() {
        let c = go(&["mods/a.jar|a1"], &["mods/a.jar|a2"], &["mods/a.jar|mio"]);
        assert_eq!(c.save, ["mods/a.jar"]);
        assert_eq!(puts(&c), ["mods/a.jar"]);
    }

    #[test]
    fn optional_files() {
        let old = &["?mods/a.jar|a1|A", "?mods/b.jar|b1|B"];
        let new = &["?mods/a.jar|a2|A", "?mods/b.jar|b2|B", "?mods/c.jar|c|C"];
        let c = go(old, new, &["mods/a.jar|a1|A"]);
        assert_eq!(puts(&c), ["mods/a.jar"], "el elegido se actualiza");
        assert_eq!(c.optional.iter().map(|o| o.0.as_str()).collect::<Vec<_>>(), ["mods/b.jar", "mods/c.jar"]);
        assert!(c.left_out.is_empty());
        let c = diff(&pack(old), &pack(new), &HashSet::new(), &disk(&["mods/a.jar|a1|A"]), &["mods/c.jar".into()]);
        assert_eq!(puts(&c), ["mods/a.jar", "mods/c.jar"]);
        // Pasó a ser obligatorio: entra.
        assert_eq!(puts(&go(&["?mods/b.jar|b1|B"], &["mods/b.jar|b2|B"], &[])), ["mods/b.jar"]);
    }

    #[test]
    fn two_files_of_the_same_project_are_told_apart_by_name() {
        let old = &["resourcepacks/x claro.zip|c1|X", "resourcepacks/x oscuro.zip|o1|X"];
        let new = &["resourcepacks/x claro.zip|c2|X", "resourcepacks/x oscuro.zip|o2|X"];
        let c = go(old, new, &["resourcepacks/x claro.zip|c1|X"]);
        assert_eq!(puts(&c), ["resourcepacks/x claro.zip"]);
        assert_eq!(c.left_out.len(), 1);
    }

    #[test]
    fn packs_that_change_name_are_renamed_in_the_options() {
        let c = go(&["shaderpacks/s 1.zip|1|S"], &["shaderpacks/s 2.zip|2|S"], &["shaderpacks/s 1.zip|1|S"]);
        assert_eq!(c.renamed, [(Content::Shader, "s 1.zip".to_string(), "s 2.zip".to_string())]);
    }

    #[test]
    fn settings_change_only_where_the_author_changed_them() {
        let c = go(
            &["config/igual|1", "config/autor|1", "config/ambos|1", "config/borrado|1", "config/sale|1", "config/sale2|1"],
            &["config/igual|1", "config/autor|2", "config/ambos|2", "config/borrado|2", "config/nuevo|1", "config/choca|1"],
            &["config/igual|mio", "config/autor|1", "config/ambos|mio", "config/sale|1", "config/sale2|mio", "config/choca|mio"],
        );
        assert_eq!(puts(&c), ["config/ambos", "config/autor", "config/borrado", "config/choca", "config/nuevo"]);
        assert_eq!(takes(&c), ["config/ambos", "config/autor", "config/choca", "config/sale", "config/sale2"]);
        assert_eq!(c.save, ["config/ambos", "config/choca", "config/sale2"]);
        assert_eq!(c.settings, 7);
    }

    #[test]
    fn a_blocked_file_is_left_as_it_was() {
        let blocked = HashSet::from(["mods/a.jar".to_string(), "config/x".to_string()]);
        let c = diff(&pack(&["mods/a.jar|1", "config/x|1"]), &pack(&[]), &blocked, &disk(&["mods/a.jar|1", "config/x|1"]), &[]);
        assert!(c.take.is_empty() && c.own.is_empty());
    }

    #[test]
    fn worlds_and_options_are_never_touched() {
        for p in ["saves/Mundo/level.dat", "Saves/x", "options.txt", "servers.dat", "screenshots/a.png", "launcher-backup/1/x"] {
            assert!(protected(p), "{p}");
        }
        for p in ["config/options.txt", "mods/a.jar", "optionsof.txt"] {
            assert!(!protected(p), "{p}");
        }
        let plan = PackPlan { name: "p".into(), version_id: "1".into(), summary: None, minecraft: "1.21.4".into(), loader: None, files: vec![], blocked: vec![], unknown: vec![] };
        let o = |entry: &str, layer, path: &str, sha1: &str| Override { entry: entry.into(), layer, path: path.into(), sha1: sha1.into(), size: 1 };
        let i = items(&plan, &[o("client-overrides/config/x", 1, "config/x", "CLIENTE"), o("overrides/config/x", 0, "config/x", "base"), o("overrides/options.txt", 0, "options.txt", "o")]);
        assert_eq!(i.len(), 1);
        assert_eq!(i["config/x"].sha1, "cliente");
    }

    #[test]
    fn projects_in_urls_and_content() {
        assert_eq!(project_in_url("https://cdn.modrinth.com/data/P7dR8mSH/versions/abc/x.jar").as_deref(), Some("P7dR8mSH"));
        assert_eq!(project_in_url("https://github.com/data/x"), None);
        assert_eq!(content_of("mods/a.jar.disabled"), Some(Content::Mod));
        assert_eq!(content_of("mods/1.20/a.jar"), None);
        assert_eq!(content_of("shaderpacks/a.zip"), Some(Content::Shader));
        assert_eq!(content_of("shaderpacks/a.zip.txt"), None);
    }

    fn version(id: &str, mc: &str, kind: &str, date: &str) -> MrVersion {
        serde_json::from_value(serde_json::json!({
            "id": id, "project_id": "p", "version_number": id, "version_type": kind, "game_versions": [mc], "date_published": date,
            "files": [{ "url": "https://cdn.modrinth.com/data/p/x.mrpack", "filename": "x.mrpack", "hashes": { "sha1": "a".repeat(40) } }]
        }))
        .unwrap()
    }

    #[test]
    fn versions_offered() {
        let all = [
            version("a", "1.21.4", "release", "2026-01"),
            version("vieja", "1.21.4", "release", "2025-12"),
            version("b", "1.21.4", "release", "2026-02"),
            version("c", "26.3", "release", "2026-03"),
            version("arreglo", "1.21.4", "release", "2026-04"),
            version("atras", "1.20.1", "release", "2026-05"),
            version("beta", "26.4", "beta", "2026-06"),
        ];
        let n = newer(&all, "a", "1.21.4").unwrap();
        assert_eq!(n.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(), ["beta", "arreglo", "c", "b"]);
        assert_eq!(suggested(&n, "release").unwrap().id, "c");
        assert_eq!(suggested(&n, "beta").unwrap().id, "beta");
        assert!(newer(&all, "no-esta", "1.21.4").is_none());
        assert!(newer(&all, "beta", "26.4").unwrap().is_empty());
    }
}
