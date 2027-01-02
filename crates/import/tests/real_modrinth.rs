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

/// Actualiza un modpack real: instala una versión vieja, la usa un poco y pasa a la que se propone.
#[tokio::test]
#[ignore]
async fn updates_a_real_modpack() {
    use launcher_core::packup::{newer, suggested};
    use launcher_import::update::{apply, prepare, Apply};
    let dir = std::env::var("LAUNCHER_REAL_DIR").expect("LAUNCHER_REAL_DIR");
    let l = Layout::new(&dir);
    let m = Modrinth::new(&user_agent("https://github.com/decatrondev/decatron-launcher", "0.0.0-prueba", "support@decatron.net"), API);
    let c = CancellationToken::new();
    let project = std::env::var("LAUNCHER_REAL_PACK").unwrap_or_else(|_| "fabulously-optimized".into());
    let all = m.all_versions(&project, &c).await.unwrap();
    let mut stable: Vec<_> = all.iter().filter(|v| v.version_type == "release").collect();
    stable.sort_by(|a, b| b.date_published.cmp(&a.date_published));
    let from = stable[stable.len().min(6) - 1];
    let (path, v) = fetch_pack(&m, &l, &project, Some(&from.id), &c).await.unwrap();
    let known = launcher_import::recognize(&m, &path, &c).await.expect("reconocido por su huella");
    assert_eq!(known.id, v.id);
    let src = inspect(&path).unwrap();
    let Source::Mrpack { plan, .. } = &src.source else { panic!("no es mrpack") };
    let staged = inst::stage(&l, "Real").unwrap();
    run(&src, &staged.game_dir(&l), Run { client: &m.client, optional: &[], file_base: None }, Arc::new(Silent), &c).await.unwrap();
    let origin = launcher_core::instance::PackOrigin { source: "modrinth".into(), name: plan.name.clone(), version: Some(plan.version_id.clone()), project_id: Some(v.project_id.clone()), version_id: Some(v.id.clone()) };
    let loader = plan.loader.as_ref().map(|(kind, version)| launcher_core::loader::LoaderRef { kind: *kind, version: version.clone() });
    let i = inst::commit(&l, &staged, &plan.minecraft, loader.clone(), Default::default(), Some(origin), 1).unwrap();
    let mods = l.instance_game_dir(&i.folder).join("mods");
    let mut jars: Vec<_> = std::fs::read_dir(&mods).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "jar")).collect();
    jars.sort();
    std::fs::remove_file(&jars[0]).unwrap();
    std::fs::rename(&jars[1], format!("{}.disabled", jars[1].display())).unwrap();
    println!("{} {} (Minecraft {}), {} mods; quitado {:?}, apagado {:?}", plan.name, plan.version_id, plan.minecraft, jars.len(), jars[0].file_name(), jars[1].file_name());

    let list = newer(&all, &v.id, &plan.minecraft).unwrap();
    let to = suggested(&list, &v.version_type).expect("hay una más nueva");
    let p = prepare(&m, &l, &i, &to.id, &[], &c).await.unwrap();
    let ch = &p.changes;
    println!("→ {} (Minecraft {}): cambian {}, entran {}, salen {}, no vuelven {:?}, ajustes {}, guardados {:?}, propios {:?}, bloqueados {:?}, {} bytes",
        to.version_number, p.plan().minecraft, ch.updated.len(), ch.added.len(), ch.removed.len(), ch.left_out, ch.settings, ch.save, ch.own, p.plan().blocked, p.download_bytes());
    println!("salen: {:?}", ch.removed.iter().map(|x| p.title(x)).collect::<Vec<_>>());
    println!("entran: {:?}", ch.added.iter().map(|x| p.title(x)).collect::<Vec<_>>());
    apply(&m, &l, &p, Apply { loader, backup: None, now: 2 }, Arc::new(Silent), &c).await.unwrap();
    let i = inst::load(&l, &i.folder).unwrap();
    assert_eq!(i.config.pack.as_ref().unwrap().version_id.as_deref(), Some(to.id.as_str()));
    // Pasar otra vez a la misma no cambia nada: lo del disco es lo que trae el pack.
    let again = prepare(&m, &l, &i, &to.id, &[], &c).await.unwrap().changes;
    assert!(again.put.is_empty() && again.take.is_empty(), "{:?}", again.put);
    println!("después: {} mods", std::fs::read_dir(mods).unwrap().count());
}

/// Los modpacks que arma el panel a partir de lo que sube un streamer: se instalan con lo que baja de Modrinth de verdad.
#[tokio::test]
#[ignore]
async fn installs_what_the_panel_builds() {
    let dir = tempfile::tempdir().unwrap();
    let m = Modrinth::new(&user_agent("https://github.com/decatrondev/decatron-launcher", "0.0.0-prueba", "support@decatron.net"), API);
    for path in std::env::var("LAUNCHER_OWN_PACKS").expect("LAUNCHER_OWN_PACKS").split(':') {
        let path = std::path::Path::new(path);
        let src = inspect(path).unwrap();
        let Source::Mrpack { plan, .. } = &src.source else { panic!("no es mrpack") };
        assert!(plan.blocked.is_empty(), "{:?}", plan.blocked);
        let own: Vec<String> = launcher_import::update::own_files(path).unwrap().into_iter().map(|o| o.path).collect();
        let l = Layout::new(dir.path());
        let staged = inst::stage(&l, "Panel").unwrap();
        let game = staged.game_dir(&l);
        run(&src, &game, Run { client: &m.client, optional: &[], file_base: None }, Arc::new(Silent), &CancellationToken::new()).await.unwrap();
        let mods = std::fs::read_dir(game.join("mods")).unwrap().count();
        println!("{} {:?}: {mods} mods, del streamer {own:?}", plan.name, plan.loader);
        for f in plan.files.iter().map(|f| &f.path).chain(&own) {
            assert!(game.join(f).is_file(), "falta {f}");
        }
    }
}
