//! Huellas de las bibliotecas de los loaders. Fabric, Quilt y el Forge viejo no ponen la huella de todas
//! en su archivo, pero sus repositorios (Maven) publican al lado de cada archivo otro con su SHA-1
//! (`archivo.jar.sha1`). Se pide antes de bajar, para que cada archivo se compruebe igual que los de Mojang.

use crate::get;
use futures::{stream, StreamExt};
use launcher_core::assets::safe_name;
use launcher_core::layout::Layout;
use launcher_core::library::{self, maven_path, repo_url};
use launcher_core::model::Library;
use launcher_core::plan::FileJob;
use launcher_core::platform::Platform;
use launcher_core::rules::Features;
use launcher_meta::Error;
use tokio_util::sync::CancellationToken;

/// Lee un archivo `.sha1` de Maven: 40 caracteres hexadecimales al comienzo (a veces sigue el nombre).
pub fn parse_sha1(body: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(body);
    let first = text.split_whitespace().next()?;
    (first.len() == 40 && first.chars().all(|c| c.is_ascii_hexdigit())).then(|| first.to_ascii_lowercase())
}

/// Dirección de una biblioteca a la que le falta la huella, o `None` si ya la tiene o no se baja.
fn sha1_url(lib: &Library) -> Option<String> {
    if lib.natives.is_some() {
        return None;
    }
    match &lib.downloads {
        None if lib.sha1.is_none() => {
            let path = maven_path(&lib.name)?;
            Some(format!("{}.sha1", repo_url(lib, &path)))
        }
        Some(d) => {
            let a = d.artifact.as_ref()?;
            (a.sha1.is_none() && !a.url.is_empty()).then(|| format!("{}.sha1", a.url))
        }
        None => None,
    }
}

/// Completa las huellas que faltan con las que publica cada repositorio. Si un repositorio no publica
/// la huella de un archivo, ese archivo se baja igual (por conexión segura) y se comprueba su tamaño
/// si se sabe: así lo hace también el launcher oficial con estos archivos.
pub async fn fill(client: &reqwest::Client, libs: &mut [Library], cancel: &CancellationToken) -> Result<(), Error> {
    let wanted: Vec<(usize, String)> = libs.iter().enumerate().filter_map(|(i, l)| sha1_url(l).map(|u| (i, u))).collect();
    let found: Vec<(usize, Option<String>)> = stream::iter(wanted)
        .map(|(i, url)| async move {
            let body = get(client, &url, cancel).await?;
            Ok::<_, Error>((i, body.as_deref().and_then(parse_sha1)))
        })
        .buffer_unordered(8)
        .collect::<Vec<_>>()
        .await
        .into_iter()
        .collect::<Result<_, _>>()?;
    for (i, sha) in found {
        let Some(sha) = sha else { continue };
        let lib = &mut libs[i];
        match lib.downloads.as_mut().and_then(|d| d.artifact.as_mut()) {
            Some(a) => a.sha1 = Some(sha),
            None => lib.sha1 = Some(sha),
        }
    }
    Ok(())
}

/// Archivos a bajar de una lista de bibliotecas (las que aplican a este equipo y tienen dirección).
pub fn jobs(l: &Layout, libs: &[Library], p: &Platform) -> Vec<FileJob> {
    library::resolve(libs, p, &Features::none())
        .into_iter()
        .filter(|lib| !lib.url.is_empty() && safe_name(&lib.path))
        .map(|lib| FileJob { url: lib.url, path: l.library(&lib.path), sha1: lib.sha1, size: lib.size, executable: false })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha1_files() {
        assert_eq!(parse_sha1(b"7c7f9831e9f27b303d5d08decb5f4258a9f03296"), Some("7c7f9831e9f27b303d5d08decb5f4258a9f03296".into()));
        assert_eq!(parse_sha1(b"7C7F9831E9F27B303D5D08DECB5F4258A9F03296  forge.jar\n"), Some("7c7f9831e9f27b303d5d08decb5f4258a9f03296".into()));
        assert_eq!(parse_sha1(b"<html>404</html>"), None);
        assert_eq!(parse_sha1(b""), None);
    }

    #[test]
    fn which_libraries_need_a_hash() {
        let lib = |j: &str| -> Library { serde_json::from_str(j).unwrap() };
        assert_eq!(
            sha1_url(&lib(r#"{"name":"net.fabricmc:fabric-loader:0.20.1","url":"https://maven.fabricmc.net/"}"#)).as_deref(),
            Some("https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar.sha1")
        );
        // Sin repositorio: el de Mojang.
        assert_eq!(
            sha1_url(&lib(r#"{"name":"net.minecraft:launchwrapper:1.12"}"#)).as_deref(),
            Some("https://libraries.minecraft.net/net/minecraft/launchwrapper/1.12/launchwrapper-1.12.jar.sha1")
        );
        assert_eq!(sha1_url(&lib(r#"{"name":"a:b:1","url":"https://x/","sha1":"aa"}"#)), None);
        // Las que vienen dentro del instalador (sin dirección) no se piden.
        assert_eq!(sha1_url(&lib(r#"{"name":"a:b:1","downloads":{"artifact":{"path":"a/b/1/b-1.jar","url":"","sha1":null}}}"#)), None);
    }
}
