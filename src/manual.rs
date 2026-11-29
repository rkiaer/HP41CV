//! Manual HTML autocontido, embutido no executável, aberto por F1.
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy)]
pub enum Calculator {
    Hp41Cv,
    Ti59,
}
impl Calculator {
    pub fn html(self) -> &'static str {
        match self {
            Self::Hp41Cv => include_str!("../docs/manual/HP41CV.html"),
            Self::Ti59 => include_str!("../docs/manual/TI59.html"),
        }
    }
    fn filename(self) -> &'static str {
        match self {
            Self::Hp41Cv => "HP41CV.html",
            Self::Ti59 => "TI59.html",
        }
    }
}

/// Materializa somente o HTML do modelo solicitado, sem dependências externas.
pub fn write_to(root: &Path, calculator: Calculator) -> io::Result<PathBuf> {
    let dir = root.join("manual");
    fs::create_dir_all(&dir)?;
    let path = dir.join(calculator.filename());
    let bytes = calculator.html().as_bytes();
    if !fs::read(&path).is_ok_and(|old| old == bytes) {
        fs::write(&path, bytes)?;
    }
    Ok(path)
}

pub fn open(calculator: Calculator) -> io::Result<()> {
    let mut roots = Vec::new();
    if let Some(parent) = std::env::current_exe()?.parent() {
        roots.push(parent.to_owned());
    }
    if let Some(data) = std::env::var_os("APPDATA") {
        roots.push(PathBuf::from(data).join("CalculadorasClassicas"));
    }
    roots.push(std::env::temp_dir().join("CalculadorasClassicas"));
    let mut last = None;
    for root in roots {
        match write_to(&root, calculator) {
            Ok(path) => return launch(&path),
            Err(error) => last = Some(error),
        }
    }
    Err(last.unwrap_or_else(|| io::Error::other("Não foi possível gravar o manual")))
}
fn launch(path: &Path) -> io::Result<()> {
    let path = shell_path(path);
    let path = path
        .to_str()
        .ok_or_else(|| io::Error::other("O caminho do manual não é Unicode válido"))?;
    // Usa o navegador associado ao protocolo HTTP, em vez da associação genérica de .html.
    // A biblioteca converte o caminho em file:// e trata espaços, acentos e UNC.
    webbrowser::open(path)
}

// Normaliza caminhos verbatim do Windows antes de entregá-los ao navegador.
fn shell_path(path: &Path) -> std::ffi::OsString {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        let units: Vec<_> = path.as_os_str().encode_wide().collect();
        if units.starts_with(&[92, 92, 63, 92, 85, 78, 67, 92]) {
            let mut unc = vec![92, 92];
            unc.extend_from_slice(&units[8..]);
            return std::ffi::OsString::from_wide(&unc);
        }
        if units.starts_with(&[92, 92, 63, 92]) {
            return std::ffi::OsString::from_wide(&units[4..]);
        }
    }
    path.as_os_str().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    #[test]
    fn browser_receives_regular_drive_and_unc_paths_without_losing_unicode() {
        for (input, expected) in [
            (
                r"\\?\E:\pasta com espaço\ação\manual.html",
                r"E:\pasta com espaço\ação\manual.html",
            ),
            (
                r"\\?\UNC\servidor\pasta\manual.html",
                r"\\servidor\pasta\manual.html",
            ),
            (r"E:\manual.html", r"E:\manual.html"),
        ] {
            assert_eq!(
                shell_path(Path::new(input)),
                std::ffi::OsString::from(expected)
            );
        }
    }
    #[test]
    fn embedded_manuals_have_complete_key_maps_and_valid_internal_links() {
        for (model, count) in [(Calculator::Hp41Cv, 39), (Calculator::Ti59, 45)] {
            let html = model.html();
            assert!(html.starts_with("<!doctype html>"));
            assert!(!html.contains("src=\"https://"));
            assert!(!html.contains("<link "));
            let data = html
                .split("id=\"keyData\">")
                .nth(1)
                .unwrap()
                .split("</script>")
                .next()
                .unwrap();
            let keys: serde_json::Value = serde_json::from_str(data).unwrap();
            assert_eq!(keys.as_array().unwrap().len(), count);
            assert_eq!(html.matches("data-key=\"").count(), count);
            for key in keys.as_array().unwrap() {
                assert!(!key["explanations"].as_array().unwrap().is_empty());
            }
            for link in html.split("href=\"#").skip(1) {
                let anchor = link.split('"').next().unwrap();
                assert!(html.contains(&format!("id=\"{anchor}\"")), "{anchor}");
            }
        }
    }
    #[test]
    fn each_model_exports_its_own_complete_offline_file() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("calculator-manual-test-{unique}"));
        for model in [Calculator::Hp41Cv, Calculator::Ti59] {
            let path = write_to(&root, model).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), model.html());
            assert_eq!(write_to(&root, model).unwrap(), path);
            fs::remove_file(path).unwrap();
        }
        fs::remove_dir(root.join("manual")).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
