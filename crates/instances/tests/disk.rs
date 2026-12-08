//! Instancias en una carpeta temporal: crear, leer, renombrar, ajustes, duplicar y borrar.

use launcher_core::instance::{InstanceOptions, Memory, Resolution};
use launcher_core::layout::Layout;
use launcher_core::loader::{LoaderKind, LoaderRef};
use launcher_instances::{self as inst, Error};

fn layout() -> (tempfile::TempDir, Layout) {
    let dir = tempfile::tempdir().unwrap();
    let l = Layout::new(dir.path());
    (dir, l)
}

#[test]
fn create_and_list() {
    let (_d, l) = layout();
    assert!(inst::list(&l).is_empty());
    let a = inst::create(&l, "  Serie de Invierno ", "1.21.4", None, 100).unwrap();
    assert_eq!(a.folder, "serie-de-invierno");
    assert_eq!(a.config.name, "Serie de Invierno");
    assert!(l.instance_game_dir(&a.folder).is_dir());
    // Mismo nombre: otra carpeta.
    let b = inst::create(&l, "Serie de invierno", "26.3", None, 200).unwrap();
    assert_eq!(b.folder, "serie-de-invierno-2");
    let c = inst::create(&l, "alfa", "26.3", None, 300).unwrap();
    let names: Vec<_> = inst::list(&l).into_iter().map(|i| i.folder).collect();
    assert_eq!(names, vec![c.folder, a.folder.clone(), b.folder]);
    assert_eq!(inst::load(&l, &a.folder).unwrap(), a);
    assert_eq!(inst::using_version(&l, "26.3"), 2);
}

#[test]
fn loader_on_create_and_change() {
    let (_d, l) = layout();
    let fabric = LoaderRef { kind: LoaderKind::Fabric, version: "0.16.10".into() };
    let a = inst::create(&l, "Con mods", "1.21.4", Some(fabric.clone()), 0).unwrap();
    assert_eq!(inst::load(&l, &a.folder).unwrap().config.loader, Some(fabric));
    assert_eq!(inst::using_profile(&l, "fabric-loader-0.16.10-1.21.4"), 1);
    assert!(inst::game_dir_empty(&l, &a.folder));
    std::fs::write(l.instance_game_dir(&a.folder).join("options.txt"), b"x").unwrap();
    assert!(!inst::game_dir_empty(&l, &a.folder));

    // Cambiar a Forge y luego quitar el loader: los ajustes y la carpeta quedan.
    let forge = LoaderRef { kind: LoaderKind::Forge, version: "1.21.4-54.1.22".into() };
    let b = inst::set_loader(&l, &a.folder, Some(forge.clone())).unwrap();
    assert_eq!((b.folder.as_str(), b.config.loader.as_ref()), (a.folder.as_str(), Some(&forge)));
    assert_eq!(inst::using_profile(&l, "fabric-loader-0.16.10-1.21.4"), 0);
    let c = inst::set_loader(&l, &a.folder, None).unwrap();
    assert_eq!(c.config.loader, None);
    assert_eq!(inst::using_profile(&l, "1.21.4"), 0, "sin loader no cuenta como loader");

    let bad = LoaderRef { kind: LoaderKind::Fabric, version: "../x".into() };
    assert!(matches!(inst::create(&l, "x", "1.21.4", Some(bad.clone()), 0), Err(Error::BadLoader)));
    assert!(matches!(inst::set_loader(&l, &a.folder, Some(bad)), Err(Error::BadLoader)));
}

#[test]
fn bad_input_is_refused() {
    let (_d, l) = layout();
    assert!(matches!(inst::create(&l, "   ", "1.21.4", None, 0), Err(Error::BadName)));
    assert!(matches!(inst::create(&l, "x", "../1.21.4", None, 0), Err(Error::BadVersion)));
    assert!(matches!(inst::load(&l, "../afuera"), Err(Error::NotFound)));
    assert!(matches!(inst::load(&l, "no-existe"), Err(Error::NotFound)));
    assert!(matches!(inst::rename(&l, "no-existe", "x"), Err(Error::NotFound)));
}

#[test]
fn broken_and_foreign_folders_are_skipped() {
    let (_d, l) = layout();
    inst::create(&l, "buena", "1.21.4", None, 0).unwrap();
    std::fs::create_dir_all(l.instance_dir("rota")).unwrap();
    std::fs::write(l.instance_config("rota"), b"{roto").unwrap();
    std::fs::create_dir_all(l.instances_dir().join("Carpeta Ajena")).unwrap();
    std::fs::create_dir_all(l.instances_dir().join(".copiando-x")).unwrap();
    let list = inst::list(&l);
    assert_eq!(list.len(), 1);
    assert!(matches!(inst::load(&l, "rota"), Err(Error::BadData(_))));
    // Una carpeta ajena con el mismo nombre no se pisa.
    std::fs::create_dir_all(l.instance_dir("otra")).unwrap();
    assert_eq!(inst::create(&l, "Otra", "1.21.4", None, 0).unwrap().folder, "otra-2");
}

