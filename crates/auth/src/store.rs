//! Las cuentas guardadas en el equipo: un archivo cifrado cuya llave está en el almacén seguro del
//! sistema. Si el equipo no tiene almacén (algunos Linux), la llave queda en un archivo junto al de
//! cuentas, legible solo por la persona, y la interfaz lo avisa.
//!
//! El archivo entero se cifra, y no cada cuenta en el almacén, porque el de Windows limita el tamaño
//! de cada dato.

use crate::vault::{Key, Vault};
use crate::{Error, Session};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{Key as CipherKey, XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyIn {
    Vault,
    File,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Account {
    /// Identificador del jugador.
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub skin: Option<String>,
    pub refresh_token: String,
    /// Última comprobación con Mojang (segundos desde 1970).
    #[serde(default)]
    pub checked: u64,
    /// Código del problema que impide usarla (por ejemplo `sign_in_again`).
    #[serde(default)]
    pub problem: Option<String>,
}

/// La cuenta de Decatron (una sola, opcional): no hace falta para jugar.
#[derive(Clone, Serialize, Deserialize)]
pub struct DecatronAccount {
    pub user: crate::decatron::User,
    pub refresh_token: String,
    /// Última comprobación con Decatron (segundos desde 1970).
    #[serde(default)]
    pub checked: u64,
    #[serde(default)]
    pub problem: Option<String>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Accounts {
    pub active: Option<String>,
    pub list: Vec<Account>,
    /// No está en los archivos de versiones anteriores a L10.
    #[serde(default)]
    pub decatron: Option<DecatronAccount>,
}

impl Accounts {
    pub fn get(&self, id: &str) -> Option<&Account> {
        self.list.iter().find(|a| a.id == id)
    }

    /// Agrega la cuenta (o la actualiza si ya estaba) y la deja lista para jugar.
    pub fn put(&mut self, s: &Session, now: u64) {
        let a = Account {
            id: s.profile.id.clone(),
            name: s.profile.name.clone(),
            skin: s.profile.skin.clone(),
            refresh_token: s.refresh_token.clone(),
            checked: now,
            problem: None,
        };
        match self.list.iter_mut().find(|x| x.id == a.id) {
            Some(x) => *x = a,
            None => self.list.push(a),
        }
    }

    pub fn select(&mut self, id: &str) -> bool {
        let found = self.get(id).is_some();
        if found {
            self.active = Some(id.into());
        }
        found
    }

    /// Quita la cuenta; si era la activa, pasa a serlo la primera que quede.
    pub fn remove(&mut self, id: &str) {
        self.list.retain(|a| a.id != id);
        if self.active.as_deref() == Some(id) {
            self.active = self.list.first().map(|a| a.id.clone());
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Sealed {
    key_in: KeyIn,
    nonce: String,
    data: String,
}

/// Lo que se encontró al abrir.
pub struct Opened {
    pub accounts: Accounts,
    /// `None` si todavía no se guardó nada.
    pub key_in: Option<KeyIn>,
    /// Había cuentas pero ya no se pueden leer (se perdió la llave o el archivo se dañó): hay que entrar de nuevo.
    pub lost: bool,
}

pub struct Store {
    pub path: PathBuf,
    pub vault: Box<dyn Vault>,
}

impl Store {
    fn key_path(&self) -> PathBuf {
        self.path.with_extension("key")
    }

    /// `VaultLocked` si las cuentas están pero el almacén no responde: no se borran ni se pisan.
    pub fn open(&self) -> Result<Opened, Error> {
        let bytes = match std::fs::read(&self.path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Opened { accounts: Accounts::default(), key_in: None, lost: false }),
            Err(e) => return Err(e.into()),
        };
        let lost = Opened { accounts: Accounts::default(), key_in: None, lost: true };
        let Ok(s) = serde_json::from_slice::<Sealed>(&bytes) else { return Ok(lost) };
        let Some(key) = self.key(s.key_in)? else { return Ok(lost) };
        Ok(match unseal(&s, &key) {
            Some(accounts) => Opened { accounts, key_in: Some(s.key_in), lost: false },
            None => lost,
        })
    }

    pub fn save(&self, a: &Accounts) -> Result<KeyIn, Error> {
        let (key_in, key) = self.key_to_save()?;
        let mut nonce = [0u8; 24];
        getrandom::fill(&mut nonce).expect("azar del sistema");
        let plain = serde_json::to_vec(a).expect("cuentas");
        let data = cipher(&key).encrypt(XNonce::from_slice(&nonce), plain.as_slice()).expect("cifrar");
        let sealed = Sealed { key_in, nonce: STANDARD.encode(nonce), data: STANDARD.encode(data) };
        write_private(&self.path, &serde_json::to_vec(&sealed).expect("cuentas"))?;
        Ok(key_in)
    }

    fn key(&self, at: KeyIn) -> Result<Option<Key>, Error> {
        match at {
            KeyIn::Vault => self.vault.get().map_err(|_| Error::VaultLocked),
            KeyIn::File => match std::fs::read(self.key_path()) {
                Ok(b) => Ok(b.try_into().ok()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.into()),
            },
        }
    }

    /// La llave de siempre o una nueva: en el almacén si se puede y, si no, en un archivo.
    fn key_to_save(&self) -> Result<(KeyIn, Key), Error> {
        let before = std::fs::read(&self.path).ok().and_then(|b| serde_json::from_slice::<Sealed>(&b).ok()).map(|s| s.key_in);
        match self.vault.get() {
            Ok(Some(k)) => return Ok((KeyIn::Vault, k)),
            Ok(None) => {
                let k = new_key();
                if self.vault.set(&k).is_ok() {
                    // La llave en archivo ya no hace falta.
                    let _ = std::fs::remove_file(self.key_path());
                    return Ok((KeyIn::Vault, k));
                }
            }
            // Las cuentas guardadas usan el almacén y ahora no responde: no se pasan a un sitio menos seguro.
            Err(_) if before == Some(KeyIn::Vault) => return Err(Error::VaultLocked),
            Err(_) => {}
        }
        if let Some(k) = self.key(KeyIn::File)? {
            return Ok((KeyIn::File, k));
        }
        let k = new_key();
        write_private(&self.key_path(), &k)?;
        Ok((KeyIn::File, k))
    }
}

fn new_key() -> Key {
    let mut k = [0u8; 32];
    getrandom::fill(&mut k).expect("azar del sistema");
    k
}

fn cipher(key: &Key) -> XChaCha20Poly1305 {
    XChaCha20Poly1305::new(CipherKey::from_slice(key))
}

fn unseal(s: &Sealed, key: &Key) -> Option<Accounts> {
    let nonce: [u8; 24] = STANDARD.decode(&s.nonce).ok()?.try_into().ok()?;
    let plain = cipher(key).decrypt(XNonce::from_slice(&nonce), STANDARD.decode(&s.data).ok()?.as_slice()).ok()?;
    serde_json::from_slice(&plain).ok()
}

/// Escribe de una vez (nunca queda a medias) y, donde el sistema lo permite, solo legible por la persona.
fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let _ = std::fs::remove_file(&tmp);
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    let mut f = o.open(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(tmp, path)
}
