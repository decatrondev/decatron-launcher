use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use axum::{extract::State, http::StatusCode, routing::get, Router};
use launcher_release::{sha256_hex, Artifact, Manifest, Notes, Platform, SCHEMA};
use ed25519_dalek::SigningKey;

use super::*;

const NEW_APP: &[u8] = b"programa nuevo \x00\x01\x02 con bytes raros";

/// Lo que sirve el servidor falso (se puede cambiar entre pruebas).
#[derive(Clone, Default)]
struct Served {
    manifest: Vec<u8>,
    sig: String,
    app: Vec<u8>,
    app_status: u16,
}

struct Fake {
    base: String,
    served: Arc<Mutex<Served>>,
}

fn key() -> SigningKey {
    SigningKey::from_bytes(&[3u8; 32])
}

fn manifest(base: &str, version: &str, min: &str, channel: &str, app: &[u8]) -> Manifest {
    let art = |name: &str, data: &[u8]| Artifact {
        url: format!("{base}/archivos/{version}/{name}"),
        sha256: sha256_hex(data),
        size: data.len() as u64,
    };
    let mut platforms = BTreeMap::new();
    for p in ["windows-x64", "linux-x64"] {
        platforms
            .insert(p.to_string(), Platform { installer: art(&format!("setup-{p}"), b"instalador"), app: art(&format!("app-{p}"), app) });
    }
    Manifest {
        schema: SCHEMA,
        channel: channel.into(),
        version: version.into(),
        min_version: min.into(),
        published_at: "2026-11-20T00:00:00Z".into(),
        notes: Notes { es: "Más rápida\nCorrecciones".into(), en: "Faster\nFixes".into() },
        platforms,
    }
}

fn sign_manifest(m: &Manifest, sk: &SigningKey) -> (Vec<u8>, String) {
    let bytes = serde_json::to_vec_pretty(m).unwrap();
    let sig = launcher_release::sign(&bytes, sk);
    (bytes, sig)
}

