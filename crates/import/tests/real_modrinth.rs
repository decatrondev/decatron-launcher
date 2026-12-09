//! Contra el Modrinth real y los servidores de loaders (usa internet; se corre a mano):
//! `LAUNCHER_REAL_DIR=/tmp/x [LAUNCHER_REAL_PACK=fabulously-optimized] cargo test -p launcher-import --test real_modrinth -- --ignored --nocapture`

use launcher_core::layout::Layout;
use launcher_import::{fetch_pack, inspect, resolve_loader, run, Run, Source};
use launcher_instances as inst;
use launcher_meta::{Ctx, Endpoints, Options, Silent};
use launcher_mods::{user_agent, Modrinth, Sort, API};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

#[tokio::test]
#[ignore]
async fn search_fetch_and_import_a_real_modpack() {
    let dir = std::env::var("LAUNCHER_REAL_DIR").expect("LAUNCHER_REAL_DIR");
    let l = Layout::new(&dir);
    let m = Modrinth::new(&user_agent("https://github.com/decatrondev/decatron-launcher", "0.0.0-prueba", "support@decatron.net"), API);
    let c = CancellationToken::new();
    let page = m.search_packs("optimized", Sort::Relevance, 0, &c).await.unwrap();
    println!("búsqueda: {} modpacks, primero {}", page.total_hits, page.hits[0].title);
    let wanted = std::env::var("LAUNCHER_REAL_PACK").unwrap_or_else(|_| "fabulously-optimized".into());
    let (path, v) = fetch_pack(&m, &l, &wanted, None, &c).await.unwrap();
    println!("bajado: {} ({} {})", path.display(), v.version_number, v.version_type);

    let src = inspect(&path).unwrap();
    let Source::Mrpack { plan, .. } = &src.source else { panic!("no es mrpack") };
    println!("pack: {} {} · Minecraft {} · loader {:?}", plan.name, plan.version_id, plan.minecraft, plan.loader);
    println!("archivos: {} (bloqueados {:?}, desconocidos {:?}), ajustes {} ({} bytes), saltados {}", plan.files.len(), plan.blocked, plan.unknown, src.copy_files, src.copy_bytes, src.skipped);
    let ctx = Ctx {
        client: m.client.clone(),
        endpoints: Endpoints::default(),
        layout: l.clone(),
        platform: launcher_core::platform::Platform::current("prueba"),
        options: Options::default(),
    };
    let loader = match src.loader_raw() {
        Some(raw) => Some(resolve_loader(&ctx, &launcher_loaders::Endpoints::default(), src.minecraft(), raw).await.unwrap()),
        None => None,
    };
    println!("loader resuelto: {loader:?}");
    let staged = inst::stage(&l, &plan.name).unwrap();
    run(&src, &staged.game_dir(&l), Run { client: &m.client, optional: &[], file_base: None }, Arc::new(Silent), &c).await.unwrap();
    let i = inst::commit(&l, &staged, &plan.minecraft, loader, Default::default(), None, 1).unwrap();
    let mods = std::fs::read_dir(l.instance_game_dir(&i.folder).join("mods")).map(|d| d.count()).unwrap_or(0);
    println!("instancia {}: {} archivos en mods/", i.folder, mods);
}

/// Forge guarda su versión con la de Minecraft adelante; los packs y Prism la escriben sin ella.
#[tokio::test]
#[ignore]
async fn forge_versions_from_packs_are_found_for_real() {
    let dir = std::env::var("LAUNCHER_REAL_DIR").expect("LAUNCHER_REAL_DIR");
    let l = Layout::new(&dir);
    let ctx = Ctx {
        client: reqwest::Client::builder().user_agent("decatron-launcher-prueba").build().unwrap(),
        endpoints: Endpoints::default(),
        layout: l,
        platform: launcher_core::platform::Platform::current("prueba"),
        options: Options::default(),
    };
    let ep = launcher_loaders::Endpoints::default();
    use launcher_core::loader::LoaderKind::{Forge, NeoForge};
    for (mc, raw, want) in [
        ("1.20.1", (Forge, "47.3.0"), "1.20.1-47.3.0"),
        ("1.12.2", (Forge, "14.23.5.2859"), "1.12.2-14.23.5.2859"),
        ("1.7.10", (Forge, "10.13.4.1614"), "1.7.10-10.13.4.1614-1.7.10"),
        ("1.20.1", (NeoForge, "47.1.106"), "1.20.1-47.1.106"),
        ("1.21.1", (NeoForge, "21.1.264"), "21.1.264"),
    ] {
        let got = resolve_loader(&ctx, &ep, mc, &(raw.0, raw.1.to_string())).await.unwrap();
        println!("{mc} {:?} {} → {}", raw.0, raw.1, got.version);
        assert_eq!(got.version, want);
    }
}
