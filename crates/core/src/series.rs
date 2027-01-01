//! Reglas de una instancia de una serie de Decatron: qué le falta para estar igual que la serie, y la
//! dirección del servidor.

use crate::instance::{InstanceConfig, NAME_MAX};
use crate::loader::LoaderKind;

/// Lo que pide la serie.
#[derive(Clone, Copy, Debug)]
pub struct Wanted<'a> {
    pub minecraft: &'a str,
    pub loader: Option<LoaderKind>,
    /// Proyecto y versión de Modrinth. Con modpack, él decide Minecraft y el loader.
    pub pack: Option<(&'a str, &'a str)>,
    /// La serie tiene su aspecto dentro de Minecraft: sin mods, hace falta Fabric para verlo.
    pub look: bool,
}

/// Dónde funciona el mod que dibuja el aspecto de la serie.
pub fn look_works(minecraft: &str, loader: LoaderKind) -> bool {
    match loader {
        LoaderKind::Fabric => matches!(minecraft, "1.20.1" | "1.21.1" | "26.4.1"),
        LoaderKind::NeoForge => matches!(minecraft, "1.21.1" | "26.4.1"),
        LoaderKind::Forge => minecraft == "1.20.1",
        LoaderKind::Quilt => false,
    }
}

impl Wanted<'_> {
    /// Una serie sin mods que necesita Fabric solo para mostrar su aspecto.
    pub fn fabric_for_look(&self) -> bool {
        self.look && self.loader.is_none() && self.pack.is_none() && look_works(self.minecraft, LoaderKind::Fabric)
    }
}

/// Lista para jugar, pero sin el Fabric que muestra el aspecto: se agrega al jugar.
pub fn lacks_fabric(have: &InstanceConfig, w: Wanted) -> bool {
    w.fabric_for_look() && have.version == w.minecraft && have.pack.is_none() && have.loader.is_none()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Ready,
    /// El mismo modpack en otra versión.
    UpdatePack,
    /// Sin modpack: otra versión de Minecraft u otro loader.
    ChangeVersion,
    /// Otro modpack, o pasó de tener uno a no tenerlo: hace falta otra instancia.
    New,
}

pub fn step(have: &InstanceConfig, w: Wanted) -> Step {
    let ids = have.pack.as_ref().map(|p| (p.project_id.as_deref(), p.version_id.as_deref()));
    match (ids, w.pack) {
        (Some((Some(p), Some(v))), Some((wp, wv))) if p == wp => if v == wv { Step::Ready } else { Step::UpdatePack },
        (None, None) if have.version == w.minecraft => match have.loader.as_ref().map(|l| l.kind) {
            // Fabric solo no cambia el juego: se queda aunque la serie apague su aspecto.
            Some(LoaderKind::Fabric) if w.loader.is_none() => Step::Ready,
            None if w.fabric_for_look() => Step::ChangeVersion,
            l if l == w.loader => Step::Ready,
            _ => Step::ChangeVersion,
        },
        (None, None) => Step::ChangeVersion,
        _ => Step::New,
    }
}

/// Nombre de la instancia: el de la serie, recortado a lo que entra.
pub fn instance_name(series: &str) -> String {
    let short: String = series.chars().filter(|c| !c.is_control()).take(NAME_MAX).collect();
    short.trim().to_string()
}