async fn fake(version: &str, min: &str) -> Fake {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://127.0.0.1:{}/descargas", listener.local_addr().unwrap().port());
    let (bytes, sig) = sign_manifest(&manifest(&base, version, min, "estable", NEW_APP), &key());
    let served = Arc::new(Mutex::new(Served { manifest: bytes, sig, app: NEW_APP.to_vec(), app_status: 200 }));
    let app = Router::new()
        .route(
            "/descargas/estable/manifest.json",
            get(|State(s): State<Arc<Mutex<Served>>>| async move { s.lock().unwrap().manifest.clone() }),
        )
        .route(
            "/descargas/estable/manifest.json.sig",
            get(|State(s): State<Arc<Mutex<Served>>>| async move { s.lock().unwrap().sig.clone() }),
        )
        .route(
            "/descargas/archivos/{v}/{name}",
            get(|State(s): State<Arc<Mutex<Served>>>| async move {
                let s = s.lock().unwrap();
                (StatusCode::from_u16(s.app_status).unwrap(), s.app.clone())
            }),
        )
        .with_state(served.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    Fake { base, served }
}

fn updater(f: &Fake, installed: &str) -> Updater {
    Updater::new(
        Config {
            base_url: f.base.clone(),
            channel: "estable".into(),
            platform: platform_name().into(),
            installed: installed.into(),
            user_agent: "test".into(),
        },
        key().verifying_key(),
    )
}

#[tokio::test]
async fn ofrece_una_version_mas_nueva() {
    let f = fake("1.2.0", "1.0.0").await;
    let o = updater(&f, "1.1.0").check().await.unwrap().expect("hay oferta");
    assert_eq!(o.version, "1.2.0");
    assert!(!o.forced);
    assert_eq!(o.notes.es, "Más rápida\nCorrecciones");
    assert_eq!(o.app.size, NEW_APP.len() as u64);
}

#[tokio::test]
async fn al_dia_no_ofrece_nada() {
    let f = fake("1.2.0", "1.0.0").await;
    assert_eq!(updater(&f, "1.2.0").check().await.unwrap(), None);
    assert_eq!(updater(&f, "1.3.0").check().await.unwrap(), None);
}

#[tokio::test]
async fn por_debajo_de_la_minima_es_obligatoria() {
    let f = fake("1.2.0", "1.1.0").await;
    assert!(updater(&f, "1.0.5").check().await.unwrap().unwrap().forced);
    assert!(!updater(&f, "1.1.0").check().await.unwrap().unwrap().forced);
}

#[tokio::test]
async fn un_manifiesto_alterado_o_ajeno_no_es_confiable() {
    let f = fake("1.2.0", "1.0.0").await;
    // Cambiado después de firmar.
    {
        let mut s = f.served.lock().unwrap();
        s.manifest = String::from_utf8(s.manifest.clone()).unwrap().replace("1.2.0", "9.9.9").into_bytes();
    }
    assert!(matches!(updater(&f, "1.0.0").check().await, Err(UpdateError::Untrusted(_))));
    // Firmado por otra llave.
    let other = SigningKey::from_bytes(&[8u8; 32]);
    let (b, s) = sign_manifest(&manifest(&f.base, "9.9.9", "1.0.0", "estable", NEW_APP), &other);
    *f.served.lock().unwrap() = Served { manifest: b, sig: s, app: NEW_APP.to_vec(), app_status: 200 };
    assert!(matches!(updater(&f, "1.0.0").check().await, Err(UpdateError::Untrusted(_))));
}

#[tokio::test]
async fn un_manifiesto_de_otro_canal_no_pasa() {
    let f = fake("1.2.0", "1.0.0").await;
    let (b, s) = sign_manifest(&manifest(&f.base, "1.2.0", "1.0.0", "pruebas", NEW_APP), &key());
    {
        let mut sv = f.served.lock().unwrap();
        sv.manifest = b;
        sv.sig = s;
    }
    assert!(matches!(updater(&f, "1.0.0").check().await, Err(UpdateError::Untrusted(_))));
}

#[tokio::test]
async fn el_archivo_tiene_que_salir_del_servidor_de_descargas() {
    let f = fake("1.2.0", "1.0.0").await;
    let mut m = manifest(&f.base, "1.2.0", "1.0.0", "estable", NEW_APP);
    m.platforms.get_mut(platform_name()).unwrap().app.url = "http://127.0.0.1:1/otro/app".into();
    let (b, s) = sign_manifest(&m, &key());
    {
        let mut sv = f.served.lock().unwrap();
        sv.manifest = b;
        sv.sig = s;
    }
    assert!(matches!(updater(&f, "1.0.0").check().await, Err(UpdateError::Untrusted(_))));
}

#[tokio::test]
async fn sin_servidor_es_un_error_de_red() {
    let u = Updater::new(
        Config {
            base_url: "http://127.0.0.1:1/descargas".into(),
            channel: "estable".into(),
            platform: platform_name().into(),
            installed: "1.0.0".into(),
            user_agent: "t".into(),
        },
        key().verifying_key(),
    );
    assert!(matches!(u.check().await, Err(UpdateError::Network)));
}

#[tokio::test]
async fn descarga_verifica_y_deja_la_app_lista() {
    let f = fake("1.2.0", "1.0.0").await;
    let u = updater(&f, "1.1.0");
    let o = u.check().await.unwrap().unwrap();
    let t = tempfile::tempdir().unwrap();
    let mut seen = vec![];
    let path = u.download(&o, t.path(), &mut |a, b| seen.push((a, b))).await.unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), NEW_APP);
    assert_eq!(seen.last(), Some(&(NEW_APP.len() as u64, NEW_APP.len() as u64)));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o755);
    }
    // Una segunda vez la reutiliza sin volver a bajarla.
    f.served.lock().unwrap().app_status = 500;
    assert_eq!(u.download(&o, t.path(), &mut |_, _| {}).await.unwrap(), path);
}

