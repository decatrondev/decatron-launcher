//! Compara lo que arma el launcher con los archivos oficiales de Mojang de varias épocas
//! (guardados en tests/fixtures, sin red): bibliotecas, Java pedido y comando de arranque.

use launcher_core::args::{build, classpath, Account, LaunchInput};
use launcher_core::assets::AssetMode;
use launcher_core::java::{self, RuntimeIndex};
use launcher_core::layout::Layout;
use launcher_core::library::{resolve, LibRole};
use launcher_core::model::VersionJson;
use launcher_core::platform::{Arch, Os, Platform};
use launcher_core::rules::Features;
use std::path::PathBuf;

const ALL: &[&str] = &["26.3", "1.21.4", "1.16.5", "1.12.2", "1.8.9", "1.6.4", "1.5.2"];

fn load(id: &str) -> VersionJson {
    let p = format!("{}/tests/fixtures/{id}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}
fn linux() -> Platform {
    Platform { os: Os::Linux, arch: Arch::X64, os_version: "6.8.0".into() }
}
fn windows(v: &str) -> Platform {
    Platform { os: Os::Windows, arch: Arch::X64, os_version: v.into() }
}
fn account() -> Account {
    Account {
        name: "Jugador".into(),
        uuid: "00000000000000000000000000000001".into(),
        access_token: "TOKEN".into(),
        xuid: "0".into(),
        client_id: "CLIENTE".into(),
        user_type: "msa".into(),
    }
}
fn args_for(id: &str, p: &Platform, mode: AssetMode) -> Vec<String> {
    let l = Layout::new("/datos");
    let v = load(id);
    let acc = account();
    let f = Features::none();
    let input = LaunchInput {
        layout: &l,
        version: &v,
        platform: p,
        features: &f,
        java: PathBuf::from("/datos/runtime/x/bin/java"),
        game_dir: PathBuf::from("/datos").join("juego"),
        asset_mode: mode,
        account: &acc,
        launcher_name: "launcher",
        launcher_version: "0.1.0",
        resolution: None,
        server: None,
        user_jvm: None,
    };
    build(&input).args
}
/// Ruta esperada armada como la arma el sistema (en Windows con «\\»): «/datos» + partes.
fn path(parts: &[&str]) -> String {
    parts.iter().fold(PathBuf::from("/datos"), |p, x| p.join(x)).to_string_lossy().into_owned()
}
fn after<'a>(args: &'a [String], flag: &str) -> &'a str {
    let i = args.iter().position(|a| a == flag).unwrap_or_else(|| panic!("falta {flag}"));
    &args[i + 1]
}

#[test]
fn every_version_parses_and_leaves_no_placeholders() {
    for id in ALL {
        for p in [linux(), windows("10.0.19045")] {
            let args = args_for(id, &p, AssetMode::Normal);
            let left: Vec<_> = args.iter().filter(|a| a.contains("${")).collect();
            assert!(left.is_empty(), "{id} {:?}: quedaron sin reemplazar {left:?}", p.os);
            let v = load(id);
            assert!(args.contains(&v.main_class), "{id}: falta la clase principal");
            let cp = after(&args, "-cp");
            assert!(cp.ends_with(&format!("{id}.jar")), "{id}: el juego va al final del classpath");
            // Las versiones anteriores a 1.6 reciben el nombre suelto, sin «--username».
            assert!(args.contains(&"Jugador".to_string()), "{id}: falta el nombre");
        }
    }
}

#[test]
fn java_requested_by_each_version() {
    let req = |id| java::required(&load(id));
    assert_eq!(req("26.3").major, 25);
    assert_eq!(req("26.3").component, "java-runtime-epsilon");
    assert_eq!(req("1.21.4").major, 21);
    assert_eq!(req("1.16.5").component, "jre-legacy");
    // 1.6.4 no dice qué Java pide: se usa Java 8 como el launcher oficial.
    assert_eq!(req("1.6.4"), java::JavaReq { component: "jre-legacy".into(), major: 8 });
}

#[test]
fn java_index_has_what_versions_ask_for() {
    let p = format!("{}/tests/fixtures/java-all.json", env!("CARGO_MANIFEST_DIR"));
    let idx: RuntimeIndex = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    assert!(java::pick(&idx, "linux", "java-runtime-delta").is_some());
    assert!(java::pick(&idx, "windows-x64", "jre-legacy").is_some());
    // Linux de 32 bits no tiene Java 21: la app lo explica y pide elegir uno a mano.
    assert!(java::pick(&idx, "linux-i386", "java-runtime-delta").is_none());
}

