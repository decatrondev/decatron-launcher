//! Descarga muchos archivos a la vez, con reintentos y huella verificada.
//! Lo que ya está en disco con la huella correcta no se vuelve a bajar.

use crate::Error;
use futures::{stream, StreamExt, TryStreamExt};
use launcher_core::plan::FileJob;
use sha1::{Digest, Sha1};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub done_files: usize,
    pub total_files: usize,
    pub done_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Descargas a la vez.
    pub concurrency: usize,
    /// Intentos extra por archivo si falla la red o la huella.
    pub retries: u32,
}

impl Default for Options {
    fn default() -> Self {
        Options { concurrency: 16, retries: 3 }
    }
}

struct Counters {
    files: AtomicUsize,
    bytes: AtomicU64,
    total_files: usize,
    total_bytes: u64,
}

impl Counters {
    fn snapshot(&self) -> Progress {
        Progress {
            done_files: self.files.load(Ordering::Relaxed),
            total_files: self.total_files,
            done_bytes: self.bytes.load(Ordering::Relaxed),
            total_bytes: self.total_bytes,
        }
    }
}

/// SHA-1 de un archivo en disco, en hexadecimal. `None` si no existe.
pub async fn file_sha1(path: &Path) -> Option<String> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let mut f = std::fs::File::open(path).ok()?;
        let mut h = Sha1::new();
        std::io::copy(&mut f, &mut h).ok()?;
        Some(hex(&h.finalize()))
    })
    .await
    .ok()
    .flatten()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// ¿El archivo ya está bien? Con huella, se compara la huella; sin huella, basta con que exista
/// (y tenga el tamaño, si se sabe).
pub async fn is_valid(job: &FileJob) -> bool {
    let Ok(meta) = tokio::fs::metadata(&job.path).await else { return false };
    if !meta.is_file() || job.size.is_some_and(|s| s != meta.len()) {
        return false;
    }
    match &job.sha1 {
        Some(want) => file_sha1(&job.path).await.is_some_and(|got| got.eq_ignore_ascii_case(want)),
        None => true,
    }
}

/// Bytes que faltan por bajar (los archivos que no están o tienen otro tamaño). Rápido: no calcula huellas.
pub async fn missing_bytes(jobs: &[FileJob]) -> u64 {
    let mut total = 0;
    for j in jobs {
        let have = tokio::fs::metadata(&j.path).await.map(|m| m.len()).ok();
        if have != j.size {
            total += j.size.unwrap_or(0);
        }
    }
    total
}

pub async fn fetch_all(
    client: &reqwest::Client,
    jobs: Vec<FileJob>,
    opts: &Options,
    cancel: &CancellationToken,
    on_progress: &(dyn Fn(Progress) + Send + Sync),
) -> Result<(), Error> {
    let counters = Arc::new(Counters {
        files: AtomicUsize::new(0),
        bytes: AtomicU64::new(0),
        total_files: jobs.len(),
        total_bytes: jobs.iter().filter_map(|j| j.size).sum(),
    });
    on_progress(counters.snapshot());

    stream::iter(jobs.into_iter().map(Ok::<_, Error>))
        .try_for_each_concurrent(opts.concurrency.max(1), |job| {
            let counters = counters.clone();
            async move {
                if cancel.is_cancelled() {
                    return Err(Error::Cancelled);
                }
                if !is_valid(&job).await {
                    fetch_one(client, &job, opts.retries, cancel, &counters, on_progress).await?;
                } else {
                    counters.bytes.fetch_add(job.size.unwrap_or(0), Ordering::Relaxed);
                }
                counters.files.fetch_add(1, Ordering::Relaxed);
                on_progress(counters.snapshot());
                Ok(())
            }
        })
        .await
}

