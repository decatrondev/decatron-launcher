//! `launcher-release`: firma y verifica manifiestos (lo llama `scripts/publish-release.sh`).
//!
//! launcher-release sign   --key <pem> --channel <c> --version <v> --min-version <v>
//!                        --published-at <rfc3339> --notes-es <t> --notes-en <t>
//!                        --base-url <https://…/archivos> --out <dir>
//!                        --setup <plataforma>=<ruta>… --app <plataforma>=<ruta>…
//! launcher-release verify --manifest <f> --sig <f> --channel <c>
//!                        [--setup <plataforma>=<ruta>…] [--app <plataforma>=<ruta>…]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use launcher_release::*;

fn main() -> ExitCode {
    match run() {
        Ok(msg) => {
            println!("{msg}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

struct Args {
    single: BTreeMap<String, String>,
    /// (`setup` o `app`, plataforma, ruta)
    files: Vec<(String, String, PathBuf)>,
}

fn parse_args(rest: &[String]) -> Result<Args, String> {
    let (mut single, mut files) = (BTreeMap::new(), Vec::new());
    let mut it = rest.iter();
    while let Some(flag) = it.next() {
        let name = flag.strip_prefix("--").ok_or(format!("argumento inesperado: {flag}"))?;
        let value = it.next().ok_or(format!("falta el valor de --{name}"))?;
        if name == "setup" || name == "app" {
            let (p, path) = value.split_once('=').ok_or("--setup y --app van como plataforma=ruta")?;
            files.push((name.to_string(), p.to_string(), PathBuf::from(path)));
        } else {
            single.insert(name.to_string(), value.clone());
        }
    }
    Ok(Args { single, files })
}

impl Args {
    fn get(&self, k: &str) -> Result<&str, String> {
        self.single.get(k).map(String::as_str).ok_or(format!("falta --{k}"))
    }
}

fn run() -> Result<String, String> {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let (cmd, rest) = argv.split_first().ok_or("uso: launcher-release sign|verify …")?;
    let a = parse_args(rest)?;
    match cmd.as_str() {
        "sign" => sign_cmd(&a),
        "verify" => verify_cmd(&a),
        _ => Err("comando desconocido (sign | verify)".into()),
    }
}

fn sign_cmd(a: &Args) -> Result<String, String> {
    let channel = a.get("channel")?;
    if !CHANNELS.contains(&channel) {
        return Err(format!("canal desconocido: {channel}"));
    }
    let key = signing_key_from_pem(&std::fs::read_to_string(a.get("key")?).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    // La llave privada tiene que ser la pareja de la pública que lleva la app.
    if key.verifying_key() != public_key().map_err(|e| e.to_string())? {
        return Err("la llave privada no corresponde a la pública incrustada en la app".into());
    }
    let version = a.get("version")?;
    let base = a.get("base-url")?.trim_end_matches('/');
    let artifact = |path: &PathBuf| -> Result<Artifact, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let name = path.file_name().and_then(|n| n.to_str()).ok_or("nombre de archivo")?;
        Ok(Artifact { url: format!("{base}/{version}/{name}"), sha256: sha256_hex(&bytes), size: bytes.len() as u64 })
    };
    let mut platforms = BTreeMap::new();
    for plat in a.files.iter().map(|(_, p, _)| p.clone()).collect::<std::collections::BTreeSet<_>>() {
        let find = |kind: &str| {
            a.files.iter().find(|(k, p, _)| k == kind && *p == plat).map(|(_, _, path)| path).ok_or(format!("{plat}: falta --{kind}"))
        };
        platforms.insert(plat.clone(), Platform { installer: artifact(find("setup")?)?, app: artifact(find("app")?)? });
    }
    let manifest = Manifest {
        schema: SCHEMA,
        channel: channel.to_string(),
        version: version.to_string(),
        min_version: a.get("min-version")?.to_string(),
        published_at: a.get("published-at")?.to_string(),
        notes: Notes { es: a.get("notes-es")?.to_string(), en: a.get("notes-en")?.to_string() },
        platforms,
    };
    let bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    // Se comprueba lo que se va a publicar antes de escribirlo.
    let sig = sign(&bytes, &key);
    verify_and_parse(&bytes, &sig, &public_key().map_err(|e| e.to_string())?, channel).map_err(|e| e.to_string())?;
    let out = Path::new(a.get("out")?);
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    std::fs::write(out.join("manifest.json"), &bytes).map_err(|e| e.to_string())?;
    std::fs::write(out.join("manifest.json.sig"), &sig).map_err(|e| e.to_string())?;
    Ok(format!("manifiesto {channel} {version} firmado en {}", out.display()))
}

fn verify_cmd(a: &Args) -> Result<String, String> {
    let bytes = std::fs::read(a.get("manifest")?).map_err(|e| e.to_string())?;
    let sig = std::fs::read_to_string(a.get("sig")?).map_err(|e| e.to_string())?;
    let m = verify_and_parse(&bytes, &sig, &public_key().map_err(|e| e.to_string())?, a.get("channel")?).map_err(|e| e.to_string())?;
    for (kind, plat, path) in &a.files {
        let p = m.platform(plat).ok_or(format!("el manifiesto no trae {plat}"))?;
        let art = if kind == "setup" { &p.installer } else { &p.app };
        let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        art.check(&data).map_err(|e| format!("{plat} ({kind}): {e}"))?;
    }
    Ok(format!("manifiesto {} {} válido", m.channel, m.version))
}
