//! Junta los archivos oficiales de cada loader (guardados en tests/fixtures/loaders, sin red) con los de
//! Mojang y revisa el comando armado: clase principal, classpath, argumentos y bibliotecas repetidas.
//! También planea los procesadores de Forge y NeoForge con sus instaladores reales.

use launcher_core::args::{build, classpath, Account, LaunchInput};
use launcher_core::assets::AssetMode;
use launcher_core::forge::{self, InstallProfile, ProcessorEnv};
use launcher_core::layout::Layout;
use launcher_core::library::resolve;
use launcher_core::loader::{library_key, merge, LoaderKind, LoaderRef, PartialVersion};
use launcher_core::model::VersionJson;
use launcher_core::platform::{Arch, Os, Platform};
use launcher_core::rules::Features;
use std::collections::BTreeSet;
use std::path::PathBuf;

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
fn vanilla(id: &str) -> VersionJson {
    serde_json::from_str(&fixture(&format!("{id}.json"))).unwrap()
}
fn child(name: &str) -> PartialVersion {
    serde_json::from_str(&fixture(&format!("loaders/{name}"))).unwrap()
}
fn profile(name: &str) -> InstallProfile {
    serde_json::from_str(&fixture(&format!("loaders/{name}"))).unwrap()
}
fn linux() -> Platform {
    Platform { os: Os::Linux, arch: Arch::X64, os_version: "6.8.0".into() }
}
fn windows() -> Platform {
    Platform { os: Os::Windows, arch: Arch::X64, os_version: "10.0.19045".into() }
}
fn path(parts: &[&str]) -> String {
    parts.iter().fold(PathBuf::from("/datos"), |p, x| p.join(x)).to_string_lossy().into_owned()
}

fn args(v: &VersionJson, p: &Platform) -> Vec<String> {
    let l = Layout::new("/datos");
    let acc = Account {
        name: "Jugador".into(),
        uuid: "0".into(),
        access_token: "T".into(),
        xuid: "0".into(),
        client_id: "C".into(),
        user_type: "msa".into(),
    };
    build(&LaunchInput {
        layout: &l,
        version: v,
        platform: p,
        features: &Features::none(),
        java: PathBuf::from("/java"),
        game_dir: PathBuf::from("/datos").join("juego"),
        asset_mode: AssetMode::Normal,
        account: &acc,
        launcher_name: "launcher",
        launcher_version: "0",
        resolution: None,
        server: None,
        user_jvm: None,
    })
    .args
}
fn after<'a>(a: &'a [String], flag: &str) -> &'a str {
    &a[a.iter().position(|x| x == flag).unwrap_or_else(|| panic!("falta {flag}")) + 1]
}
fn no_placeholders(a: &[String]) {
    let left: Vec<_> = a.iter().filter(|x| x.contains("${")).collect();
    assert!(left.is_empty(), "quedaron sin reemplazar: {left:?}");
}
/// En el classpath no puede haber dos versiones de la misma biblioteca.
fn no_duplicate_libraries(v: &VersionJson, p: &Platform) {
    let mut seen = BTreeSet::new();
    for lib in resolve(&v.libraries, p, &Features::none()) {
        // «grupo/nombre/versión/nombre-versión-clasificador.ext» → «grupo/nombre|nombre-clasificador.ext».
        let segs: Vec<&str> = lib.path.split('/').collect();
        let n = segs.len();
        let key = format!("{}|{}", segs[..n - 2].join("/"), segs[n - 1].replacen(&format!("-{}", segs[n - 2]), "", 1));
        assert!(seen.insert(key), "biblioteca repetida: {}", lib.path);
    }
}