#[test]
fn rename_keeps_folder_and_options() {
    let (_d, l) = layout();
    let a = inst::create(&l, "Uno", "1.21.4", None, 0).unwrap();
    let opts = InstanceOptions {
        memory: Memory::Fixed { mb: 4096 },
        java_path: Some("/opt/java/bin/java".into()),
        jvm_args: "-Dx=\"a b\"".into(),
        resolution: Some(Resolution { width: 1280, height: 720 }),
    };
    inst::set_options(&l, &a.folder, opts.clone()).unwrap();
    let r = inst::rename(&l, &a.folder, "Dos").unwrap();
    assert_eq!(r.folder, "uno");
    assert_eq!(r.config.name, "Dos");
    assert_eq!(inst::load(&l, "uno").unwrap().config.options, opts);
    assert!(matches!(inst::rename(&l, "uno", ""), Err(Error::BadName)));
    let bad = InstanceOptions { memory: Memory::Fixed { mb: 10 }, ..Default::default() };
    assert_eq!(inst::set_options(&l, "uno", bad).unwrap_err().code(), "bad_memory");
}

#[test]
fn duplicate_copies_everything() {
    let (_d, l) = layout();
    let a = inst::create(&l, "Original", "1.21.4", None, 10).unwrap();
    let world = l.instance_game_dir(&a.folder).join("saves").join("Mundo");
    std::fs::create_dir_all(&world).unwrap();
    std::fs::write(world.join("level.dat"), b"datos").unwrap();
    inst::set_options(&l, &a.folder, InstanceOptions { memory: Memory::Fixed { mb: 3072 }, ..Default::default() }).unwrap();

    let b = inst::duplicate(&l, &a.folder, "Original (copia)", 20).unwrap();
    assert_eq!(b.folder, "original-copia");
    assert_eq!(b.config.name, "Original (copia)");
    assert_eq!(b.config.created, 20);
    assert_eq!(b.config.version, "1.21.4");
    assert_eq!(b.config.options.memory, Memory::Fixed { mb: 3072 });
    let copied = l.instance_game_dir(&b.folder).join("saves").join("Mundo").join("level.dat");
    assert_eq!(std::fs::read(copied).unwrap(), b"datos");
    // El original queda igual.
    assert_eq!(inst::load(&l, &a.folder).unwrap().config.name, "Original");
    assert!(!l.instances_dir().join(".copiando-original-copia").exists());
}

#[test]
fn delete_uses_the_given_remover() {
    let (_d, l) = layout();
    let a = inst::create(&l, "Borrar", "1.21.4", None, 0).unwrap();
    let mut seen = None;
    inst::delete_with(&l, &a.folder, |p| {
        seen = Some(p.to_path_buf());
        std::fs::remove_dir_all(p).map_err(Error::from)
    })
    .unwrap();
    assert_eq!(seen.unwrap(), l.instance_dir("borrar"));
    assert!(inst::list(&l).is_empty());
    assert!(matches!(inst::delete_with(&l, "borrar", |_| Ok(())), Err(Error::NotFound)));
    let failed = inst::delete_with(&l, &inst::create(&l, "x", "1.21.4", None, 0).unwrap().folder, |_| Err(Error::Trash("sin papelera".into())));
    assert_eq!(failed.unwrap_err().code(), "trash_failed");
}

/// Papelera real del sistema (solo si se pide): `LAUNCHER_TRASH_DIR` debe estar en el mismo disco que la papelera
/// de la persona (por ejemplo, dentro de su carpeta personal).
#[test]
#[ignore]
fn real_trash() {
    let base = std::env::var("LAUNCHER_TRASH_DIR").expect("falta LAUNCHER_TRASH_DIR");
    let dir = tempfile::tempdir_in(base).unwrap();
    let l = Layout::new(dir.path());
    let a = inst::create(&l, "Prueba papelera", "1.21.4", None, 0).unwrap();
    std::fs::write(l.instance_game_dir(&a.folder).join("options.txt"), b"x").unwrap();
    inst::delete(&l, &a.folder).unwrap();
    assert!(!l.instance_dir(&a.folder).exists());
    assert!(inst::list(&l).is_empty());
}