#[tokio::test]
async fn una_descarga_alterada_o_cortada_se_rechaza_y_no_deja_nada() {
    let f = fake("1.2.0", "1.0.0").await;
    let u = updater(&f, "1.1.0");
    let o = u.check().await.unwrap().unwrap();
    let t = tempfile::tempdir().unwrap();
    let leftovers = || std::fs::read_dir(t.path().join("1.2.0")).map(|d| d.count()).unwrap_or(0);
    // Mismo tamaño, otro contenido.
    let mut tampered = NEW_APP.to_vec();
    tampered[3] ^= 0xff;
    f.served.lock().unwrap().app = tampered;
    assert!(matches!(u.download(&o, t.path(), &mut |_, _| {}).await, Err(UpdateError::BadDownload("sha256"))));
    assert_eq!(leftovers(), 0);
    // Más larga de lo declarado.
    f.served.lock().unwrap().app = [NEW_APP, b"extra"].concat();
    assert!(matches!(u.download(&o, t.path(), &mut |_, _| {}).await, Err(UpdateError::BadDownload("tamaño"))));
    // Más corta.
    f.served.lock().unwrap().app = NEW_APP[..10].to_vec();
    assert!(matches!(u.download(&o, t.path(), &mut |_, _| {}).await, Err(UpdateError::BadDownload("tamaño"))));
    // El servidor falla.
    f.served.lock().unwrap().app_status = 404;
    assert!(matches!(u.download(&o, t.path(), &mut |_, _| {}).await, Err(UpdateError::Http(404))));
    assert_eq!(leftovers(), 0);
}

#[tokio::test]
async fn un_archivo_ya_bajado_pero_dañado_se_vuelve_a_bajar() {
    let f = fake("1.2.0", "1.0.0").await;
    let u = updater(&f, "1.1.0");
    let o = u.check().await.unwrap().unwrap();
    let t = tempfile::tempdir().unwrap();
    let path = u.download(&o, t.path(), &mut |_, _| {}).await.unwrap();
    std::fs::write(&path, b"corrupto").unwrap();
    let again = u.download(&o, t.path(), &mut |_, _| {}).await.unwrap();
    assert_eq!(std::fs::read(again).unwrap(), NEW_APP);
}

// --- reemplazo del programa ---------------------------------------------------------------

fn installed(dir: &Path) -> Install {
    let exe = dir.join("el-launcher");
    std::fs::write(&exe, b"version vieja").unwrap();
    std::fs::write(dir.join("install.json"), serde_json::json!({ "version": "1.0.0", "exe": exe }).to_string()).unwrap();
    detect_install(&exe).expect("instalación")
}

#[test]
fn solo_se_actualiza_una_instalacion_del_instalador_propio() {
    let t = tempfile::tempdir().unwrap();
    let i = installed(t.path());
    assert_eq!(i.exe, t.path().canonicalize().unwrap().join("el-launcher"));
    // Un ejecutable suelto (sin recibo) o que no es el del recibo no se toca.
    let loose = tempfile::tempdir().unwrap();
    std::fs::write(loose.path().join("el-launcher"), b"x").unwrap();
    assert_eq!(detect_install(&loose.path().join("el-launcher")), None);
    std::fs::write(t.path().join("otro"), b"x").unwrap();
    assert_eq!(detect_install(&t.path().join("otro")), None);
    assert_eq!(detect_install(&t.path().join("no-existe")), None);
}