#[test]
fn fabric_on_1_21_4() {
    let c = child("fabric-0.16.10-1.21.4.json");
    assert_eq!(c.id, LoaderRef { kind: LoaderKind::Fabric, version: "0.16.10".into() }.profile_id("1.21.4"));
    let v = merge(&vanilla("1.21.4"), &c);
    for p in [linux(), windows()] {
        let a = args(&v, &p);
        no_placeholders(&a);
        assert!(a.contains(&"net.fabricmc.loader.impl.launch.knot.KnotClient".to_string()));
        assert!(!a.contains(&"net.minecraft.client.main.Main".to_string()));
        // El argumento con espacios va entero, y después de los de Mojang (que ponen -cp).
        let emu = a.iter().position(|x| x == "-DFabricMcEmu= net.minecraft.client.main.Main ").expect("FabricMcEmu");
        assert!(a.iter().position(|x| x == "-cp").unwrap() < emu);
        let cp = after(&a, "-cp");
        assert!(cp.contains("fabric-loader-0.16.10.jar") && cp.contains("intermediary-1.21.4.jar"));
        // El juego de Mojang al final: el del loader no tiene .jar propio.
        assert!(cp.ends_with(&path(&["versions", "1.21.4", "1.21.4.jar"])));
        assert_eq!(after(&a, "--version"), "fabric-loader-0.16.10-1.21.4");
        // La configuración de registros de Mojang sigue (Fabric no la cambia).
        assert!(a.iter().any(|x| x.starts_with("-Dlog4j.configurationFile=")));
        no_duplicate_libraries(&v, &p);
    }
    // Java: el que pide Minecraft.
    assert_eq!(v.java_version.as_ref().unwrap().major_version, 21);
    // Las bibliotecas con huella suelta (formato de Fabric) se bajan verificadas.
    let libs = resolve(&v.libraries, &linux(), &Features::none());
    let asm = libs.iter().find(|l| l.path.ends_with("asm-9.7.1.jar")).unwrap();
    assert_eq!(asm.sha1.as_deref(), Some("f0ed132a49244b042cd0e15702ab9f2ce3cc8436"));
    assert_eq!(asm.url, "https://maven.fabricmc.net/org/ow2/asm/asm/9.7.1/asm-9.7.1.jar");
}

#[test]
fn quilt_on_1_21_4() {
    let v = merge(&vanilla("1.21.4"), &child("quilt-0.29.2-1.21.4.json"));
    let a = args(&v, &linux());
    no_placeholders(&a);
    assert!(a.contains(&"org.quiltmc.loader.impl.launch.knot.KnotClient".to_string()));
    let cp = after(&a, "-cp");
    assert!(cp.contains("quilt-loader-0.29.2.jar") && cp.contains("hashed-1.21.4.jar") && cp.contains("intermediary-1.21.4.jar"));
    no_duplicate_libraries(&v, &linux());
}

#[test]
fn old_forge_1_7_10() {
    let p = profile("forge-1.7.10-install_profile.json");
    assert!(p.is_legacy());
    assert_eq!(p.minecraft(), Some("1.7.10"));
    let mut c = p.version_info.clone().unwrap();
    c.id = "forge-1.7.10-10.13.4.1614-1.7.10".into();
    let v = merge(&vanilla("1.7.10"), &c);
    let a = args(&v, &linux());
    no_placeholders(&a);
    assert!(a.contains(&"net.minecraft.launchwrapper.Launch".to_string()));
    assert_eq!(after(&a, "--tweakClass"), "cpw.mods.fml.common.launcher.FMLTweaker");
    // Formato viejo: argumentos de Java de siempre, sin repetir el classpath.
    assert_eq!(a.iter().filter(|x| *x == "-cp").count(), 1);
    let cp = after(&a, "-cp");
    assert!(cp.contains("forge-1.7.10-10.13.4.1614-1.7.10.jar"));
    assert!(cp.contains("launchwrapper-1.12.jar") && cp.contains("scala-library-2.11.1.jar"));
    assert!(cp.ends_with(&path(&["versions", "1.7.10", "1.7.10.jar"])));
    // Java 8, como pide 1.7.10.
    assert_eq!(launcher_core::java::required(&v).major, 8);
    // guava: Forge pide la 17.0 y Mojang la 15.0; queda solo la de Forge.
    let libs = resolve(&v.libraries, &linux(), &Features::none());
    let guava: Vec<_> = libs.iter().filter(|l| l.path.contains("/guava/")).collect();
    assert_eq!(guava.len(), 1, "{guava:?}");
    assert!(guava[0].path.ends_with("guava-17.0.jar"));
    // jopt-simple 4.5: los dos piden la misma; Forge no dice de dónde bajarla y Mojang sí (con huella).
    let jopt = libs.iter().find(|l| l.path.contains("jopt-simple")).unwrap();
    assert!(jopt.sha1.is_some() && jopt.url.starts_with("https://libraries.minecraft.net/"));
    // Las nativas de LWJGL vienen de Mojang (formato viejo, se descomprimen).
    assert!(libs.iter().any(|l| l.path.contains("lwjgl-platform") && matches!(l.role, launcher_core::library::LibRole::Native { .. })));
}

