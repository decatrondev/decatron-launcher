//! Series de Minecraft (S2b): verlas, pedir entrar y salir con la cuenta de Decatron conectada.

use crate::commands::R;
use crate::state::AppState;
use launcher_auth::series::{Detail, List};
use tauri::State;

#[tauri::command]
pub async fn series_list(s: State<'_, AppState>) -> R<List> {
    s.accounts.with_decatron(|d, pass| async move { d.series(&pass).await }).await
}

/// `code`: el código de la serie o un enlace que termina en él.
#[tauri::command]
pub async fn series_get(s: State<'_, AppState>, code: String) -> R<Detail> {
    s.accounts.with_decatron(|d, pass| { let code = code.clone(); async move { d.series_get(&pass, &code).await } }).await
}

/// Pide entrar con la cuenta de Minecraft en uso, después de demostrar ante Mojang que es de esta persona.
#[tauri::command]
pub async fn series_join(s: State<'_, AppState>, code: String, answer: String, accept_rules: bool) -> R<Detail> {
    let player = s.accounts.for_play().await?;
    let number = s.accounts.with_decatron(|d, pass| async move { d.series_proof(&pass).await }).await?;
    s.accounts.prove(&player, &number).await?;
    s.accounts
        .with_decatron(|d, pass| {
            let (code, name, answer) = (code.clone(), player.name.clone(), answer.clone());
            async move { d.series_join(&pass, &code, &name, &answer, accept_rules).await }
        })
        .await
}

#[tauri::command]
pub async fn series_leave(s: State<'_, AppState>, code: String) -> R<()> {
    s.accounts.with_decatron(|d, pass| { let code = code.clone(); async move { d.series_leave(&pass, &code).await } }).await
}