#[test]
fn el_reemplazo_pone_la_version_nueva_y_anota_el_recibo() {
    let t = tempfile::tempdir().unwrap();
    let i = installed(t.path());
    std::fs::create_dir_all(i.staging().join("1.2.0")).unwrap();
    let staged = i.staging().join("1.2.0/app");
    std::fs::write(&staged, NEW_APP).unwrap();
    apply::apply(&i, &staged, "1.2.0").unwrap();
    assert_eq!(std::fs::read(&i.exe).unwrap(), NEW_APP);
    assert_eq!(std::fs::read(t.path().join("el-launcher.old")).unwrap(), b"version vieja");
    let receipt: serde_json::Value = serde_json::from_slice(&std::fs::read(t.path().join("install.json")).unwrap()).unwrap();
    assert_eq!(receipt["version"], "1.2.0");
    // Al arrancar la versión nueva se limpia lo viejo y lo bajado.
    assert!(apply::cleanup_after_update(&i));
    assert!(!t.path().join("el-launcher.old").exists() && !i.staging().exists());
    assert!(!apply::cleanup_after_update(&i));
}

#[test]
fn si_el_reemplazo_falla_el_programa_queda_como_estaba() {
    let t = tempfile::tempdir().unwrap();
    let i = installed(t.path());
    let missing = i.staging().join("no-existe");
    assert!(matches!(apply::apply(&i, &missing, "1.2.0"), Err(UpdateError::Swap(_))));
    assert_eq!(std::fs::read(&i.exe).unwrap(), b"version vieja");
    // Un destino que no se puede escribir en el segundo paso: se deshace el primero.
    let staged = t.path().join("staged");
    std::fs::write(&staged, NEW_APP).unwrap();
    std::fs::create_dir(t.path().join("el-launcher.old")).unwrap(); // ocupa el nombre del respaldo con una carpeta
    std::fs::write(t.path().join("el-launcher.old").join("x"), b"x").unwrap();
    let _ = apply::apply(&i, &staged, "1.2.0");
    assert!(i.exe.exists(), "el programa siempre queda en su lugar");
}

#[cfg(unix)]
#[test]
fn espera_a_que_termine_el_proceso() {
    let mut child = std::process::Command::new("sleep").arg("0.4").spawn().unwrap();
    let pid = child.id();
    assert!(!apply::wait_for_exit(pid, Duration::from_millis(50)), "sigue vivo");
    let waiter = std::thread::spawn(move || apply::wait_for_exit(pid, Duration::from_secs(5)));
    child.wait().unwrap();
    assert!(waiter.join().unwrap());
    assert!(apply::wait_for_exit(u32::MAX - 1, Duration::from_millis(50)), "un pid que no existe ya terminó");
}

// --- prueba de la versión nueva y vuelta atrás ---------------------------------------------

/// Un programa ya reemplazado: `el-launcher` es la versión nueva y `el-launcher.old` la anterior.
fn updated(dir: &Path) -> Install {
    let i = installed(dir);
    std::fs::create_dir_all(i.staging().join("1.2.0")).unwrap();
    let staged = i.staging().join("1.2.0/app");
    std::fs::write(&staged, NEW_APP).unwrap();
    apply::apply(&i, &staged, "1.2.0").unwrap();
    i
}

fn shell(script: &str) -> std::process::Child {
    #[cfg(unix)]
    let mut cmd = std::process::Command::new("sh");
    #[cfg(unix)]
    cmd.arg("-c").arg(script);
    #[cfg(windows)]
    let mut cmd = std::process::Command::new("cmd");
    #[cfg(windows)]
    cmd.arg("/C").arg(script);
    cmd.spawn().unwrap()
}

fn sleeper(secs: u32) -> std::process::Child {
    if cfg!(windows) {
        shell(&format!("ping -n {} 127.0.0.1 >nul", secs + 1))
    } else {
        shell(&format!("sleep {secs}"))
    }
}