#[test]
fn forge_1_12_2() {
    let p = profile("forge-1.12.2-install_profile.json");
    assert!(!p.is_legacy());
    assert_eq!(p.version_entry().as_deref(), Some("version.json"));
    assert!(p.processors.is_empty());
    let mut c = child("forge-1.12.2-version.json");
    c.id = "forge-1.12.2-14.23.5.2859".into();
    let v = merge(&vanilla("1.12.2"), &c);
    for pl in [linux(), windows()] {
        let a = args(&v, &pl);
        no_placeholders(&a);
        assert!(a.contains(&"net.minecraft.launchwrapper.Launch".to_string()));
        assert_eq!(after(&a, "--tweakClass"), "net.minecraftforge.fml.common.launcher.FMLTweaker");
        assert_eq!(after(&a, "--versionType"), "Forge");
        // Forge trae su propia configuración de registros: la de Mojang no se usa.
        assert!(!a.iter().any(|x| x.starts_with("-Dlog4j.configurationFile=")));
        assert!(after(&a, "-cp").contains("forge-1.12.2-14.23.5.2859.jar"));
        no_duplicate_libraries(&v, &pl);
    }
    // La biblioteca de Forge no tiene dirección: viene dentro del instalador.
    let forge_lib = resolve(&v.libraries, &linux(), &Features::none()).into_iter().find(|l| l.path.contains("forge-1.12.2")).unwrap();
    assert!(forge_lib.url.is_empty());
    assert_eq!(forge::bundled_entry(&forge_lib.path), "maven/net/minecraftforge/forge/1.12.2-14.23.5.2859/forge-1.12.2-14.23.5.2859.jar");
}

#[test]
fn forge_1_21_4_command_and_processors() {
    let mut c = child("forge-1.21.4-version.json");
    c.id = "forge-1.21.4-54.1.22".into();
    let v = merge(&vanilla("1.21.4"), &c);
    let a = args(&v, &windows());
    no_placeholders(&a);
    let main = a.iter().position(|x| x == "net.minecraftforge.bootstrap.ForgeBootstrap").expect("clase principal");
    // Argumentos del juego de Mojang y, al final, los de Forge.
    assert!(a.iter().position(|x| x == "--username").unwrap() > main);
    assert_eq!(a[a.len() - 2..], ["--launchTarget".to_string(), "forge_client".to_string()]);
    assert!(a.contains(&"-Djava.net.preferIPv6Addresses=system".to_string()));
    assert!(after(&a, "-cp").contains("forge-1.21.4-54.1.22-client.jar"));
    no_duplicate_libraries(&v, &windows());

    let p = profile("forge-1.21.4-install_profile.json");
    let l = Layout::new("/datos");
    let env = ProcessorEnv { layout: &l, minecraft: "1.21.4", installer: PathBuf::from("/tmp/i.jar"), work_dir: PathBuf::from("/tmp/w") };
    let plan = forge::plan(&p, &env).unwrap();
    // Solo los pasos del cliente: bajar los nombres de Mojang, renombrar y parchar.
    assert_eq!(plan.steps.len(), 3, "{:#?}", plan.steps);
    assert!(plan.steps[0].args.contains(&"DOWNLOAD_MOJMAPS".to_string()));
    assert!(plan.steps[0].jar.ends_with(PathBuf::from("net/minecraftforge/installertools/1.4.3/installertools-1.4.3.jar")));
    assert!(plan.steps[1].args.contains(&l.version_jar("1.21.4").to_string_lossy().into_owned()), "el juego de Mojang como entrada");
    let patched = &plan.steps[2].outputs[0];
    assert!(patched.0.ends_with(PathBuf::from("net/minecraftforge/forge/1.21.4-54.1.22/forge-1.21.4-54.1.22-client.jar")));
    assert_eq!(patched.1, "7e7d911be6deea351a1bbf77dda80fbc3e756eb1");
    assert_eq!(plan.extract, vec![("data/client.lzma".to_string(), PathBuf::from("/tmp/w").join("data").join("client.lzma"))]);
    for s in &plan.steps {
        assert!(s.args.iter().all(|x| !x.contains('{') && !x.starts_with('[')), "{:?}", s.args);
    }
    // Lo que deja el último paso es justo lo que pide el juego.
    let want = resolve(&v.libraries, &windows(), &Features::none()).into_iter().find(|l| l.path.ends_with("-client.jar")).unwrap();
    assert_eq!(want.sha1.as_deref(), Some(patched.1.as_str()));
}

