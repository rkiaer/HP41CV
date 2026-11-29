//! Segmentos vetoriais dos visores: sete na TI e catorze na HP.
use eframe::egui::{self, pos2, vec2, Color32, Pos2, Rect, Shape, Stroke};

pub fn mask(ch: char, fourteen: bool) -> u16 {
    let basic = match ch {
        '0' => Some(0x3f),
        '1' => Some(0x06),
        '2' => Some(0x5b),
        '3' => Some(0x4f),
        '4' => Some(0x66),
        '5' => Some(0x6d),
        '6' => Some(0x7d),
        '7' => Some(0x07),
        '8' => Some(0x7f),
        '9' => Some(0x6f),
        '-' => Some(0x40),
        _ => None,
    };
    if let Some(m) = basic {
        return if fourteen {
            (m & 0x3f) | if m & 0x40 != 0 { 0xc0 } else { 0 }
        } else {
            m
        };
    }
    if !fourteen {
        if ch == 'o' {
            return 0x63;
        }
        if ch == '\'' {
            return 0x02;
        }
        if ch == '"' {
            return 0x22;
        }
        return match ch.to_ascii_uppercase() {
            'E' => 0x79,
            'R' => 0x50,
            'O' => 0x3f,
            'A' => 0x77,
            'P' => 0x73,
            'F' => 0x71,
            'L' => 0x38,
            _ => 0,
        };
    }
    let (a, b, c, d, e, f, g, h, i, j, k, l, m, n) = (
        1, 2, 4, 8, 16, 32, 64, 128, 256, 512, 1024, 2048, 4096, 8192,
    );
    match ch.to_ascii_uppercase() {
        'A' => a | b | c | e | f | g | h,
        'B' => a | b | c | d | h | j | m,
        'C' => a | d | e | f,
        'D' => a | b | c | d | j | m,
        'E' => a | d | e | f | g | h,
        'F' => a | e | f | g | h,
        'G' => a | c | d | e | f | h,
        'H' => b | c | e | f | g | h,
        'I' => a | d | j | m,
        'J' => b | c | d | e,
        'K' => e | f | g | k | l,
        'L' => d | e | f,
        'M' => b | c | e | f | i | k,
        'N' => b | c | e | f | i | l,
        'O' => a | b | c | d | e | f,
        'P' => a | b | e | f | g | h,
        'Q' => a | b | c | d | e | f | l,
        'R' => a | b | e | f | g | h | l,
        'S' => a | c | d | f | g | h,
        'T' => a | j | m,
        'U' => b | c | d | e | f,
        'V' => e | f | k | n,
        'W' => b | c | e | f | l | n,
        'X' => i | k | l | n,
        'Y' => i | k | m,
        'Z' => a | d | k | n,
        '+' => g | h | j | m,
        '=' => g | h | d,
        '/' => k | n,
        '_' => d,
        '?' => a | b | h | m,
        _ => 0,
    }
}

fn endpoints(fourteen: bool) -> Vec<([f32; 2], [f32; 2])> {
    let mut lines = vec![
        ([0.12, 0.03], [0.88, 0.03]),
        ([0.97, 0.10], [0.97, 0.43]),
        ([0.97, 0.57], [0.97, 0.90]),
        ([0.12, 0.97], [0.88, 0.97]),
        ([0.03, 0.57], [0.03, 0.90]),
        ([0.03, 0.10], [0.03, 0.43]),
    ];
    if fourteen {
        lines.extend([
            ([0.10, 0.50], [0.43, 0.50]),
            ([0.57, 0.50], [0.90, 0.50]),
            ([0.15, 0.12], [0.43, 0.42]),
            ([0.50, 0.10], [0.50, 0.42]),
            ([0.85, 0.12], [0.57, 0.42]),
            ([0.57, 0.58], [0.85, 0.88]),
            ([0.50, 0.58], [0.50, 0.90]),
            ([0.43, 0.58], [0.15, 0.88]),
        ]);
    } else {
        lines.push(([0.12, 0.50], [0.88, 0.50]));
    }
    lines
}

fn polygon(a: Pos2, b: Pos2, width: f32) -> Vec<Pos2> {
    let along = (b - a).normalized();
    let across = vec2(-along.y, along.x) * width * 0.5;
    let tip = along * (width * 0.6).min((b - a).length() * 0.45);
    vec![
        a,
        a + tip + across,
        b - tip + across,
        b,
        b - tip - across,
        a + tip - across,
    ]
}

