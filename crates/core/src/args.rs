//! Arma el comando completo para abrir el juego. No lo ejecuta: eso necesita una cuenta real (fase L7).

use crate::assets::AssetMode;
use crate::layout::Layout;
use crate::library::{self, LibRole};
use crate::model::{Arg, VersionJson};
use crate::platform::{Os, Platform};
use crate::rules::{allowed, Features};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Datos de la cuenta con la que se juega.
#[derive(Clone, Debug)]
pub struct Account {
    pub name: String,
    pub uuid: String,
    pub access_token: String,
    pub xuid: String,
    pub client_id: String,
    /// «msa» para cuentas de Microsoft.
    pub user_type: String,
}

#[derive(Clone, Debug)]
pub struct LaunchInput<'a> {
    pub layout: &'a Layout,
    pub version: &'a VersionJson,
    pub platform: &'a Platform,
    pub features: &'a Features,
    pub java: PathBuf,
    /// Carpeta del juego (mundos, ajustes, mods). En L2 será la de la instancia.
    pub game_dir: PathBuf,
    pub asset_mode: AssetMode,
    pub account: &'a Account,
    pub launcher_name: &'a str,
    pub launcher_version: &'a str,
    pub resolution: Option<(u32, u32)>,
    /// Servidor al que se entra directo al abrir («servidor:puerto»).
    pub server: Option<&'a str>,
    /// Argumentos de Java propios de la persona. `None`: los que sugiere Mojang (o -Xmx2G si no sugiere nada).
    pub user_jvm: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
}

/// Memoria por defecto cuando la versión no sugiere nada (la misma del launcher oficial).
pub const DEFAULT_JVM: &[&str] = &["-Xmx2G"];

/// Rutas del classpath: bibliotecas que aplican y, al final, el juego.
pub fn classpath(l: &Layout, v: &VersionJson, p: &Platform, f: &Features) -> Vec<PathBuf> {
    let mut cp: Vec<PathBuf> = library::resolve(&v.libraries, p, f)
        .into_iter()
        .filter(|lib| lib.role == LibRole::Classpath)
        .map(|lib| l.library(&lib.path))
        .collect();
    cp.push(l.version_jar(v.jar.as_deref().unwrap_or(&v.id)));
    cp
}

/// Versión con argumentos en un solo texto (hasta 1.12). Un loader puede sumarle argumentos en lista
/// (`arguments.jvm`), que van después de los de siempre.
fn is_legacy(v: &VersionJson) -> bool {
    v.minecraft_arguments.is_some() && v.arguments.as_ref().is_none_or(|a| a.game.is_empty())
}

/// Desde 1.20 el juego trae su argumento para entrar directo a un servidor.
const QUICK_PLAY: &str = "is_quick_play_multiplayer";

fn has_quick_play(v: &VersionJson) -> bool {
    let of = |a: &Arg| matches!(a, Arg::Ruled { rules, .. } if rules.iter().any(|r| r.features.as_ref().is_some_and(|f| f.contains_key(QUICK_PLAY))));
    v.arguments.as_ref().is_some_and(|a| a.game.iter().any(of))
}

/// Carpeta de recursos que reciben las versiones antiguas en `${game_assets}`.
pub fn game_assets_dir(l: &Layout, mode: AssetMode, game_dir: &Path) -> PathBuf {
    match mode {
        AssetMode::MapToResources => game_dir.join("resources"),
        _ => l.virtual_legacy(),
    }
}

/// Forge (1.17 a 1.20.1) y NeoForge cargan su propio Minecraft y piden saltarse el original, que en el launcher oficial se llama
/// como la versión del loader. Aquí conserva su nombre: sin decírselo, el juego se cierra al abrir en cuanto hay un mod.
fn skip_client(arg: String, jar: &str) -> String {
    match arg.strip_prefix("-DignoreList=") {
        Some(list) if !list.split(',').any(|x| x == jar) => format!("{arg},{jar}"),
        _ => arg,
    }
}