async fn fetch_one(
    client: &reqwest::Client,
    job: &FileJob,
    retries: u32,
    cancel: &CancellationToken,
    counters: &Counters,
    on_progress: &(dyn Fn(Progress) + Send + Sync),
) -> Result<(), Error> {
    let mut last = Error::Network("sin intentos".into());
    for attempt in 0..=retries {
        if attempt > 0 {
            tokio::select! {
                _ = cancel.cancelled() => return Err(Error::Cancelled),
                _ = tokio::time::sleep(std::time::Duration::from_millis(400 * u64::from(attempt))) => {}
            }
        }
        let mut counted = 0u64;
        match try_fetch(client, job, cancel, counters, on_progress, &mut counted).await {
            Ok(()) => {
                return Ok(());
            }
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            Err(e) => {
                counters.bytes.fetch_sub(counted, Ordering::Relaxed);
                // Una ruta que no se puede escribir no se arregla reintentando.
                if matches!(e, Error::Io(_)) {
                    return Err(e);
                }
                last = e;
            }
        }
    }
    Err(last)
}

fn part_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".part");
    path.with_file_name(name)
}

async fn try_fetch(
    client: &reqwest::Client,
    job: &FileJob,
    cancel: &CancellationToken,
    counters: &Counters,
    on_progress: &(dyn Fn(Progress) + Send + Sync),
    counted: &mut u64,
) -> Result<(), Error> {
    if let Some(dir) = job.path.parent() {
        tokio::fs::create_dir_all(dir).await?;
    }
    let resp = client.get(&job.url).send().await?;
    if !resp.status().is_success() {
        return Err(Error::Network(format!("{} al bajar {}", resp.status(), job.url)));
    }
    let part = part_path(&job.path);
    let mut file = tokio::fs::File::create(&part).await?;
    let mut hasher = Sha1::new();
    let mut len = 0u64;
    let mut body = resp.bytes_stream();
    let result: Result<(), Error> = async {
        loop {
            let chunk = tokio::select! {
                _ = cancel.cancelled() => return Err(Error::Cancelled),
                c = body.next() => c,
            };
            let Some(chunk) = chunk else { break };
            let chunk = chunk?;
            hasher.update(&chunk);
            file.write_all(&chunk).await?;
            len += chunk.len() as u64;
            if job.size.is_some() {
                counters.bytes.fetch_add(chunk.len() as u64, Ordering::Relaxed);
                *counted += chunk.len() as u64;
            }
            if job.size.is_some_and(|s| len > s) {
                return Err(Error::Hash(format!("{} es más grande de lo esperado", job.url)));
            }
            on_progress(counters.snapshot());
        }
        file.flush().await?;
        Ok(())
    }
    .await;
    drop(file);
    if let Err(e) = result {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(e);
    }
    let got = hex(&hasher.finalize());
    let bad_size = job.size.is_some_and(|s| s != len);
    let bad_hash = job.sha1.as_ref().is_some_and(|w| !w.eq_ignore_ascii_case(&got));
    if bad_size || bad_hash {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(Error::Hash(job.url.clone()));
    }
    set_executable(&part, job.executable).await?;
    tokio::fs::rename(&part, &job.path).await?;
    Ok(())
}

#[cfg(unix)]
async fn set_executable(path: &Path, exec: bool) -> Result<(), Error> {
    use std::os::unix::fs::PermissionsExt;
    if exec {
        tokio::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).await?;
    }
    Ok(())
}

#[cfg(not(unix))]
async fn set_executable(_: &Path, _: bool) -> Result<(), Error> {
    Ok(())
}

/// Baja un archivo chico (lista o índice) y lo devuelve, verificando la huella si se sabe.
/// Si ya está guardado con la huella correcta, no lo baja.
pub async fn fetch_small(
    client: &reqwest::Client,
    url: &str,
    sha1: Option<&str>,
    size: Option<u64>,
    dest: &Path,
    opts: &Options,
    cancel: &CancellationToken,
) -> Result<Vec<u8>, Error> {
    let job = FileJob { url: url.into(), path: dest.into(), sha1: sha1.map(String::from), size, executable: false };
    if sha1.is_some() && is_valid(&job).await {
        return Ok(tokio::fs::read(dest).await?);
    }
    fetch_all(client, vec![job], opts, cancel, &|_| {}).await?;
    Ok(tokio::fs::read(dest).await?)
}
