//! Fontes locais, como no HP-12C: nenhuma fonte proprietária é distribuída.
use eframe::egui::{self, FontData, FontDefinitions, FontFamily};

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    let mut names = Vec::new();
    for (name, path) in [
        ("narrow-bold", r"C:\Windows\Fonts\ARIALNB.TTF"),
        ("arial-bold", r"C:\Windows\Fonts\arialbd.ttf"),
        ("symbols", r"C:\Windows\Fonts\seguisym.ttf"),
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert(name.into(), FontData::from_owned(bytes));
            names.push(name.to_owned());
        }
    }
    names.extend(fallback);
    fonts
        .families
        .insert(FontFamily::Name("key-label".into()), names);
    ctx.set_fonts(fonts);
}
