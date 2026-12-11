//! Comprueba, con una cuenta real, que Mojang aceptó la app. No guarda nada ni muestra la sesión.
//! `cargo run -p launcher-auth --example comprobar`

use launcher_auth::{player, Auth, Endpoints, Error};
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        println!("FALLO [{}] {e}", e.code());
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Error> {
    let auth = Auth::new(concat!("decatron-launcher/", env!("CARGO_PKG_VERSION")), Endpoints::default());
    let code = auth.device_code().await?;
    println!("Abre {} y escribe el código {} (vence en {} min). No lo compartas.", code.verification_uri, code.user_code, code.expires_in / 60);
    let ms = auth.wait_device(&code, &CancellationToken::new()).await?;
    println!("OK Microsoft");
    let xbox = auth.xbox(&ms.access_token).await?;
    println!("OK Xbox");
    let xsts = auth.xsts(&xbox).await?;
    println!("OK permiso de Xbox para Minecraft");
    let mc = auth.minecraft(&xsts).await?;
    println!("OK Minecraft: Mojang aceptó la app (la sesión dura {} h)", mc.expires_in / 3600);
    let owned = auth.entitlements(&mc).await?;
    println!("OK compra: {}", owned.join(", "));
    let p = player(&owned, auth.profile(&mc).await?)?;
    println!("OK jugador: {}", p.name);
    let again = auth.refresh(&ms.refresh_token).await?;
    let mc = auth.minecraft(&auth.xsts(&auth.xbox(&again.access_token).await?).await?).await?;
    auth.profile(&mc).await?;
    println!("OK la sesión se renueva sola");
    Ok(())
}
