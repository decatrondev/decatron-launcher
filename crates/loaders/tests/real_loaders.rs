//! Prueba contra los servidores reales de Mojang y del loader. No corre sola (baja cientos de MB):
//!   LAUNCHER_REAL_DIR=/ruta/temporal LAUNCHER_REAL_LOADER=forge:1.21.4 \
//!     cargo test -p launcher-loaders --test real_loaders -- --ignored --nocapture
//! `LAUNCHER_REAL_LOADER` es «loader:minecraft[:versión del loader]»; sin versión, la recomendada.
//! Instala Minecraft, su Java y el loader (con los pasos del instalador en Forge y NeoForge), arma el
//! comando y comprueba que cada archivo del classpath existe. No abre el juego (eso necesita cuenta).

use launcher_core::args::{build, classpath, Account, LaunchInput};
use launcher_core::java;
use launcher_core::layout::Layout;
use launcher_core::loader::{LoaderKind, LoaderRef};
use launcher_core::platform::Platform;
use launcher_core::rules::Features;
use launcher_loaders::{install, installed, is_installed, read_merged, versions, Endpoints};
use launcher_meta::{install as minstall, java as mjava, Ctx, Options, Silent};
use tokio_util::sync::CancellationToken;

#[tokio::test]
#[ignore]
async fn installs_a_real_loader() {
    let root = std::env::var("LAUNCHER_REAL_DIR").expect("poner LAUNCHER_REAL_DIR");
    let spec = std::env::var("LAUNCHER_REAL_LOADER").unwrap_or_else(|_| "fabric:1.21.4".into());
    let mut parts = spec.split(':');
    let kind: LoaderKind = serde_json::from_value(serde_json::Value::String(parts.next().unwrap().into())).expect("loader");
    let mc = parts.next().expect("versión de Minecraft").to_string();
    let platform = Platform::current("");
    let ctx = Ctx {
        client: launcher_meta::http_client("launcher-test", "0"),
        endpoints: Default::default(),
        layout: Layout::new(&root),
        platform: platform.clone(),
        options: Options::default(),
    };
    let ep = Endpoints::default();

    let list = versions(&ctx, &ep, kind, &mc).await.unwrap();
    assert!(!list.versions.is_empty(), "{kind:?} no tiene versiones para {mc}");
    let version = match parts.next() {
        Some(v) => v.to_string(),
        None => list.versions.iter().find(|v| v.recommended).unwrap().id.clone(),
    };
    println!("{kind:?} {version} para {mc} ({} versiones en la lista)", list.versions.len());
    let loader = LoaderRef { kind, version };

    // Java primero: Forge y NeoForge lo necesitan para sus pasos.
    let vanilla = minstall::install_version(&ctx, &mc, &Silent, &CancellationToken::new()).await.unwrap();
    let req = java::required(&vanilla);
    mjava::install_java(&ctx, &req.component, &Silent, &CancellationToken::new()).await.unwrap();
    let java_bin = java::check_binary(&ctx.layout.runtime_dir(&req.component), &platform);

    let t = std::time::Instant::now();
    let jb = java_bin.clone();
    let id = install(&ctx, &ep, &mc, &loader, || async move { Some(jb) }, &Silent, &CancellationToken::new()).await.unwrap();
    println!("{id} instalado en {:?}", t.elapsed());
    assert!(is_installed(&ctx.layout, &mc, &loader));
    assert!(installed(&ctx.layout).iter().any(|i| i.id == id));

    let v = read_merged(&ctx.layout, &mc, &loader).unwrap();
    let cp = classpath(&ctx.layout, &v, &platform, &Features::none());
    for p in &cp {
        assert!(p.is_file(), "falta {}", p.display());
    }
    assert!(minstall::files_ready(&ctx.layout, &v, &platform), "la revisión antes de jugar da un falso aviso");
    println!("classpath: {} archivos, todos en disco", cp.len());
    let acc = Account { name: "Prueba".into(), uuid: "0".into(), access_token: "0".into(), xuid: "0".into(), client_id: "0".into(), user_type: "msa".into() };
    let game = std::path::Path::new(&root).join("juego-prueba");
    let mode = minstall::prepare_game_dir(&ctx.layout, &v, &game).unwrap();
    let cmd = build(&LaunchInput {
        layout: &ctx.layout,
        version: &v,
        platform: &platform,
        features: &Features::none(),
        java: java_bin,
        game_dir: game,
        asset_mode: mode,
        account: &acc,
        launcher_name: "launcher",
        launcher_version: "0",
        resolution: None,
        server: None,
        user_jvm: None,
    });
    assert!(cmd.args.contains(&v.main_class));
    assert!(cmd.args.iter().all(|a| !a.contains("${")));
    println!("clase principal: {}", v.main_class);

    // Reparar: instalar otra vez no repite los pasos que ya dejaron bien su archivo.
    let t = std::time::Instant::now();
    let jb = java::check_binary(&ctx.layout.runtime_dir(&req.component), &platform);
    install(&ctx, &ep, &mc, &loader, || async move { Some(jb) }, &Silent, &CancellationToken::new()).await.unwrap();
    println!("reparación en {:?}", t.elapsed());

    // Agregarlo al jugar: solo el loader, sin revisar Minecraft otra vez.
    std::fs::remove_dir_all(ctx.layout.version_dir(&id)).unwrap();
    assert!(!is_installed(&ctx.layout, &mc, &loader));
    let t = std::time::Instant::now();
    let jb = java::check_binary(&ctx.layout.runtime_dir(&req.component), &platform);
    launcher_loaders::install_over(&ctx, &ep, &mc, &loader, || async move { Some(jb) }, &Silent, &CancellationToken::new()).await.unwrap();
    println!("solo el loader en {:?}", t.elapsed());
    assert!(is_installed(&ctx.layout, &mc, &loader));
}
