//! Geometria em milímetros, cores e legendas. Sem dependência da interface gráfica.
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Skin {
    pub name: String,
    pub units: String,
    pub size: [f32; 2],
    pub corner_radius: f32,
    pub panel: [f32; 4],
    pub display: Display,
    pub colors: Colors,
    pub keys: Vec<Key>,
}
#[derive(Deserialize)]
pub struct Display {
    pub bezel: [f32; 4],
    pub glass: [f32; 4],
    pub digits: usize,
    pub segments: usize,
}
#[derive(Deserialize)]
pub struct Colors {
    pub body: String,
    pub edge: String,
    pub panel: String,
    pub trim: String,
    pub key_top: String,
    pub key_face: String,
    pub key_text: String,
    pub secondary: String,
    pub alpha: String,
    pub lcd: String,
    pub ink: String,
    pub accent: String,
    pub light: String,
}
#[derive(Deserialize)]
pub struct Key {
    pub rect: [f32; 4],
    pub main: String,
    pub action: String,
    #[serde(default)]
    pub upper: String,
    #[serde(default)]
    pub lower: String,
    #[serde(default)]
    pub shift: String,
    #[serde(default)]
    pub alpha: String,
    #[serde(default)]
    pub style: String,
}
impl Key {
    pub fn action(&self, shifted: bool, alpha: bool) -> String {
        if alpha && !self.alpha.is_empty() {
            format!("ALPHA:{}", self.alpha)
        } else if shifted && !self.shift.is_empty() {
            self.shift.clone()
        } else {
            self.action.clone()
        }
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        let [left, top, w, h] = self.rect;
        x >= left && x <= left + w && y >= top && y <= top + h
    }
}
pub fn load() -> [Skin; 2] {
    [
        include_str!("../assets/hp41cv.json"),
        include_str!("../assets/ti59.json"),
    ]
    .map(|json| serde_json::from_str(json).expect("skin incorporada inválida"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_layouts() {
        let [hp, ti] = load();
        assert_eq!((hp.keys.len(), ti.keys.len()), (39, 45));
        assert_eq!(hp.display.segments, 14);
        assert_eq!(ti.display.segments, 7);
        let enter = hp.keys.iter().find(|k| k.action == "ENTER").unwrap();
        let chs = hp.keys.iter().find(|k| k.action == "+/-").unwrap();
        assert!(enter.rect[2] > chs.rect[2] * 2.);
        assert!(
            hp.keys.iter().find(|k| k.action == "-").unwrap().rect[0]
                < hp.keys.iter().find(|k| k.action == "7").unwrap().rect[0]
        );
        assert!(
            ti.keys.iter().find(|k| k.action == "*").unwrap().rect[0]
                > ti.keys.iter().find(|k| k.action == "9").unwrap().rect[0]
        );
    }
    #[test]
    fn geometry_is_inside_body_and_unambiguous() {
        for skin in load() {
            assert_eq!(skin.units, "mm");
            for (i, a) in skin.keys.iter().enumerate() {
                let [x, y, w, h] = a.rect;
                assert!(
                    x >= 0.
                        && y >= 0.
                        && w > 0.
                        && h > 0.
                        && x + w <= skin.size[0]
                        && y + h <= skin.size[1]
                );
                assert!(a.contains(x + w / 2., y + h / 2.));
                for b in skin.keys.iter().skip(i + 1) {
                    let [bx, by, bw, bh] = b.rect;
                    assert!(
                        !(x < bx + bw && x + w > bx && y < by + bh && y + h > by),
                        "{} / {}",
                        a.action,
                        b.action
                    );
                }
            }
        }
    }
    #[test]
    fn legends_route_original_modifiers() {
        let [hp, ti] = load();
        let sin = hp.keys.iter().find(|k| k.action == "SIN").unwrap();
        assert_eq!(sin.action(true, false), "ASIN");
        assert_eq!(sin.action(false, true), "ALPHA:H");
        let square = ti.keys.iter().find(|k| k.action == "SQR").unwrap();
        assert_eq!(square.action(true, false), "SIN");
    }
}
