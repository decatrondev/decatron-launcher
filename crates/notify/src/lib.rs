//! Un aviso del sistema, para cuando el launcher está detrás de otra ventana o minimizado. Si el sistema los tiene
//! apagados o no responde, no pasa nada más: el aviso también sale dentro del launcher.

use std::path::Path;

pub struct Note<'a> {
    /// El de la app, igual en el instalador y en Flatpak.
    pub app_id: &'a str,
    pub app_name: &'a str,
    /// PNG del icono, y una carpeta propia donde dejarlo: Windows lo lee de un archivo.
    pub icon: &'a [u8],
    pub icon_dir: &'a Path,
    /// Uno nuevo con el mismo nombre reemplaza al anterior.
    pub id: &'a str,
    pub title: &'a str,
    pub body: &'a str,
}

/// Muestra el aviso. Puede tardar: llamar en un hilo aparte. `clicked`: la persona lo pulsó (en Linux lo resuelve el escritorio).
#[cfg(windows)]
pub fn show(n: &Note, clicked: impl Fn() + Send + 'static) -> Result<(), String> {
    use tauri_winrt_notification::Toast;
    register(n);
    Toast::new(n.app_id)
        .title(n.title)
        .text1(n.body)
        .on_activated(move |_| {
            clicked();
            Ok(())
        })
        .show()
        .map_err(|e| e.to_string())
}

/// Windows solo muestra avisos de programas que conoce: aquí toma el nombre y el icono. Solo para el usuario actual, sin permisos.
#[cfg(windows)]
fn register(n: &Note) {
    use std::os::windows::process::CommandExt;
    let key = format!(r"HKCU\Software\Classes\AppUserModelId\{}", n.app_id);
    let set = |name: &str, value: &str| {
        let _ = std::process::Command::new("reg")
            .args(["add", &key, "/v", name, "/t", "REG_SZ", "/d", value, "/f"])
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .status();
    };
    set("DisplayName", n.app_name);
    let icon = n.icon_dir.join("notice.png");
    let there = std::fs::read(&icon).is_ok_and(|b| b == n.icon) || std::fs::create_dir_all(n.icon_dir).and_then(|_| std::fs::write(&icon, n.icon)).is_ok();
    if let Some(path) = icon.to_str().filter(|_| there) {
        set("IconUri", path);
    }
}

#[cfg(target_os = "linux")]
pub fn show(n: &Note, _clicked: impl Fn() + Send + 'static) -> Result<(), String> {
    send(n, Path::new("/.flatpak-info").exists()).map_err(|e| e.to_string())
}

/// Dentro de Flatpak se pide al portal, que no necesita permisos; fuera, al servicio de avisos del escritorio.
#[cfg(target_os = "linux")]
fn send(n: &Note, sandbox: bool) -> zbus::Result<()> {
    use std::collections::HashMap;
    use zbus::zvariant::Value;
    let bus = zbus::blocking::Connection::session()?;
    if sandbox {
        let what: HashMap<&str, Value> = HashMap::from([("title", n.title.into()), ("body", n.body.into())]);
        let to = ("/org/freedesktop/portal/desktop", "org.freedesktop.portal.Notification");
        bus.call_method(Some("org.freedesktop.portal.Desktop"), to.0, Some(to.1), "AddNotification", &(n.id, what))?;
    } else {
        let hints: HashMap<&str, Value> = HashMap::from([("desktop-entry", n.app_id.into())]);
        // El cuerpo acepta marcas de formato: el texto del streamer va tal cual se escribió.
        let (body, none): (String, Vec<&str>) = (plain(n.body), vec![]);
        let to = ("/org/freedesktop/Notifications", "org.freedesktop.Notifications");
        bus.call_method(Some(to.1), to.0, Some(to.1), "Notify", &(n.app_name, 0u32, n.app_id, n.title, body, none, hints, -1i32))?;
    }
    Ok(())
}

#[cfg(any(target_os = "linux", test))]
fn plain(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn show(_: &Note, _: impl Fn() + Send + 'static) -> Result<(), String> {
    Err("este sistema no tiene avisos".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_texto_no_lleva_marcas() {
        assert_eq!(plain("a <b>& c"), "a &lt;b&gt;&amp; c");
    }

    /// Con un servicio de avisos de verdad o uno falso en DBUS_SESSION_BUS_ADDRESS.
    #[test]
    #[ignore = "necesita un escritorio"]
    #[cfg(target_os = "linux")]
    fn aviso_real() {
        let n = Note { app_id: "net.decatron.launcher", app_name: "Launcher", icon: b"", icon_dir: Path::new("/x"), id: "uno", title: "Episodio 3", body: "Empieza en 25 min <b>" };
        send(&n, false).unwrap();
        send(&n, true).unwrap();
    }
}