#[test]
fn modern_natives_go_in_classpath_for_this_os_only() {
    let v = load("26.3");
    let libs = resolve(&v.libraries, &linux(), &Features::none());
    assert!(libs.iter().all(|l| l.role == LibRole::Classpath));
    assert!(libs.iter().any(|l| l.path.ends_with("lwjgl-3.4.3-natives-linux.jar")));
    assert!(!libs.iter().any(|l| l.path.contains("natives-windows") || l.path.contains("natives-macos")));
    assert!(!libs.iter().any(|l| l.path.contains("java-objc-bridge")), "solo macOS");

    let win = resolve(&v.libraries, &windows("10.0.19045"), &Features::none());
    assert!(win.iter().any(|l| l.path.ends_with("lwjgl-3.4.3-natives-windows.jar")));
    assert!(!win.iter().any(|l| l.path.contains("natives-linux")));
}

#[test]
fn old_natives_are_extracted_not_in_classpath() {
    let v = load("1.12.2");
    let libs = resolve(&v.libraries, &linux(), &Features::none());
    let natives: Vec<_> = libs.iter().filter(|l| matches!(l.role, LibRole::Native { .. })).collect();
    assert!(natives.iter().any(|l| l.path.ends_with("lwjgl-platform-2.9.4-nightly-20150209-natives-linux.jar")));
    assert!(natives.iter().any(|l| l.path.ends_with("text2speech-1.10.3-natives-linux.jar")));
    assert!(natives.iter().all(|l| matches!(&l.role, LibRole::Native { exclude } if exclude == &vec!["META-INF/".to_string()])));
    // La versión de LWJGL para macOS no entra en Linux.
    assert!(!libs.iter().any(|l| l.path.contains("2.9.2-nightly")));
    let cp = classpath(&Layout::new("/d"), &v, &linux(), &Features::none());
    assert!(!cp.iter().any(|p| p.to_string_lossy().contains("natives-linux")));
}

#[test]
fn modern_command_matches_the_official_file() {
    let a = args_for("26.3", &linux(), AssetMode::Normal);
    assert!(a.contains(&format!("-Djava.library.path={}/java", path(&["versions", "26.3", "natives"]))));
    assert!(a.contains(&format!("-Dlog4j.configurationFile={}", path(&["assets", "log_configs", "client-1.21.2.xml"]))));
    assert_eq!(after(&a, "--assetIndex"), "34");
    assert_eq!(after(&a, "--assetsDir"), path(&["assets"]));
    assert_eq!(after(&a, "--gameDir"), path(&["juego"]));
    assert_eq!(after(&a, "--versionType"), "release");
    assert!(!a.contains(&"--demo".to_string()), "sin modo demo");
    assert!(!a.contains(&"--width".to_string()), "sin resolución propia");
    assert!(!a.iter().any(|x| x.contains("HeapDumpPath")), "eso es solo de Windows");
    // Memoria que sugiere Mojang, y ZGC en Linux.
    assert!(a.contains(&"-Xmx4G".to_string()) && a.contains(&"-XX:+UseZGC".to_string()));
    // Orden: Java, clase principal, juego.
    let main = a.iter().position(|x| x == "net.minecraft.client.main.Main").unwrap();
    assert!(a.iter().position(|x| x == "-cp").unwrap() < main);
    assert!(a.iter().position(|x| x == "--username").unwrap() > main);
}

#[test]
fn windows_version_picks_the_garbage_collector() {
    let new = args_for("26.3", &windows("10.0.19045"), AssetMode::Normal);
    assert!(new.contains(&"-XX:+UseZGC".to_string()) && !new.contains(&"-XX:+UseG1GC".to_string()));
    assert!(new.iter().any(|x| x.contains("HeapDumpPath")));
    let old = args_for("26.3", &windows("10.0.10240"), AssetMode::Normal);
    assert!(old.contains(&"-XX:+UseG1GC".to_string()) && !old.contains(&"-XX:+UseZGC".to_string()));
    let sep = after(&new, "-cp");
    assert!(sep.contains(';'), "en Windows el classpath se separa con «;»");
}

