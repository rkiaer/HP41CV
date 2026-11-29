#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
fn main() -> eframe::Result<()> {
    calculadoras_classicas::desktop::run(calculadoras_classicas::desktop::Model::Hp41)
}
