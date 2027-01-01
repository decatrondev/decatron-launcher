//! Camino completo con un Decatron local y los servidores reales de Mojang y Fabric. No corre sola:
//!   LAUNCHER_REAL_DIR=/ruta/temporal LOOK_SITE=http://127.0.0.1:5196 LOOK_CODE=<serie> [LOOK_SERVER=host:puerto] \
//!     cargo test -p launcher-look --test real_look -- --ignored --nocapture
//! Pide el aspecto de la serie, instala Minecraft con Fabric y deja en `<dir>/abrir.txt` el comando completo, un argumento por
//! línea (primero el programa). No abre el juego.

use launcher_auth::decatron::Decatron;
use launcher_core::args::{add_jvm, build, Account, LaunchInput};
use launcher_core::java;
use launcher_core::layout::Layout;
use launcher_core::loader::{LoaderKind, LoaderRef};
use launcher_core::platform::Platform;
use launcher_core::rules::Features;
use launcher_loaders::{install, read_merged, versions, Endpoints};
use launcher_look::{save, start, Start};
use launcher_meta::{install as minstall, java as mjava, Ctx, Options, Silent};
use tokio_util::sync::CancellationToken;

#[tokio::test]
#[ignore]
async fn de_decatron_a_minecraft() {
    let var = |k: &str| std::env::var(k).ok();
    let root = var("LAUNCHER_REAL_DIR").expect("poner LAUNCHER_REAL_DIR");
    let code = var("LOOK_CODE").expect("poner LOOK_CODE");
    let platform = Platform::current("");
    let client = launcher_meta::http_client("launcher-test", "0");
    let ctx = Ctx { client: client.clone(), endpoints: Default::default(), layout: Layout::new(&root), platform: platform.clone(), options: Options::default() };
    let (l, cancel) = (&ctx.layout, CancellationToken::new());

    let d = Decatron::new("launcher-test", &var("LOOK_SITE").expect("poner LOOK_SITE"), "https://x/");
    let series = d.series_get("acc", &code).await.unwrap().series;
    assert!(series.has_game_look);
    let t = std::time::Instant::now();
    save(&client, l, &code, &d.series_game_look("acc", &code).await.unwrap()).await.unwrap();
    println!("aspecto guardado en {:?}", t.elapsed());
    let t = std::time::Instant::now();
    save(&client, l, &code, &d.series_game_look("acc", &code).await.unwrap()).await.unwrap();
    println!("otra vez, sin cambios: {:?}", t.elapsed());

    let (mc, ep) = (series.mc_version, Endpoints::default());
    let vanilla = minstall::install_version(&ctx, &mc, &Silent, &cancel).await.unwrap();
    let req = java::required(&vanilla);
    mjava::install_java(&ctx, &req.component, &Silent, &cancel).await.unwrap();
    let list = versions(&ctx, &ep, LoaderKind::Fabric, &mc).await.unwrap().versions;
    let loader = LoaderRef { kind: LoaderKind::Fabric, version: list.iter().find(|v| v.recommended).unwrap().id.clone() };
    let java_bin = java::check_binary(&l.runtime_dir(&req.component), &platform);
    let jb = java_bin.clone();
    install(&ctx, &ep, &mc, &loader, || async move { Some(jb) }, &Silent, &cancel).await.unwrap();

    let v = read_merged(l, &mc, &loader).unwrap();
    let game = std::path::Path::new(&root).join("juego");
    let asset_mode = minstall::prepare_game_dir(l, &v, &game).unwrap();
    let acc = Account { name: "Prueba".into(), uuid: "0".into(), access_token: "0".into(), xuid: "0".into(), client_id: "0".into(), user_type: "msa".into() };
    let server = var("LOOK_SERVER");
    let features = Features::none().with("has_custom_resolution");
    let mut cmd = build(&LaunchInput {
        layout: l, version: &v, platform: &platform, features: &features, java: java_bin, game_dir: game, asset_mode, account: &acc,
        launcher_name: "launcher", launcher_version: "0", resolution: Some((1920, 1080)), server: server.as_deref(), user_jvm: Some(vec!["-Xmx1100M".into()]),
    });
    let Start::With(more) = start(l, &code, &mc, Some(&loader), &[], platform.os) else { panic!("sin aspecto") };
    add_jvm(&mut cmd, &v.main_class, &more);
    let lines: Vec<String> = std::iter::once(cmd.program.to_string_lossy().into_owned()).chain(cmd.args).collect();
    std::fs::write(std::path::Path::new(&root).join("abrir.txt"), lines.join("\n")).unwrap();
}