#[test]
fn legacy_command_1_12_2() {
    let a = args_for("1.12.2", &linux(), AssetMode::Normal);
    assert!(a.contains(&format!("-Djava.library.path={}", path(&["versions", "1.12.2", "natives"]))));
    assert_eq!(after(&a, "--userType"), "msa");
    assert_eq!(after(&a, "--assetIndex"), "1.12");
    assert!(a.contains(&"-Xmx2G".to_string()), "memoria por defecto si Mojang no sugiere");
}

#[test]
fn very_old_versions_use_legacy_assets_and_session() {
    let a = args_for("1.6.4", &linux(), AssetMode::Virtual);
    assert_eq!(after(&a, "--session"), "token:TOKEN:00000000000000000000000000000001");
    assert_eq!(after(&a, "--assetsDir"), path(&["assets", "virtual", "legacy"]));

    let b = args_for("1.5.2", &linux(), AssetMode::MapToResources);
    assert_eq!(after(&b, "--assetsDir"), path(&["juego", "resources"]));
    assert!(b.contains(&"net.minecraft.launchwrapper.Launch".to_string()));
}

#[test]
fn user_jvm_replaces_the_suggestion() {
    let l = Layout::new("/d");
    let v = load("26.3");
    let acc = account();
    let f = Features::none().with("has_custom_resolution");
    let p = linux();
    let a = build(&LaunchInput {
        layout: &l,
        version: &v,
        platform: &p,
        features: &f,
        java: "/j".into(),
        game_dir: "/g".into(),
        asset_mode: AssetMode::Normal,
        account: &acc,
        launcher_name: "l",
        launcher_version: "1",
        resolution: Some((1920, 1080)),
        server: None,
        user_jvm: Some(vec!["-Xmx6G".into()]),
    })
    .args;
    assert_eq!(a[0], "-Xmx6G");
    assert!(!a.contains(&"-Xmx4G".to_string()));
    assert_eq!(after(&a, "--width"), "1920");
}

#[test]
fn instance_memory_keeps_mojang_options() {
    use launcher_core::instance::{suggested_jvm, suggested_max_mb, user_jvm, Memory};
    let v = load("26.3");
    let sug = suggested_jvm(&v, &linux());
    assert!(sug.contains(&"-XX:+UseZGC".to_string()));
    assert_eq!(suggested_max_mb(&sug), 4096);
    let a = user_jvm(Memory::Fixed { mb: 6144 }, &["-Dx=1".into()], &sug).unwrap();
    assert!(a.contains(&"-XX:+UseZGC".to_string()));
    assert!(!a.iter().any(|x| x.starts_with("-Xms") || x == "-Xmx4G"));
    assert_eq!(&a[a.len() - 2..], &["-Xmx6144M".to_string(), "-Dx=1".to_string()]);
    // Una versión vieja no sugiere nada: 2 GB.
    assert_eq!(suggested_max_mb(&suggested_jvm(&load("1.12.2"), &linux())), 2048);
}

#[test]
fn entrar_directo_a_un_servidor() {
    let with = |id: &str, server: Option<&str>| {
        let (l, v, acc, f, p) = (Layout::new("/d"), load(id), account(), Features::none(), linux());
        build(&LaunchInput {
            layout: &l, version: &v, platform: &p, features: &f, java: "/j".into(), game_dir: "/g".into(), asset_mode: AssetMode::Normal,
            account: &acc, launcher_name: "l", launcher_version: "1", resolution: None, server, user_jvm: None,
        })
        .args
    };
    for id in ["26.3", "1.21.4"] {
        let a = with(id, Some("play.ejemplo.net:25570"));
        assert_eq!(after(&a, "--quickPlayMultiplayer"), "play.ejemplo.net:25570");
        assert!(!a.contains(&"--server".to_string()));
    }
    for id in ["1.16.5", "1.12.2", "1.8.9"] {
        let a = with(id, Some("play.ejemplo.net:25570"));
        assert_eq!((after(&a, "--server"), after(&a, "--port")), ("play.ejemplo.net", "25570"));
    }
    for (id, server) in [("26.3", None), ("1.12.2", None), ("26.3", Some("--demo")), ("1.12.2", Some("a b"))] {
        let a = with(id, server);
        assert!(!a.iter().any(|x| x == "--quickPlayMultiplayer" || x == "--server" || x == "--demo"), "{id}");
    }
}
