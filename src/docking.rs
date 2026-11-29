//! Todos os painéis pertencem à mesma janela nativa; o gabinete mantém sua escala.
use eframe::egui::{pos2, vec2, Rect, Vec2};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Programs,
    Registers,
    Printer,
}
pub struct DockLayout {
    pub size: Vec2,
    pub calculator: Rect,
    pub sidebar: Option<Rect>,
    pub panels: Vec<(Panel, Rect)>,
}
impl DockLayout {
    pub fn new(calculator: Vec2, programs: bool, registers: bool, printer: bool) -> Self {
        let enabled = [
            (Panel::Programs, programs),
            (Panel::Registers, registers),
            (Panel::Printer, printer),
        ]
        .into_iter()
        .filter(|(_, on)| *on)
        .map(|(p, _)| p)
        .collect::<Vec<_>>();
        let width = match enabled.len() {
            0 => 0.,
            1 => 380.,
            _ => 740.,
        };
        let size = calculator + vec2(width, 0.);
        let sidebar = if width > 0. {
            Some(Rect::from_min_max(
                pos2(calculator.x, 0.),
                pos2(size.x, size.y),
            ))
        } else {
            None
        };
        let mut panels = Vec::new();
        let x = calculator.x + 8.;
        let top = 36.;
        let bottom = (size.y - 8.).max(top);
        match enabled.len() {
            1 => panels.push((
                enabled[0],
                Rect::from_min_max(pos2(x, top), pos2(size.x - 8., bottom)),
            )),
            2 => {
                let split = calculator.x + width / 2.;
                for (i, p) in enabled.iter().enumerate() {
                    let left = if i == 0 { x } else { split + 4. };
                    let right = if i == 0 { split - 4. } else { size.x - 8. };
                    panels.push((*p, Rect::from_min_max(pos2(left, top), pos2(right, bottom))));
                }
            }
            3 => {
                let split = calculator.x + width / 2.;
                let mid = (top + bottom) / 2.;
                panels.push((
                    Panel::Programs,
                    Rect::from_min_max(pos2(x, top), pos2(split - 4., bottom)),
                ));
                panels.push((
                    Panel::Registers,
                    Rect::from_min_max(pos2(split + 4., top), pos2(size.x - 8., mid - 4.)),
                ));
                panels.push((
                    Panel::Printer,
                    Rect::from_min_max(pos2(split + 4., mid + 4.), pos2(size.x - 8., bottom)),
                ));
            }
            _ => {}
        }
        Self {
            size,
            calculator: Rect::from_min_size(pos2(0., 0.), calculator),
            sidebar,
            panels,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_combination_keeps_calculator_size_and_panels_inside_one_window() {
        for flags in 0..8 {
            for calc in [vec2(280., 510.), vec2(373., 680.), vec2(382., 765.)] {
                let d = DockLayout::new(calc, flags & 1 != 0, flags & 2 != 0, flags & 4 != 0);
                assert_eq!(d.calculator.size(), calc);
                let root = Rect::from_min_size(pos2(0., 0.), d.size);
                for (i, (_, r)) in d.panels.iter().enumerate() {
                    assert!(root.contains_rect(*r));
                    assert!(!r.intersects(d.calculator));
                    for (_, other) in d.panels.iter().skip(i + 1) {
                        assert!(!r.intersects(*other));
                    }
                }
                assert_eq!(d.sidebar.is_none(), flags == 0);
            }
        }
    }
}