/// Separa «servidor:puerto». `None` si no tiene forma de dirección (no se le pasa al juego).
pub fn server(address: &str) -> Option<(&str, u16)> {
    let a = address.trim();
    let (host, port) = match a.strip_prefix('[') {
        Some(rest) => {
            let (h, after) = rest.split_once(']')?;
            (h, if after.is_empty() { None } else { Some(after.strip_prefix(':')?) })
        }
        None => match a.split_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (a, None),
        },
    };
    let v6 = a.starts_with('[');
    let good = !host.is_empty() && host.len() <= 253 && !host.starts_with('-') && host.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_') || (v6 && c == ':'));
    let port = port.map_or(Some(25565), |p| p.parse().ok().filter(|p| *p > 0))?;
    good.then_some((host, port))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::PackOrigin;
    use crate::loader::LoaderRef;

    fn have(version: &str, loader: Option<LoaderKind>, pack: Option<(&str, &str)>) -> InstanceConfig {
        InstanceConfig {
            format: 1, name: "x".into(), version: version.into(), created: 0, options: Default::default(), series: None,
            loader: loader.map(|kind| LoaderRef { kind, version: "1".into() }),
            pack: pack.map(|(p, v)| PackOrigin { source: "modrinth".into(), name: "x".into(), version: None, project_id: Some(p.into()), version_id: Some(v.into()) }),
        }
    }

    #[test]
    fn que_le_falta_a_la_instancia() {
        let f = Some(LoaderKind::Fabric);
        let pack = Wanted { minecraft: "26.3", loader: f, pack: Some(("p", "v2")), look: false };
        // Con modpack no importa qué Minecraft anuncia la serie: manda el modpack.
        assert_eq!(step(&have("26.2", f, Some(("p", "v2"))), pack), Step::Ready);
        assert_eq!(step(&have("26.3", f, Some(("p", "v1"))), pack), Step::UpdatePack);
        assert_eq!(step(&have("26.3", f, Some(("otro", "v2"))), pack), Step::New);
        assert_eq!(step(&have("26.3", f, None), pack), Step::New);
        let plain = Wanted { minecraft: "26.3", loader: None, pack: None, look: false };
        assert_eq!(step(&have("26.3", None, None), plain), Step::Ready);
        assert_eq!(step(&have("26.2", None, None), plain), Step::ChangeVersion);
        assert_eq!(step(&have("26.3", f, None), plain), Step::Ready);
        assert_eq!(step(&have("26.3", Some(LoaderKind::Quilt), None), plain), Step::ChangeVersion);
        assert_eq!(step(&have("26.3", None, Some(("p", "v2"))), plain), Step::New);
    }

    #[test]
    fn fabric_para_el_aspecto() {
        let f = Some(LoaderKind::Fabric);
        let w = Wanted { minecraft: "26.4.1", loader: None, pack: None, look: true };
        assert_eq!(step(&have("26.4.1", None, None), w), Step::ChangeVersion);
        assert_eq!(step(&have("26.4.1", f, None), w), Step::Ready);
        // Sin aspecto, o donde el mod no funciona, se juega sin Fabric.
        assert_eq!(step(&have("26.4.1", None, None), Wanted { look: false, ..w }), Step::Ready);
        assert_eq!(step(&have("26.3", None, None), Wanted { minecraft: "26.3", ..w }), Step::Ready);
        assert!(lacks_fabric(&have("26.4.1", None, None), w));
        assert!(!lacks_fabric(&have("26.4.1", None, None), Wanted { look: false, ..w }));
        assert!(!lacks_fabric(&have("26.3", None, None), w));
        // Una serie con su propio loader no cambia.
        assert!(!Wanted { loader: Some(LoaderKind::NeoForge), ..w }.fabric_for_look());
    }

    #[test]
    fn direcciones() {
        assert_eq!(server(" play.ejemplo.net "), Some(("play.ejemplo.net", 25565)));
        assert_eq!(server("10.0.0.1:25570"), Some(("10.0.0.1", 25570)));
        assert_eq!(server("[2001:db8::1]:7"), Some(("2001:db8::1", 7)));
        assert_eq!(server("[2001:db8::1]"), Some(("2001:db8::1", 25565)));
        for bad in ["", ":1", "--demo", "a b", "a:0", "a:99999", "a:x", "a/b", "[::1", "[::1]x", "a:1:2"] {
            assert_eq!(server(bad), None, "{bad}");
        }
    }

    #[test]
    fn nombre_que_entra() {
        assert_eq!(instance_name(&"ñ".repeat(80)).chars().count(), NAME_MAX);
        assert_eq!(instance_name(" Deca\n "), "Deca");
    }
}
