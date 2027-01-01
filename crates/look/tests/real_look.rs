//! Camino completo con un Decatron local y los servidores reales de Mojang y Fabric. No corre sola:
//!   LAUNCHER_REAL_DIR=/ruta/temporal LOOK_SITE=http://127.0.0.1:5196 LOOK_CODE=<serie> [LOOK_SERVER=host:puerto] \
//!     cargo test -p launcher-look --test real_look -- --ignored --nocapture
//! Pide el aspecto de la serie, instala Minecraft con Fabric y deja en `<dir>/abrir-<loader>-<versión>.txt` el comando completo, un argumento por
//! línea (primero el programa). No abre el juego.

use launcher_auth::decatron::Decatron;
use launcher_auth::series::GameLook;
use launcher_core::args::{add, build, Account, LaunchInput};
use launcher_core::java;
use launcher_core::layout::Layout;
use launcher_core::loader::{LoaderKind, LoaderRef};
use launcher_core::platform::Platform;
use launcher_core::rules::Features;
use launcher_loaders::{install, read_merged, versions, Endpoints};
use launcher_look::{save, start, Start};
use launcher_meta::{install as minstall, java as mjava, Ctx, Options, Silent};
use tokio_util::sync::CancellationToken;

fn var(k: &str) -> Option<String> {
    std::env::var(k).ok()
}

fn ctx() -> Ctx {
    let root = var("LAUNCHER_REAL_DIR").expect("poner LAUNCHER_REAL_DIR");
    Ctx { client: launcher_meta::http_client("launcher-test", "0"), endpoints: Default::default(), layout: Layout::new(root), platform: Platform::current(""), options: Options::default() }
}

#[tokio::test]
#[ignore]
async fn de_decatron_a_minecraft() {
    let ctx = ctx();
    let (l, client) = (&ctx.layout, &ctx.client);
    let code = var("LOOK_CODE").expect("poner LOOK_CODE");
    let d = Decatron::new("launcher-test", &var("LOOK_SITE").expect("poner LOOK_SITE"), "https://x/");
    let series = d.series_get("acc", &code).await.unwrap().series;
    assert!(series.has_game_look);
    let t = std::time::Instant::now();
    save(client, l, &code, &d.series_game_look("acc", &code).await.unwrap()).await.unwrap();
    println!("aspecto guardado en {:?}", t.elapsed());
    let t = std::time::Instant::now();
    save(client, l, &code, &d.series_game_look("acc", &code).await.unwrap()).await.unwrap();
    println!("otra vez, sin cambios: {:?}", t.elapsed());

    abrir(&ctx, &code, &series.mc_version, LoaderKind::Fabric).await;
}

/// Sin Decatron: `LOOK_DESIGN` es una carpeta con `design.json` (y `live.json`, si tiene datos en vivo) y `LOOK_TARGET` es «loader:minecraft».
#[tokio::test]
#[ignore]
async fn cada_loader() {
    let ctx = ctx();
    let folder = std::path::PathBuf::from(var("LOOK_DESIGN").expect("poner LOOK_DESIGN"));
    let design = std::fs::read(folder.join("design.json")).unwrap();
    let live = std::fs::read(folder.join("live.json")).ok().map(|b| serde_json::from_slice(&b).unwrap());
    let look = GameLook { design: Some(serde_json::from_slice(&design).unwrap()), name: "Serie de prueba".into(), accent: None, logo_url: None, images: String::new(), live };
    save(&ctx.client, &ctx.layout, "prueba00", &look).await.unwrap();
    let target = var("LOOK_TARGET").expect("poner LOOK_TARGET");
    let (kind, mc) = target.split_once(':').unwrap();
    abrir(&ctx, "prueba00", mc, serde_json::from_value(kind.into()).unwrap()).await;
}

async fn abrir(ctx: &Ctx, code: &str, mc: &str, kind: LoaderKind) {
    let (l, platform, cancel) = (&ctx.layout, ctx.platform.clone(), CancellationToken::new());
    let ep = Endpoints::default();
    let vanilla = minstall::install_version(ctx, mc, &Silent, &cancel).await.unwrap();
    let req = java::required(&vanilla);
    mjava::install_java(ctx, &req.component, &Silent, &cancel).await.unwrap();
    let list = versions(ctx, &ep, kind, mc).await.unwrap().versions;
    let loader = LoaderRef { kind, version: list.iter().find(|v| v.recommended).unwrap().id.clone() };
    let java_bin = java::check_binary(&l.runtime_dir(&req.component), &platform);
    let jb = java_bin.clone();
    install(ctx, &ep, mc, &loader, || async move { Some(jb) }, &Silent, &cancel).await.unwrap();

    let v = read_merged(l, mc, &loader).unwrap();
    let game = l.root().join(format!("juego-{}-{mc}", kind.as_str()));
    let asset_mode = minstall::prepare_game_dir(l, &v, &game).unwrap();
    let acc = Account { name: "Prueba".into(), uuid: "0".repeat(32), access_token: "0".into(), xuid: "0".into(), client_id: "0".into(), user_type: "msa".into() };
    let server = var("LOOK_SERVER");
    let features = Features::none().with("has_custom_resolution");
    let mut cmd = build(&LaunchInput {
        layout: l, version: &v, platform: &platform, features: &features, java: java_bin, game_dir: game, asset_mode, account: &acc,
        launcher_name: "launcher", launcher_version: "0", resolution: Some((1920, 1080)), server: server.as_deref(), user_jvm: Some(vec!["-Xmx1100M".into()]),
    });
    let Start::With(more) = start(l, code, mc, Some(&loader), &[], platform.os) else { panic!("sin aspecto") };
    add(&mut cmd, &v.main_class, &more.jvm, &more.game);
    let lines: Vec<String> = std::iter::once(cmd.program.to_string_lossy().into_owned()).chain(cmd.args).collect();
    std::fs::write(l.root().join(format!("abrir-{}-{mc}.txt", kind.as_str())), lines.join("\n")).unwrap();
}