pub fn build(i: &LaunchInput) -> LaunchCommand {
    let l = i.layout;
    let v = i.version;
    let p = i.platform;
    let path = |p: &Path| p.to_string_lossy().into_owned();
    let cp: Vec<String> = classpath(l, v, p, i.features).iter().map(|x| path(x)).collect();
    let (width, height) = i.resolution.unwrap_or((854, 480));

    let mut vars: HashMap<&str, String> = HashMap::new();
    vars.insert("auth_player_name", i.account.name.clone());
    vars.insert("version_name", v.id.clone());
    vars.insert("game_directory", path(&i.game_dir));
    vars.insert("assets_root", path(&l.assets_dir()));
    vars.insert("game_assets", path(&game_assets_dir(l, i.asset_mode, &i.game_dir)));
    vars.insert("assets_index_name", v.asset_index.id.clone());
    vars.insert("auth_uuid", i.account.uuid.clone());
    vars.insert("auth_access_token", i.account.access_token.clone());
    vars.insert("auth_session", format!("token:{}:{}", i.account.access_token, i.account.uuid));
    vars.insert("auth_xuid", i.account.xuid.clone());
    vars.insert("clientid", i.account.client_id.clone());
    vars.insert("user_type", i.account.user_type.clone());
    vars.insert("user_properties", "{}".into());
    vars.insert("version_type", v.kind.as_str().into());
    vars.insert("natives_directory", path(&l.natives_dir(&v.id)));
    vars.insert("library_directory", path(&l.libraries_dir()));
    vars.insert("classpath_separator", p.classpath_separator().into());
    vars.insert("launcher_name", i.launcher_name.into());
    vars.insert("launcher_version", i.launcher_version.into());
    vars.insert("classpath", cp.join(p.classpath_separator()));
    vars.insert("resolution_width", width.to_string());
    vars.insert("resolution_height", height.to_string());

    let mut features = i.features.clone();
    let server = i.server.and_then(crate::series::server);
    let quick_play = has_quick_play(v);
    if let (Some(address), Some(_), true) = (i.server, server, quick_play) {
        vars.insert("quickPlayMultiplayer", address.trim().into());
        features = features.with(QUICK_PLAY);
    }

    let sub = |s: &str| substitute(s, &vars);
    let mut args: Vec<String> = Vec::new();

    // 1. Memoria y ajustes de Java: los de la persona, si no los que sugiere Mojang.
    match &i.user_jvm {
        Some(user) => args.extend(user.iter().cloned()),
        None => {
            let suggested = v.arguments.as_ref().map(|a| expand(&a.default_user_jvm, p, i.features)).unwrap_or_default();
            if suggested.is_empty() {
                args.extend(DEFAULT_JVM.iter().map(|s| s.to_string()));
            } else {
                args.extend(suggested);
            }
        }
    }

    // 2. Argumentos de Java de la versión (y los que suma el loader).
    let legacy = is_legacy(v);
    if legacy || v.arguments.as_ref().is_none_or(|a| a.jvm.is_empty()) {
        args.extend(legacy_jvm(p).iter().map(|s| sub(s)));
    }
    if let Some(a) = v.arguments.as_ref().filter(|a| !a.jvm.is_empty()) {
        let jar = l.version_jar(v.jar.as_deref().unwrap_or(&v.id)).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        args.extend(expand(&a.jvm, p, i.features).iter().map(|s| skip_client(sub(s), &jar)));
    }

    // 3. Configuración de registros (log4j).
    if let Some(log) = v.logging.as_ref().and_then(|g| g.client.as_ref()) {
        let file = path(&l.log_config(&log.file.id));
        args.push(log.argument.replace("${path}", &file));
    }

    // 4. Clase principal y argumentos del juego.
    args.push(v.main_class.clone());
    match (&v.arguments, &v.minecraft_arguments) {
        (Some(a), _) if !a.game.is_empty() => args.extend(expand(&a.game, p, &features).iter().map(|s| sub(s))),
        (_, Some(old)) => args.extend(old.split_whitespace().map(sub)),
        _ => {}
    }
    if legacy && i.features.has("has_custom_resolution") {
        args.extend(["--width".into(), width.to_string(), "--height".into(), height.to_string()]);
    }

    if let (Some((host, port)), false) = (server, quick_play) {
        args.extend(["--server".into(), host.into(), "--port".into(), port.to_string()]);
    }

    LaunchCommand { program: i.java.clone(), args, cwd: i.game_dir.clone() }
}

