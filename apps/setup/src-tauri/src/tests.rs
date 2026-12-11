use std::io::Write;
use std::path::Path;

use super::*;
use crate::platform::desktop_entry_text;

fn gz(raw: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    e.write_all(raw).unwrap();
    e.finish().unwrap()
}

fn sha(raw: &[u8]) -> String {
    hex::encode(Sha256::digest(raw))
}

/// Un usuario con su carpeta propia (el entorno decide dónde instala).
fn layout_in(root: &Path, with_desktop: bool) -> Layout {
    let desktop = root.join("Escritorio");
    if with_desktop {
        std::fs::create_dir_all(&desktop).unwrap();
    }
    Layout {
        install_dir: root.join("opt/app"),
        menu_dir: root.join("share/applications"),
        desktop_dir: with_desktop.then_some(desktop),
    }
}

fn run(layout: &Layout, opts: Options, raw: &[u8]) -> Result<(Receipt, Vec<Progress>), SetupError> {
    let z = gz(raw);
    let payload = Payload { gz: &z, sha256: &sha(raw), size: raw.len() as u64 };
    let mut seen = vec![];
    let r = install(layout, &opts, &payload, &Extras::default(), &mut |p| seen.push(p))?;
    Ok((r, seen))
}

const ALL: Options = Options { desktop_shortcut: true };
const NONE: Options = Options { desktop_shortcut: false };

#[test]
fn instala_el_programa_los_accesos_y_el_recibo() {
    let t = tempfile::tempdir().unwrap();
    let l = layout_in(t.path(), true);
    let raw: Vec<u8> = (0..2_000_000u32).map(|i| (i % 251) as u8).collect();
    let (r, seen) = run(&l, ALL, &raw).unwrap();

    assert_eq!(std::fs::read(l.exe()).unwrap(), raw);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(l.exe()).unwrap().permissions().mode() & 0o777, 0o755);
    }
    assert_eq!(r.shortcuts.len(), 2);
    for s in &r.shortcuts {
        assert!(s.is_file(), "{}", s.display());
    }
    assert_eq!(read_receipt(&l.install_dir).unwrap(), r);
    assert_eq!(r.version, VERSION);
    // El avance solo sube, termina en 100 y pasa por las tres fases en orden.
    assert!(seen.windows(2).all(|w| w[0].percent <= w[1].percent));
    assert_eq!(seen.last().unwrap().percent, 100);
    let phases: Vec<Phase> = seen.iter().map(|p| p.phase).fold(vec![], |mut a, p| {
        if a.last() != Some(&p) {
            a.push(p)
        }
        a
    });
    assert_eq!(phases, [Phase::Copy, Phase::Shortcuts, Phase::Prepare]);
    // Sin archivos temporales sueltos.
    let names: Vec<_> = std::fs::read_dir(&l.install_dir).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert!(names.iter().all(|n| !n.to_string_lossy().ends_with(".new") && !n.to_string_lossy().ends_with(".tmp")), "{names:?}");
}

#[test]
fn sin_las_opciones_solo_queda_el_menu() {
    let t = tempfile::tempdir().unwrap();
    let l = layout_in(t.path(), true);
    let (r, _) = run(&l, NONE, b"programa").unwrap();
    assert_eq!(r.shortcuts, vec![l.menu_entry().unwrap()]);
    assert!(!l.desktop_entry().unwrap().exists());
}

#[test]
fn sin_carpeta_de_escritorio_no_falla() {
    let t = tempfile::tempdir().unwrap();
    let l = layout_in(t.path(), false);
    let (r, _) = run(&l, ALL, b"programa").unwrap();
    assert_eq!(r.shortcuts.len(), 1); // solo el menú
}

