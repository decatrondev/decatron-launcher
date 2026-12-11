use std::cell::{Cell, RefCell};
use std::io::Write;

use sha2::Digest;

use super::*;
use crate::{install, Extras, Options, Payload};

struct Pc {
    _t: tempfile::TempDir,
    root: PathBuf,
    l: Layout,
    d: AppDirs,
    trashed: RefCell<Vec<PathBuf>>,
    forgot: Cell<bool>,
}

fn put(p: impl AsRef<Path>) {
    std::fs::create_dir_all(p.as_ref().parent().unwrap()).unwrap();
    std::fs::write(p, b"x").unwrap();
}

/// Un equipo con el launcher instalado y usado.
fn pc() -> Pc {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().to_path_buf();
    std::fs::create_dir_all(root.join("Escritorio")).unwrap();
    let l = Layout { install_dir: root.join("opt/app"), menu_dir: root.join("apps"), desktop_dir: Some(root.join("Escritorio")) };
    let raw = b"#!/bin/sh\n";
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    e.write_all(raw).unwrap();
    let gz = e.finish().unwrap();
    put(root.join("setup"));
    install(
        &l,
        &Options { desktop_shortcut: true },
        &Payload { gz: &gz, sha256: &hex::encode(sha2::Sha256::digest(raw)), size: raw.len() as u64 },
        &Extras { uninstaller_src: Some(&root.join("setup")), register_in_system: false },
        &mut |_| {},
    )
    .unwrap();
    let (config, data, webview) = (root.join("cfg").join(APP_IDENTIFIER), root.join("data").join(APP_IDENTIFIER), root.join("local").join(APP_IDENTIFIER));
    for f in ["accounts.json", "accounts.key"] {
        put(config.join(f));
    }
    std::fs::write(config.join("settings.json"), b"{}").unwrap();
    put(webview.join("EBWebView/x"));
    put(data.join("logs/updates.log"));
    fill(&data);
    Pc { _t: t, root, l, d: AppDirs { config, data, webview: Some(webview) }, trashed: RefCell::default(), forgot: Cell::new(false) }
}

fn fill(data: &Path) {
    put(data.join("instances/serie/minecraft/saves/mundo/level.dat"));
    for n in GAME_FILES {
        put(data.join(n).join("x"));
    }
}

impl Pc {
    fn run(&self, remove_data: bool) -> Result<(), SetupError> {
        self.run_with(remove_data, &|p| {
            self.trashed.borrow_mut().push(p.to_path_buf());
            std::fs::remove_dir_all(p).map_err(|e| e.to_string())
        })
    }
    fn run_with(&self, remove_data: bool, trash: &dyn Fn(&Path) -> Result<(), String>) -> Result<(), SetupError> {
        let forget = || self.forgot.set(true);
        let mut last = 0;
        uninstall(&self.l, Some(&self.d), &UninstallOptions { remove_data }, &System { trash, forget_key: &forget }, &mut |p| {
            assert!(p.percent >= last, "el avance solo sube");
            last = p.percent;
        })?;
        assert_eq!(last, 100);
        Ok(())
    }
    fn program_gone(&self) -> bool {
        !self.l.install_dir.exists() && !self.l.menu_entry().unwrap().exists() && !self.l.desktop_entry().unwrap().exists()
    }
}

#[test]
fn sin_la_casilla_quita_programa_y_sesiones_y_deja_los_mundos() {
    let p = pc();
    put(p.l.menu_dir.join("otra-app.desktop"));
    p.run(false).unwrap();
    assert!(p.program_gone() && p.forgot.get());
    assert!(p.l.menu_dir.join("otra-app.desktop").exists(), "lo ajeno queda");
    assert!(!p.d.config.join("accounts.json").exists() && !p.d.config.join("accounts.key").exists());
    assert!(!p.d.webview.as_ref().unwrap().exists());
    assert!(p.d.config.join("settings.json").exists(), "los ajustes quedan para reinstalar");
    assert!(p.d.data.join("instances/serie/minecraft/saves/mundo/level.dat").exists() && p.d.data.join("versions/x").exists());
    assert!(p.trashed.borrow().is_empty());
}

