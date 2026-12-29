//! Contra el Modrinth real (usa internet; se corre a mano):
//! `LAUNCHER_REAL_DIR=/tmp/x [LAUNCHER_REAL_MOD=iris] cargo test -p launcher-mods --test real_modrinth -- --ignored --nocapture`

use launcher_core::layout::Layout;
use launcher_meta::Silent;
use launcher_mods::{install, list, plan, update_check, user_agent, Content, Modrinth, Sort, Target, Wanted, API};
use launcher_core::loader::LoaderKind;
use tokio_util::sync::CancellationToken;

#[tokio::test]
#[ignore]
async fn search_plan_install_and_list_for_real() {
    let dir = std::env::var("LAUNCHER_REAL_DIR").expect("LAUNCHER_REAL_DIR");
    let l = Layout::new(&dir);
    let m = Modrinth::new(&user_agent("https://github.com/decatrondev/decatron-launcher", "0.0.0-prueba", "support@decatron.net"), API);
    let c = CancellationToken::new();
    let t = Target { layout: &l, folder: "real", mc: "1.21.4", loader: Some(LoaderKind::Fabric), kind: Content::Mod };

    let page = m.search(t.kind, "sodium", t.mc, &t.tags(), Sort::Relevance, 0, &c).await.unwrap();
    println!("búsqueda: {} resultados, primero {}", page.total_hits, page.hits[0].title);
    let wanted = std::env::var("LAUNCHER_REAL_MOD").unwrap_or_else(|_| "sodium".into());
    let p = plan(&m, t, &wanted, &c).await.unwrap();
    for i in &p.items {
        println!("plan: {} {} ({}) dependencia={}", i.title, i.version_number, i.version_type, i.dependency);
    }
    println!("faltan: {:?} choques: {:?}", p.missing, p.conflicts);
    let ids: Vec<Wanted> = p.items.iter().map(|i| Wanted { version_id: i.version_id.clone(), kind: i.kind }).collect();
    install(&m, t, &ids, &Silent, &c).await.unwrap();
    for r in list(Some(&m), t, &c).await.unwrap() {
        println!("lista: {} · {} · {:?} {:?} encaja={:?}", r.file, r.source, r.title, r.version_number, r.fits);
    }
    println!("actualizaciones: {:?}", update_check(&m, t, &c).await.unwrap());
}

/// Paquete de recursos y shader reales, con el `version.json` del `.jar` real (`LAUNCHER_REAL_JAR`, 1.21.4).
#[tokio::test]
#[ignore]
async fn packs_and_shaders_for_real() {
    let dir = tempfile::tempdir().unwrap();
    let l = Layout::new(dir.path());
    let m = Modrinth::new(&user_agent("https://github.com/decatrondev/decatron-launcher", "0.0.0-prueba", "support@decatron.net"), API);
    let c = CancellationToken::new();
    let base = Target { layout: &l, folder: "real", mc: "1.21.4", loader: Some(LoaderKind::Fabric), kind: Content::Mod };
    let jar = l.version_jar(base.mc);
    std::fs::create_dir_all(jar.parent().unwrap()).unwrap();
    std::fs::copy(std::env::var("LAUNCHER_REAL_JAR").expect("LAUNCHER_REAL_JAR"), jar).unwrap();
    for (kind, project) in [(Content::ResourcePack, "faithful-32x"), (Content::ResourcePack, "fresh-animations"), (Content::Shader, "complementary-reimagined")] {
        let t = base.with(kind);
        let page = m.search(kind, "", t.mc, &t.tags(), Sort::Downloads, 0, &c).await.unwrap();
        println!("{kind:?}: {} resultados, primero {}", page.total_hits, page.hits[0].title);
        let p = plan(&m, t, project, &c).await.unwrap();
        for i in &p.items {
            println!("  plan: {:?} {} {} mod_de_shaders={}", i.kind, i.title, i.version_number, i.shader_mod);
        }
        println!("  faltan: {:?} mod: {:?}", p.missing, p.shader_mod);
        let ids: Vec<Wanted> = p.items.iter().map(|i| Wanted { version_id: i.version_id.clone(), kind: i.kind }).collect();
        install(&m, t, &ids, &Silent, &c).await.unwrap();
    }
    for kind in Content::ALL {
        for r in list(Some(&m), base.with(kind), &c).await.unwrap() {
            println!("{kind:?}: {} activo={} {:?}", r.file, r.enabled, r.title);
        }
    }
    let game = l.instance_game_dir("real");
    println!("{}\n{}", std::fs::read_to_string(game.join("options.txt")).unwrap(), std::fs::read_to_string(game.join("config/iris.properties")).unwrap());
}