/// Suma argumentos de Java y del juego después de los demás: si uno de Java se repite, vale el último.
pub fn add(c: &mut LaunchCommand, main_class: &str, jvm: &[String], game: &[String]) {
    let at = c.args.iter().position(|a| a == main_class).unwrap_or(0);
    c.args.splice(at..at, jvm.iter().cloned());
    c.args.extend_from_slice(game);
}

/// Lo que agrega el launcher oficial a las versiones sin `arguments.jvm` (hasta 1.12).
fn legacy_jvm(p: &Platform) -> Vec<String> {
    let mut a = Vec::new();
    match p.os {
        Os::Windows => a.push("-XX:HeapDumpPath=MojangTricksIntelDriversForPerformance_javaw.exe_minecraft.exe.heapdump".into()),
        Os::Macos => a.push("-XstartOnFirstThread".into()),
        Os::Linux => {}
    }
    if p.arch_bits() == "32" {
        a.push("-Xss1M".into());
    }
    a.extend([
        "-Djava.library.path=${natives_directory}".into(),
        "-Dminecraft.launcher.brand=${launcher_name}".into(),
        "-Dminecraft.launcher.version=${launcher_version}".into(),
        "-cp".into(),
        "${classpath}".into(),
    ]);
    a
}

/// Aplica las reglas y aplana la lista.
pub fn expand(list: &[Arg], p: &Platform, f: &Features) -> Vec<String> {
    let mut out = Vec::new();
    for a in list {
        match a {
            Arg::Plain(s) => out.push(s.clone()),
            Arg::Ruled { rules, value } => {
                if allowed(rules, p, f) {
                    out.extend(value.values().into_iter().map(String::from));
                }
            }
        }
    }
    out
}

/// Cambia cada `${clave}` conocida por su valor; las desconocidas quedan igual.
pub fn substitute(s: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after.find('}') {
            Some(end) => {
                let key = &after[..end];
                match vars.get(key) {
                    Some(v) => out.push_str(v),
                    None => out.push_str(&rest[start..start + 2 + end + 1]),
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_de_mas_van_al_final_de_cada_lado() {
        let s = |l: &[&str]| l.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let mut c = LaunchCommand { program: "java".into(), args: s(&["-Da=1", "Main", "--x"]), cwd: "/".into() };
        add(&mut c, "Main", &s(&["-Da=2", "-Db=3"]), &s(&["--y", "1"]));
        assert_eq!(c.args, s(&["-Da=1", "-Da=2", "-Db=3", "Main", "--x", "--y", "1"]));
    }

    #[test]
    fn forge_se_salta_el_minecraft_original() {
        assert_eq!(skip_client("-DignoreList=asm,forge-1.jar".into(), "1.20.1.jar"), "-DignoreList=asm,forge-1.jar,1.20.1.jar");
        assert_eq!(skip_client("-DignoreList=asm,1.20.1.jar".into(), "1.20.1.jar"), "-DignoreList=asm,1.20.1.jar");
        assert_eq!(skip_client("-Dotro=asm".into(), "1.20.1.jar"), "-Dotro=asm");
    }

    #[test]
    fn substitution() {
        let mut v = HashMap::new();
        v.insert("a", "1".to_string());
        assert_eq!(substitute("x=${a};${b}", &v), "x=1;${b}");
        assert_eq!(substitute("${a}${a}", &v), "11");
        assert_eq!(substitute("sin cierre ${a", &v), "sin cierre ${a");
    }
}