#[test]
fn reinstalar_reemplaza_el_programa_y_respeta_lo_que_ya_no_se_quiere() {
    let t = tempfile::tempdir().unwrap();
    let l = layout_in(t.path(), true);
    run(&l, ALL, b"version vieja").unwrap();
    assert!(l.desktop_entry().unwrap().exists());
    std::fs::create_dir_all(l.install_dir.join(".update")).unwrap();
    std::fs::write(l.install_dir.join(".update-skip.json"), b"{}").unwrap();
    let (r, _) = run(&l, NONE, b"version nueva").unwrap();
    assert_eq!(std::fs::read(l.exe()).unwrap(), b"version nueva");
    assert!(!l.desktop_entry().unwrap().exists(), "el acceso que ya no se quiere se quita");
    assert_eq!(r.shortcuts.len(), 1);
    assert!(!l.install_dir.join(".update").exists() && !l.install_dir.join(".update-skip.json").exists());
}

#[test]
fn una_carga_danada_no_deja_nada_a_medias() {
    let t = tempfile::tempdir().unwrap();
    let l = layout_in(t.path(), true);
    run(&l, NONE, b"programa bueno").unwrap();
    // Huella que no corresponde.
    let z = gz(b"otro contenido");
    let bad = Payload { gz: &z, sha256: &sha(b"lo que se esperaba"), size: 14 };
    let err = install(&l, &NONE, &bad, &Extras::default(), &mut |_| {}).unwrap_err();
    assert!(matches!(err, SetupError::PayloadCorrupt));
    assert_eq!(err.code(), "PAYLOAD_CORRUPT");
    // Tamaño que no corresponde.
    let bad = Payload { gz: &z, sha256: &sha(b"otro contenido"), size: 99 };
    assert!(matches!(install(&l, &NONE, &bad, &Extras::default(), &mut |_| {}), Err(SetupError::PayloadCorrupt)));
    // Gzip cortado.
    let cut = &z[..z.len() / 2];
    let bad = Payload { gz: cut, sha256: &sha(b"otro contenido"), size: 14 };
    assert!(matches!(install(&l, &NONE, &bad, &Extras::default(), &mut |_| {}), Err(SetupError::PayloadCorrupt)));
    // El programa anterior sigue intacto y no quedó el temporal.
    assert_eq!(std::fs::read(l.exe()).unwrap(), b"programa bueno");
    assert!(!l.install_dir.join(format!(".{}.new", Layout::exe_name())).exists());
}

#[test]
fn el_texto_del_acceso_escapa_la_ruta() {
    let t = desktop_entry_text(
        "Mi App",
        "Juego",
        Path::new("/home/ana maría/.local/opt/s\"x$y/mi-app"),
        Path::new("/i/icon.png"),
        Path::new("/o/uninstall"),
    );
    assert!(t.starts_with("[Desktop Entry]\nType=Application\n"));
    assert!(t.contains("Exec=\"/home/ana maría/.local/opt/s\\\\\"x\\\\$y/mi-app\"\n"), "{t}");
    assert!(t.contains("Icon=/i/icon.png\n") && t.contains("Terminal=false\n"));
    assert!(t.contains("Actions=Uninstall;") && t.contains("[Desktop Action Uninstall]\n"));
    assert!(t.contains("Exec=\"/o/uninstall\" --uninstall\n"), "{t}");
}

#[test]
#[cfg(unix)]
fn el_escritorio_se_toma_de_user_dirs() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    let cfg = home.join("cfg");
    std::fs::create_dir_all(home.join("Escritorio")).unwrap();
    std::fs::create_dir_all(&cfg).unwrap();
    std::fs::write(cfg.join("user-dirs.dirs"), "XDG_DOCUMENTS_DIR=\"$HOME/Documentos\"\nXDG_DESKTOP_DIR=\"$HOME/Escritorio\"\n").unwrap();
    assert_eq!(super::platform::Layout::for_user_with(&home, &cfg, &home.join("share")).desktop_dir, Some(home.join("Escritorio")));
}

#[test]
fn la_carga_embebida_coincide_con_su_huella() {
    let p = embedded_payload();
    let mut raw = vec![];
    flate2::read::GzDecoder::new(p.gz).read_to_end(&mut raw).unwrap();
    assert_eq!(raw.len() as u64, p.size);
    assert_eq!(sha(&raw), p.sha256);
}
