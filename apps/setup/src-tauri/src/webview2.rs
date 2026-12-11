//! Detección de Microsoft Edge WebView2 (solo Windows). Sin él, la ventana del instalador no puede
//! dibujarse; en vez de cerrarse sin decir nada, se explica con un aviso del sistema (lo único que se
//! puede mostrar sin WebView2) y el enlace oficial de Microsoft.

/// Enlace oficial del instalador «Evergreen» de WebView2.
pub const DOWNLOAD_URL: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";

/// Claves donde WebView2 deja su versión (`pv`), de la más habitual a la menos.
pub const REGISTRY_KEYS: [&str; 3] = [
    r"HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    r"HKCU\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    r"HKLM\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
];

/// Lee la versión instalada de la salida de `reg query <clave> /v pv`. `None` si no hay una válida
/// (valor ausente, vacío o `0.0.0.0`, que es como queda tras desinstalarlo).
pub fn version_from_reg_output(out: &str) -> Option<String> {
    for line in out.lines() {
        let mut parts = line.split_whitespace();
        if parts.next() != Some("pv") {
            continue;
        }
        if parts.next() != Some("REG_SZ") {
            continue;
        }
        let v = parts.next()?;
        let valid =
            v != "0.0.0.0" && v.split('.').count() >= 2 && v.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
        return valid.then(|| v.to_string());
    }
    None
}

/// Versión de WebView2 instalada en este equipo, si hay una.
#[cfg(windows)]
pub fn installed_version() -> Option<String> {
    use std::os::windows::process::CommandExt;
    REGISTRY_KEYS.iter().find_map(|key| {
        let out = std::process::Command::new("reg").args(["query", key, "/v", "pv"]).creation_flags(0x0800_0000).output().ok()?;
        out.status.success().then(|| version_from_reg_output(&String::from_utf8_lossy(&out.stdout))).flatten()
    })
}

#[cfg(not(windows))]
pub fn installed_version() -> Option<String> {
    None
}

/// Windows: si falta WebView2, avisa con un cuadro del sistema y ofrece abrir la descarga.
/// Devuelve `true` si hay que terminar (falta y ya se avisó).
#[cfg(windows)]
pub fn missing_and_explained(brand: &str, spanish: fn() -> bool) -> bool {
    if installed_version().is_some() {
        return false;
    }
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (title, body) = if spanish() {
        (
            format!("Instalar {brand}"),
            "Falta un componente de Microsoft (Edge WebView2) que {brand} necesita para mostrarse.\n\n¿Abrir la página de descarga de Microsoft? Instálalo y vuelve a abrir este instalador.".replace("{brand}", brand),
        )
    } else {
        (
            format!("Install {brand}"),
            "A Microsoft component (Edge WebView2) that {brand} needs to display itself is missing.\n\nOpen Microsoft's download page? Install it and run this installer again.".replace("{brand}", brand),
        )
    };
    const MB_YESNO_ICONWARNING: u32 = 0x4 | 0x30;
    const IDYES: i32 = 6;
    let answer = unsafe { MessageBoxW(0, wide(&body).as_ptr(), wide(&title).as_ptr(), MB_YESNO_ICONWARNING) };
    if answer == IDYES {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("cmd").args(["/C", "start", "", DOWNLOAD_URL]).creation_flags(0x0800_0000).spawn();
    }
    true
}

#[cfg(not(windows))]
pub fn missing_and_explained(_brand: &str, _spanish: fn() -> bool) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_la_version_instalada() {
        let out = "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}\r\n    pv    REG_SZ    131.0.2903.112\r\n\r\n";
        assert_eq!(version_from_reg_output(out).as_deref(), Some("131.0.2903.112"));
    }

    #[test]
    fn sin_version_valida_cuenta_como_ausente() {
        assert_eq!(version_from_reg_output("    pv    REG_SZ    0.0.0.0\r\n"), None);
        assert_eq!(version_from_reg_output("    pv    REG_SZ    \r\n"), None);
        assert_eq!(version_from_reg_output("    pv    REG_DWORD    0x1\r\n"), None);
        assert_eq!(version_from_reg_output("    pv    REG_SZ    abc.def\r\n"), None);
        assert_eq!(version_from_reg_output("ERROR: no se pudo encontrar la clave\r\n"), None);
        assert_eq!(version_from_reg_output(""), None);
    }
}