#[test]
fn con_la_casilla_los_mundos_van_a_la_papelera_y_no_queda_nada() {
    let p = pc();
    p.run(true).unwrap();
    assert!(p.program_gone());
    assert_eq!(*p.trashed.borrow(), [p.d.data.join("instances")]);
    assert!(!p.d.data.exists() && !p.d.config.exists());
}

#[test]
fn lo_que_no_es_del_launcher_no_se_borra() {
    let p = pc();
    put(p.d.data.join("mis-notas.txt"));
    p.run(true).unwrap();
    assert!(p.d.data.join("mis-notas.txt").exists());
}

#[test]
fn en_una_carpeta_elegida_todo_va_a_la_papelera_y_lo_ajeno_queda() {
    let p = pc();
    let mine = p.root.join("Juegos");
    fill(&mine);
    put(mine.join("fotos/a.png"));
    std::fs::write(p.d.config.join("settings.json"), serde_json::json!({ "dataDir": mine }).to_string()).unwrap();
    assert_eq!(read_plan(&p.l, Some(&p.d)).unwrap().data_dir, Some(mine.clone()));
    p.run(true).unwrap();
    assert_eq!(p.trashed.borrow().len(), 1 + GAME_FILES.len());
    assert!(mine.join("fotos/a.png").exists());
    // Lo que hubiera en la carpeta de antes no se toca: la persona ya no la usa y puede tener mundos.
    assert!(p.d.data.join("instances/serie").exists());
}

#[test]
fn si_la_papelera_falla_no_se_toca_nada() {
    let p = pc();
    let e = p.run_with(true, &|_| Err("sin papelera".into())).unwrap_err();
    assert_eq!(e.code(), "TRASH");
    assert!(p.l.exe().exists() && p.d.config.join("accounts.json").exists() && p.d.data.join("versions/x").exists());
    assert!(!p.forgot.get());
    p.run(true).unwrap();
}

#[test]
fn un_enlace_no_se_sigue() {
    let p = pc();
    let real = p.root.join("real");
    put(real.join("a.txt"));
    std::fs::remove_dir_all(p.d.data.join("versions")).unwrap();
    std::os::unix::fs::symlink(&real, p.d.data.join("versions")).unwrap();
    p.run(true).unwrap();
    assert!(real.join("a.txt").exists());
}

#[test]
fn sin_recibo_no_desinstala_nada() {
    let p = pc();
    std::fs::remove_file(p.l.install_dir.join(RECEIPT_FILE)).unwrap();
    assert!(matches!(read_plan(&p.l, Some(&p.d)), Err(SetupError::NotInstalled)));
    assert!(matches!(p.run(true), Err(SetupError::NotInstalled)));
    assert!(p.l.exe().exists() && p.d.data.join("instances").exists());
}

#[test]
fn el_plan_dice_si_hay_datos() {
    let p = pc();
    assert_eq!(read_plan(&p.l, Some(&p.d)).unwrap().data_dir, Some(p.d.data.clone()));
    std::fs::remove_dir_all(&p.d.data).unwrap();
    assert_eq!(read_plan(&p.l, Some(&p.d)).unwrap().data_dir, None);
}

#[test]
fn con_la_app_abierta_no_se_toca_nada() {
    let p = pc();
    std::fs::copy("/bin/sleep", p.l.exe()).unwrap();
    let mut child = std::process::Command::new(p.l.exe()).arg("30").spawn().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert!(read_plan(&p.l, None).unwrap().running);
    assert!(matches!(p.run(true), Err(SetupError::AppRunning)));
    assert!(p.l.exe().exists() && p.trashed.borrow().is_empty());
    child.kill().unwrap();
    child.wait().unwrap();
    p.run(false).unwrap();
}

#[test]
fn si_falla_a_mitad_se_puede_reintentar() {
    use std::os::unix::fs::PermissionsExt;
    let p = pc();
    let sub = p.l.install_dir.join("trabada");
    put(sub.join("x/f"));
    std::fs::set_permissions(&sub, std::fs::Permissions::from_mode(0o500)).unwrap();
    if p.run(false).is_err() {
        assert!(p.l.install_dir.join(RECEIPT_FILE).exists(), "el recibo queda");
        std::fs::set_permissions(&sub, std::fs::Permissions::from_mode(0o755)).unwrap();
        p.run(false).unwrap();
    }
    assert!(p.program_gone());
}
