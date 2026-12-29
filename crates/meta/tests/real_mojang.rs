//! Prueba contra los servidores reales de Mojang. No corre sola (baja cientos de MB):
//!   LAUNCHER_REAL_DIR=/ruta/temporal cargo test -p launcher-meta --test real_mojang -- --ignored
//! Instala una versión y su Java, arma el comando y comprueba que cada archivo del classpath
//! existe y que el Java instalado abre y es el que pide la versión. No abre el juego (eso necesita cuenta).

use launcher_core::args::{build, classpath, Account, LaunchInput};
use launcher_core::java;
use launcher_core::layout::Layout;
use launcher_core::platform::Platform;
use launcher_core::rules::Features;
use launcher_meta::{install, java as mjava, Ctx, Endpoints, Options, Silent};
use tokio_util::sync::CancellationToken;

#[tokio::test]
#[ignore]
async fn installs_a_real_version_and_its_java() {
    let root = std::env::var("LAUNCHER_REAL_DIR").expect("poner LAUNCHER_REAL_DIR");
    let id = std::env::var("LAUNCHER_REAL_VERSION").unwrap_or_else(|_| "1.12.2".into());
    let platform = Platform::current("");
    let ctx = Ctx {
        client: launcher_meta::http_client("launcher-test", "0"),
        endpoints: Endpoints::default(),
        layout: Layout::new(&root),
        platform: platform.clone(),
        options: Options::default(),
    };
    let t = std::time::Instant::now();
    let v = install::install_version(&ctx, &id, &Silent, &CancellationToken::new()).await.unwrap();
    println!("versión {id} instalada en {:?}", t.elapsed());

    let req = java::required(&v);
    let t = std::time::Instant::now();
    let bin = mjava::install_java(&ctx, &req.component, &Silent, &CancellationToken::new()).await.unwrap();
    println!("{} instalado en {:?}", req.component, t.elapsed());

    let out = std::process::Command::new(java::check_binary(&ctx.layout.runtime_dir(&req.component), &platform))
        .arg("-version")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stderr);
    let (ver, major) = java::parse_version_output(&text).expect("java -version");
    println!("java -version: {ver}");
    assert_eq!(major, req.major);

    let cp = classpath(&ctx.layout, &v, &platform, &Features::none());
    for p in &cp {
        assert!(p.is_file(), "falta {}", p.display());
    }
    assert!(install::files_ready(&ctx.layout, &v, &platform), "la revisión antes de jugar da un falso aviso");
    let game = std::path::Path::new(&root).join("juego-prueba");
    let mode = install::prepare_game_dir(&ctx.layout, &v, &game).unwrap();
    let acc = Account { name: "Prueba".into(), uuid: "0".into(), access_token: "0".into(), xuid: "0".into(), client_id: "0".into(), user_type: "msa".into() };
    let cmd = build(&LaunchInput {
        layout: &ctx.layout,
        version: &v,
        platform: &platform,
        features: &Features::none(),
        java: bin,
        game_dir: game,
        asset_mode: mode,
        account: &acc,
        launcher_name: "launcher-test",
        launcher_version: "0",
        resolution: None,
        server: None,
        user_jvm: None,
    });
    assert!(cmd.program.is_file());
    assert!(!cmd.args.iter().any(|a| a.contains("${")));
    // Las nativas del formato antiguo quedaron descomprimidas.
    if v.minecraft_arguments.is_some() {
        let n = std::fs::read_dir(ctx.layout.natives_dir(&id)).unwrap().count();
        assert!(n > 0, "sin nativas");
    }
    println!("comando: {} archivos en el classpath, {} argumentos", cp.len(), cmd.args.len());
}
