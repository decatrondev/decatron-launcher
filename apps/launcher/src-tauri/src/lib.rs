//! App de escritorio. Por ahora (L0) solo abre la ventana propia, sin marco del sistema;
//! la barra de título y sus botones los dibuja la interfaz.

mod brand;

use tauri::{WebviewUrl, WebviewWindowBuilder};

/// Tamaño inicial y mínimo de la ventana principal (en píxeles lógicos).
const SIZE: (f64, f64) = (1280.0, 800.0);
const MIN_SIZE: (f64, f64) = (960.0, 600.0);

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            // La ventana se crea aquí y no en tauri.conf.json para que el título salga de brand.json.
            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title(brand::name())
                .inner_size(SIZE.0, SIZE.1)
                .min_inner_size(MIN_SIZE.0, MIN_SIZE.1)
                .decorations(false)
                .center()
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar la app");
}
