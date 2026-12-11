//! Dónde vive la llave que abre el archivo de cuentas: el almacén seguro del sistema.

pub type Key = [u8; 32];

/// El almacén no está o no quiso responder (por ejemplo, un llavero que la persona no desbloqueó).
#[derive(Debug)]
pub struct Unavailable;

/// Se llama desde un hilo aparte: el sistema puede mostrar una ventana y tardar.
pub trait Vault: Send + Sync {
    /// `Ok(None)`: el almacén funciona y no tiene la llave.
    fn get(&self) -> Result<Option<Key>, Unavailable>;
    fn set(&self, key: &Key) -> Result<(), Unavailable>;
}

/// Administrador de credenciales en Windows; llavero (Secret Service) en Linux.
pub struct System {
    /// Identificador de la app.
    pub service: String,
}

impl System {
    fn entry(&self) -> Result<keyring::v1::Entry, Unavailable> {
        keyring::v1::Entry::new(&self.service, "accounts").map_err(why)
    }
}

impl System {
    /// Quita la llave (al desinstalar). Sin ella, las cuentas guardadas ya no se pueden abrir.
    pub fn forget(&self) {
        if let Ok(e) = self.entry() {
            let _ = e.delete_credential();
        }
    }
}

fn why(e: keyring::v1::Error) -> Unavailable {
    eprintln!("almacén seguro: {e}");
    Unavailable
}

impl Vault for System {
    fn get(&self) -> Result<Option<Key>, Unavailable> {
        match self.entry()?.get_secret() {
            // Un dato que no es nuestra llave equivale a no tenerla.
            Ok(b) => Ok(b.try_into().ok()),
            Err(keyring::v1::Error::NoEntry) => Ok(None),
            Err(e) => Err(why(e)),
        }
    }

    fn set(&self, key: &Key) -> Result<(), Unavailable> {
        let e = self.entry()?;
        e.set_secret(key).map_err(why)?;
        // Se relee: si el almacén no la guardó de verdad, mejor saberlo ahora.
        match e.get_secret() {
            Ok(b) if b == key => Ok(()),
            _ => Err(Unavailable),
        }
    }
}
