//! Contra el Modrinth real (usa internet; se corre a mano):
//! `LAUNCHER_REAL_DIR=/tmp/x [LAUNCHER_REAL_MOD=iris] cargo test -p launcher-mods --test real_modrinth -- --ignored --nocapture`

use launcher_core::layout::Layout;
use launcher_meta::Silent;
use launcher_mods::{install, list, plan, update_check, user_agent, Modrinth, Sort, Target, API};
use tokio_util::sync::CancellationToken;

#[tokio::test]
#[ignore]
async fn search_plan_install_and_list_for_real() {
    let dir = std::env::var("LAUNCHER_REAL_DIR").expect("LAUNCHER_REAL_DIR");
    let l = Layout::new(&dir);
    let m = Modrinth::new(&user_agent("https://github.com/decatrondev/decatron-launcher", "0.0.0-prueba", "support@decatron.net"), API);
    let c = CancellationToken::new();
    let t = Target { layout: &l, folder: "real", mc: "1.21.4", tags: &["fabric"] };

    let page = m.search("sodium", t.mc, t.tags, Sort::Relevance, 0, &c).await.unwrap();
    println!("búsqueda: {} resultados, primero {}", page.total_hits, page.hits[0].title);
    let wanted = std::env::var("LAUNCHER_REAL_MOD").unwrap_or_else(|_| "sodium".into());
    let p = plan(&m, t, &wanted, &c).await.unwrap();
    for i in &p.items {
        println!("plan: {} {} ({}) dependencia={}", i.title, i.version_number, i.version_type, i.dependency);
    }
    println!("faltan: {:?} choques: {:?}", p.missing, p.conflicts);
    let ids: Vec<String> = p.items.iter().map(|i| i.version_id.clone()).collect();
    install(&m, t, &ids, &Silent, &c).await.unwrap();
    for r in list(Some(&m), t, &c).await.unwrap() {
        println!("lista: {} · {} · {:?} {:?} encaja={:?}", r.file, r.source, r.title, r.version_number, r.fits);
    }
    println!("actualizaciones: {:?}", update_check(&m, t, &c).await.unwrap());
}
