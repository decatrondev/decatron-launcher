use super::*;
use ed25519_dalek::SigningKey;

fn keys() -> (SigningKey, VerifyingKey) {
    let sk = SigningKey::from_bytes(&[7u8; 32]);
    let vk = sk.verifying_key();
    (sk, vk)
}

fn manifest(channel: &str) -> Manifest {
    let data = b"binario de prueba";
    let mut platforms = BTreeMap::new();
    let art = |name: &str| Artifact {
        url: format!("https://ejemplo.test/descargas/archivos/1.2.0/{name}"),
        sha256: sha256_hex(data),
        size: data.len() as u64,
    };
    platforms.insert("windows-x64".to_string(), Platform { installer: art("setup.exe"), app: art("el-launcher.exe") });
    Manifest {
        schema: SCHEMA,
        channel: channel.into(),
        version: "1.2.0".into(),
        min_version: "1.0.0".into(),
        published_at: "2026-11-20T00:00:00Z".into(),
        notes: Notes { es: "a".into(), en: "b".into() },
        platforms,
    }
}

fn signed(m: &Manifest, sk: &SigningKey) -> (Vec<u8>, String) {
    let bytes = serde_json::to_vec_pretty(m).unwrap();
    let sig = sign(&bytes, sk);
    (bytes, sig)
}

#[test]
fn la_llave_publica_incrustada_es_valida() {
    assert!(public_key().is_ok());
}

#[test]
fn firma_valida_se_acepta() {
    let (sk, vk) = keys();
    let (b, s) = signed(&manifest("estable"), &sk);
    let m = verify_and_parse(&b, &s, &vk, "estable").unwrap();
    assert_eq!(m.version, "1.2.0");
}

#[test]
fn manifiesto_alterado_se_rechaza() {
    let (sk, vk) = keys();
    let (b, s) = signed(&manifest("estable"), &sk);
    let tampered = String::from_utf8(b).unwrap().replace("1.2.0", "9.9.9").into_bytes();
    assert_eq!(verify_and_parse(&tampered, &s, &vk, "estable"), Err(ReleaseError::BadSignature));
}

#[test]
fn firma_de_otra_llave_se_rechaza() {
    let (_, vk) = keys();
    let other = SigningKey::from_bytes(&[9u8; 32]);
    let (b, s) = signed(&manifest("estable"), &other);
    assert_eq!(verify_and_parse(&b, &s, &vk, "estable"), Err(ReleaseError::BadSignature));
}

#[test]
fn firma_mal_formada_se_rechaza() {
    let (sk, vk) = keys();
    let (b, _) = signed(&manifest("estable"), &sk);
    assert_eq!(verify_and_parse(&b, "no-es-base64!!", &vk, "estable"), Err(ReleaseError::BadKey));
    assert_eq!(verify_and_parse(&b, "AAAA", &vk, "estable"), Err(ReleaseError::BadKey));
}

#[test]
fn un_manifiesto_de_pruebas_no_pasa_por_estable() {
    let (sk, vk) = keys();
    let (b, s) = signed(&manifest("pruebas"), &sk);
    assert!(matches!(verify_and_parse(&b, &s, &vk, "estable"), Err(ReleaseError::WrongChannel { .. })));
}

#[test]
fn esquema_desconocido_se_rechaza() {
    let (sk, vk) = keys();
    let mut m = manifest("estable");
    m.schema = 2;
    let (b, s) = signed(&m, &sk);
    assert_eq!(verify_and_parse(&b, &s, &vk, "estable"), Err(ReleaseError::Schema(2)));
}

type Cambio = Box<dyn Fn(&mut Manifest)>;

#[test]
fn campos_invalidos_se_rechazan() {
    let (sk, vk) = keys();
    let cases: Vec<Cambio> = vec![
        Box::new(|m| m.version = "uno".into()),
        Box::new(|m| m.min_version = "2.0.0".into()),
        Box::new(|m| m.platforms.clear()),
        Box::new(|m| {
            m.platforms.get_mut("windows-x64").unwrap().app.url = "http://x/y".into();
        }),
        Box::new(|m| {
            m.platforms.get_mut("windows-x64").unwrap().installer.sha256 = "abc".into();
        }),
        Box::new(|m| {
            let p = m.platforms.get_mut("windows-x64").unwrap();
            p.app.url = p.installer.url.clone();
        }),
        Box::new(|m| {
            let a = m.platforms.remove("windows-x64").unwrap();
            m.platforms.insert("macos".into(), a);
        }),
    ];
    for f in cases {
        let mut m = manifest("estable");
        f(&mut m);
        let (b, s) = signed(&m, &sk);
        assert!(matches!(verify_and_parse(&b, &s, &vk, "estable"), Err(ReleaseError::Malformed(_))));
    }
}

#[test]
fn el_archivo_se_comprueba_por_tamano_y_sha256() {
    let m = manifest("estable");
    let a = &m.platform("windows-x64").unwrap().app;
    assert!(a.check(b"binario de prueba").is_ok());
    assert_eq!(a.check(b"binario de pruebA"), Err(ReleaseError::FileMismatch("sha256")));
    assert_eq!(a.check(b"corto"), Err(ReleaseError::FileMismatch("tamaño")));
    assert!(m.platform("linux-x64").is_none());
}

#[test]
fn comparacion_de_versiones() {
    let mut m = manifest("estable");
    m.version = "1.10.0".into();
    m.min_version = "1.5.0".into();
    assert!(m.is_newer_than("1.9.9"));
    assert!(!m.is_newer_than("1.10.0"));
    assert!(m.requires_update("1.4.9"));
    assert!(!m.requires_update("1.5.0"));
}

#[test]
fn la_llave_privada_pem_de_openssl_se_lee() {
    // PKCS#8 ed25519 generado por `openssl genpkey -algorithm ed25519`.
    use ed25519_dalek::pkcs8::EncodePrivateKey;
    let (sk, _) = keys();
    let pem = sk.to_pkcs8_pem(Default::default()).unwrap();
    assert_eq!(signing_key_from_pem(&pem).unwrap().to_bytes(), sk.to_bytes());
}