pub fn draw_raw(p: &egui::Painter, rect: Rect, bits: &[u32; 12], ink: Color32, bold: bool) {
    let weight = if bold { 1.65 } else { 1.0 };
    let pitch = rect.width() / 12.;
    let height = (pitch * 1.56).min(rect.height());
    let width = height * 0.49;
    let y = rect.center().y - height / 2.;
    let lines = endpoints(true);
    let mapping = [0, 1, 2, 3, 4, 5, 6, 7, 9, 12, 10, 8, 11, 13];
    for (i, raw) in bits.iter().enumerate() {
        let x = rect.left() + i as f32 * pitch;
        for (source, target) in mapping.iter().enumerate() {
            if raw & (1 << source) != 0 {
                let (a, b) = lines[*target];
                p.add(Shape::convex_polygon(
                    polygon(
                        pos2(x + a[0] * width, y + a[1] * height),
                        pos2(x + b[0] * width, y + b[1] * height),
                        height * 0.045 * weight,
                    ),
                    ink,
                    Stroke::NONE,
                ));
            }
        }
        let radius = height * 0.035 * if bold { 1.25 } else { 1.0 };
        if raw & (1 << 14) != 0 {
            p.circle_filled(
                pos2(x + width + radius * 2., y + height * 0.96),
                radius,
                ink,
            );
        }
        if raw & (1 << 15) != 0 {
            p.line_segment(
                [
                    pos2(x + width + radius * 2., y + height * 0.96),
                    pos2(x + width, y + height * 1.08),
                ],
                Stroke::new(radius, ink),
            );
        }
        if raw & (1 << 16) != 0 {
            for h in [0.35, 0.7] {
                p.circle_filled(pos2(x + width + radius * 2., y + height * h), radius, ink);
            }
        }
    }
}

pub fn draw(
    p: &egui::Painter,
    rect: Rect,
    text: &str,
    cells: usize,
    fourteen: bool,
    ink: Color32,
    bold: bool,
) {
    let mut glyphs: Vec<(char, char)> = Vec::new();
    for ch in text.chars() {
        if ch == '.' || ch == ',' {
            if glyphs.is_empty() {
                glyphs.push(('0', ' '));
            }
            glyphs.last_mut().unwrap().1 = ch;
        } else {
            glyphs.push((ch, ' '));
        }
    }
    glyphs.truncate(cells);
    let pitch = rect.width() / cells as f32;
    let height = (pitch * 1.56).min(rect.height());
    let width = height * 0.49;
    let left = if text.chars().any(|c| c.is_ascii_alphabetic()) {
        rect.left()
    } else {
        rect.left() + (cells - glyphs.len()) as f32 * pitch
    };
    let y = rect.center().y - height * 0.5;
    let lines = endpoints(fourteen);
    for (index, (ch, punct)) in glyphs.iter().enumerate() {
        let x = left + index as f32 * pitch;
        let bits = mask(*ch, fourteen);
        for (i, (a, b)) in lines.iter().enumerate() {
            if bits & (1 << i) == 0 {
                continue;
            }
            let project = |pt: [f32; 2]| {
                pos2(
                    x + pt[0] * width + height * 0.07 * (1. - pt[1]),
                    y + pt[1] * height,
                )
            };
            let (a, b) = (project(*a), project(*b));
            let thickness =
                height * if fourteen { 0.042 } else { 0.065 } * if bold { 1.65 } else { 1.0 };
            if !fourteen {
                p.add(Shape::convex_polygon(
                    polygon(a, b, thickness * 2.8),
                    Color32::from_rgba_unmultiplied(255, 35, 22, 17),
                    Stroke::NONE,
                ));
            }
            p.add(Shape::convex_polygon(
                polygon(a, b, thickness),
                ink,
                Stroke::NONE,
            ));
        }
        if *punct != ' ' {
            let dot = pos2(x + pitch * 0.87, y + height * 0.96);
            p.circle_filled(dot, height * 0.038 * if bold { 1.25 } else { 1.0 }, ink);
            if *punct == ',' {
                p.line_segment(
                    [dot, dot + vec2(-height * 0.035, height * 0.075)],
                    Stroke::new(height * 0.028 * if bold { 1.25 } else { 1.0 }, ink),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fourteen_segments_render_the_alphabet() {
        for c in 'A'..='Z' {
            assert_ne!(mask(c, true), 0, "{c}");
            assert!(mask(c, true) < 1 << 14);
        }
        assert_ne!(mask('K', true), mask('H', true));
    }
    #[test]
    fn numeric_masks_match_each_display() {
        assert_eq!(mask('8', false).count_ones(), 7);
        assert_eq!(mask('8', true).count_ones(), 8);
        assert_eq!(mask('1', true).count_ones(), 2);
        assert_eq!(endpoints(true).len(), 14);
        assert_eq!(endpoints(false).len(), 7);
    }
}