#[test]
fn neoforge_26_3() {
    let mut c = child("neoforge-26.3.0.119-version.json");
    c.id = "neoforge-26.3.0.119".into();
    let v = merge(&vanilla("26.3"), &c);
    let a = args(&v, &linux());
    no_placeholders(&a);
    assert!(a.contains(&"net.neoforged.fml.startup.Client".to_string()));
    assert!(a.contains(&format!("-DlibraryDirectory={}", path(&["libraries"]))));
    assert_eq!(after(&a, "--add-opens"), "java.base/java.lang.invoke=ALL-UNNAMED");
    assert_eq!(after(&a, "--fml.neoForgeVersion"), "26.3.0.119");
    // Memoria que sugiere Mojang para 26.3, también con NeoForge.
    assert!(a.contains(&"-Xmx4G".to_string()));
    assert_eq!(launcher_core::java::required(&v).major, 25);
    no_duplicate_libraries(&v, &linux());

    let p = profile("neoforge-26.3.0.119-install_profile.json");
    let l = Layout::new("/datos");
    let env = ProcessorEnv { layout: &l, minecraft: "26.3", installer: PathBuf::from("/i.jar"), work_dir: PathBuf::from("/w") };
    let plan = forge::plan(&p, &env).unwrap();
    assert_eq!(plan.steps.len(), 1);
    let s = &plan.steps[0];
    assert!(s.jar.ends_with(PathBuf::from("net/neoforged/installertools/installertools/4.0.17/installertools-4.0.17-fatjar.jar")));
    assert_eq!(after(&s.args, "--extract-libraries-to"), format!("{}/libraries/", Layout::new("/datos").root().to_string_lossy()));
    assert!(s.outputs.is_empty());
}

#[test]
fn loader_libraries_replace_mojang_ones() {
    let parent: VersionJson = vanilla("1.21.4");
    let lib = parent.libraries.iter().find(|l| l.name.starts_with("com.google.guava:guava:")).unwrap().name.clone();
    let mut c = PartialVersion { id: "x".into(), ..Default::default() };
    c.libraries.push(serde_json::from_str(r#"{"name":"com.google.guava:guava:99.0","url":"https://maven.example/"}"#).unwrap());
    let v = merge(&parent, &c);
    let guava: Vec<_> = v.libraries.iter().filter(|l| library_key(&l.name) == "com.google.guava:guava").collect();
    assert_eq!(guava.len(), 1);
    assert_eq!(guava[0].name, "com.google.guava:guava:99.0");
    assert_ne!(guava[0].name, lib);
    // Las nativas de Mojang de otras versiones (con sus reglas por sistema) no se tocan entre sí.
    let cp = classpath(&Layout::new("/d"), &v, &linux(), &Features::none());
    assert!(cp.iter().any(|p| p.to_string_lossy().contains("natives-linux")));
}
