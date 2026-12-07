// En Windows, sin ventana de consola detrás de la app (salvo en depuración).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    launcher_app_lib::run()
}