#[test]
fn la_vuelta_atras_pone_la_version_anterior_y_deja_la_fallida_en_pausa() {
    let t = tempfile::tempdir().unwrap();
    let i = updated(t.path());
    assert_eq!(trial::skipped(&i), None);
    trial::rollback(&i, "1.0.0", "1.2.0").unwrap();
    assert_eq!(std::fs::read(&i.exe).unwrap(), b"version vieja");
    assert!(!i.old().exists(), "la anterior volvió a su lugar");
    assert!(!i.failed().exists(), "la fallida se borra si se puede");
    let receipt: serde_json::Value = serde_json::from_slice(&std::fs::read(t.path().join("install.json")).unwrap()).unwrap();
    assert_eq!(receipt["version"], "1.0.0");
    assert_eq!(trial::skipped(&i).as_deref(), Some("1.2.0"));
    // Sin `.old` no hay a qué volver: error y el programa no se toca.
    assert!(matches!(trial::rollback(&i, "1.0.0", "1.2.0"), Err(UpdateError::Swap(_))));
    assert_eq!(std::fs::read(&i.exe).unwrap(), b"version vieja");
}

#[test]
fn la_pausa_de_una_version_vence() {
    let t = tempfile::tempdir().unwrap();
    let i = installed(t.path());
    std::fs::write(t.path().join(".update-skip.json"), r#"{"version":"1.2.0","untilUnix":1}"#).unwrap();
    assert_eq!(trial::skipped(&i), None, "vencida");
    std::fs::write(t.path().join(".update-skip.json"), "basura").unwrap();
    assert_eq!(trial::skipped(&i), None, "ilegible = sin pausa");
}

#[test]
fn el_vigilante_es_una_copia_de_la_version_anterior() {
    let t = tempfile::tempdir().unwrap();
    let i = updated(t.path());
    let w = trial::prepare_watch(&i).unwrap();
    assert_eq!(std::fs::read(&w).unwrap(), b"version vieja");
    assert!(i.old().exists(), "el .old sigue para la vuelta atrás");
    // La limpieza tras confirmar la versión nueva se lleva también la copia y la marca.
    trial::mark_healthy(&i, "1.2.0").unwrap();
    std::fs::write(i.failed(), b"x").unwrap();
    assert!(apply::cleanup_after_update(&i));
    assert!(!w.exists() && !i.failed().exists() && !trial::healthy_path(&i).exists());
}

#[test]
fn la_version_nueva_que_avisa_queda_puesta() {
    let t = tempfile::tempdir().unwrap();
    let i = updated(t.path());
    // El proceso sigue vivo y, a los 300 ms, «pinta» y deja la marca (como `window_ready`).
    let mut child = sleeper(5);
    let i2 = i.clone();
    let marker = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        trial::mark_healthy(&i2, "1.2.0").unwrap();
    });
    assert_eq!(trial::supervise(&mut child, &i, "1.2.0", Duration::from_secs(10)), trial::Outcome::Healthy);
    marker.join().unwrap();
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn la_marca_de_otra_version_no_cuenta() {
    let t = tempfile::tempdir().unwrap();
    let i = updated(t.path());
    trial::mark_healthy(&i, "0.9.0").unwrap();
    let mut child = sleeper(3);
    assert_eq!(trial::supervise(&mut child, &i, "1.2.0", Duration::from_millis(600)), trial::Outcome::TimedOut);
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn la_version_nueva_que_se_cierra_sin_avisar_falla() {
    let t = tempfile::tempdir().unwrap();
    let i = updated(t.path());
    let mut child = shell("exit 3");
    assert_eq!(trial::supervise(&mut child, &i, "1.2.0", Duration::from_secs(10)), trial::Outcome::Exited);
}

#[tokio::test]
async fn una_pagina_web_en_lugar_del_manifiesto_es_que_no_hay_nada_publicado() {
    let app = axum::Router::new().fallback(|| async { axum::response::Html("<!doctype html><html></html>") });
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/descargas", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    let u = Updater::new(
        Config { base_url: base, channel: "pruebas".into(), platform: platform_name().into(), installed: "0.1.0".into(), user_agent: "t".into() },
        key().verifying_key(),
    );
    assert!(matches!(u.check().await, Err(UpdateError::NotPublished)));
}
