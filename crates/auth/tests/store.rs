//! Las cuentas en disco: cifradas, con la llave en el almacén o en un archivo, y sin perderlas si el
//! almacén falla un rato.

use launcher_auth::store::{KeyIn, Store};
use launcher_auth::vault::{Key, Unavailable, Vault};
use launcher_auth::{MinecraftToken, Profile, Session};
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct Fake {
    key: Arc<Mutex<Option<Key>>>,
    off: Arc<Mutex<bool>>,
}

impl Vault for Fake {
    fn get(&self) -> Result<Option<Key>, Unavailable> {
        if *self.off.lock().unwrap() {
            return Err(Unavailable);
        }
        Ok(*self.key.lock().unwrap())
    }
    fn set(&self, key: &Key) -> Result<(), Unavailable> {
        self.get()?;
        *self.key.lock().unwrap() = Some(*key);
        Ok(())
    }
}

fn store(dir: &Path, v: &Fake) -> Store {
    Store { path: dir.join("accounts.json"), vault: Box::new(v.clone()) }
}

fn session(id: &str, name: &str) -> Session {
    Session {
        profile: Profile { id: id.into(), name: name.into(), skin: None },
        minecraft: MinecraftToken { access_token: "mc".into(), expires_in: 1 },
        refresh_token: format!("secreto-{id}"),
    }
}

fn save_two(s: &Store) -> KeyIn {
    let mut a = s.open().ok().unwrap().accounts;
    a.put(&session("a", "Ana"), 1);
    a.put(&session("b", "Beto"), 1);
    a.select("a");
    s.save(&a).unwrap()
}

#[test]
fn guarda_cifrado_con_la_llave_en_el_almacen() {
    let (dir, v) = (tempfile::tempdir().unwrap(), Fake::default());
    let s = store(dir.path(), &v);
    assert_eq!(save_two(&s), KeyIn::Vault);
    let raw = std::fs::read_to_string(&s.path).unwrap();
    assert!(!raw.contains("secreto") && !raw.contains("Ana"));
    assert!(!dir.path().join("accounts.key").exists());
    let o = s.open().ok().unwrap();
    assert_eq!(o.accounts.get("b").unwrap().refresh_token, "secreto-b");
    assert_eq!(o.accounts.active.as_deref(), Some("a"));
}

#[test]
fn almacen_bloqueado_no_borra_ni_pisa() {
    let (dir, v) = (tempfile::tempdir().unwrap(), Fake::default());
    let s = store(dir.path(), &v);
    save_two(&s);
    *v.off.lock().unwrap() = true;
    assert_eq!(s.open().err().unwrap().code(), "vault_locked");
    assert_eq!(s.save(&Default::default()).unwrap_err().code(), "vault_locked");
    *v.off.lock().unwrap() = false;
    assert_eq!(s.open().ok().unwrap().accounts.list.len(), 2);
}

#[test]
fn sin_almacen_usa_un_archivo_y_luego_se_muda() {
    let (dir, v) = (tempfile::tempdir().unwrap(), Fake::default());
    *v.off.lock().unwrap() = true;
    let s = store(dir.path(), &v);
    assert_eq!(save_two(&s), KeyIn::File);
    #[cfg(unix)]
    for f in ["accounts.json", "accounts.key"] {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(dir.path().join(f)).unwrap().permissions().mode() & 0o777, 0o600);
    }
    let a = s.open().ok().unwrap().accounts;
    assert_eq!(a.list.len(), 2);
    *v.off.lock().unwrap() = false;
    assert_eq!(s.save(&a).unwrap(), KeyIn::Vault);
    assert!(!dir.path().join("accounts.key").exists());
    assert_eq!(s.open().ok().unwrap().accounts.list.len(), 2);
}

#[test]
fn llave_perdida_o_archivo_danado_piden_entrar_de_nuevo() {
    let (dir, v) = (tempfile::tempdir().unwrap(), Fake::default());
    let s = store(dir.path(), &v);
    save_two(&s);
    *v.key.lock().unwrap() = None;
    assert!(s.open().ok().unwrap().lost);
    save_two(&s);
    std::fs::write(&s.path, b"{roto").unwrap();
    assert!(s.open().ok().unwrap().lost);
    assert_eq!(save_two(&s), KeyIn::Vault);
}

#[test]
fn elegir_y_quitar() {
    let (dir, v) = (tempfile::tempdir().unwrap(), Fake::default());
    let s = store(dir.path(), &v);
    save_two(&s);
    let mut a = s.open().ok().unwrap().accounts;
    assert!(!a.select("otra") && a.select("b"));
    a.put(&session("b", "Beto2"), 5);
    assert_eq!((a.list.len(), a.get("b").unwrap().name.as_str()), (2, "Beto2"));
    a.remove("b");
    assert_eq!(a.active.as_deref(), Some("a"));
    a.remove("a");
    assert_eq!(a.active, None);
}

#[test]
fn la_cuenta_de_decatron_se_guarda_cifrada_y_es_opcional() {
    use launcher_auth::decatron::User;
    use launcher_auth::store::{Accounts, DecatronAccount};
    // Un archivo de antes de L10 no la trae.
    let old: Accounts = serde_json::from_str(r#"{"active":null,"list":[]}"#).unwrap();
    assert!(old.decatron.is_none());
    let (dir, v) = (tempfile::tempdir().unwrap(), Fake::default());
    let s = store(dir.path(), &v);
    let user = User { id: "7".into(), login: "ana".into(), name: "Ana".into(), avatar: None };
    s.save(&Accounts { decatron: Some(DecatronAccount { user, refresh_token: "secreto-d".into(), checked: 1, problem: None }), ..old }).unwrap();
    assert!(!std::fs::read_to_string(&s.path).unwrap().contains("secreto"));
    assert_eq!(s.open().ok().unwrap().accounts.decatron.unwrap().refresh_token, "secreto-d");
}
