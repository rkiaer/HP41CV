use calculadoras_classicas::nut::Nut;
#[test]
fn rom_boot_and_rpn() {
    let mut cpu = Nut::boot();
    assert_eq!(cpu.text().trim(), "0.0000");
    for key in [0x76, 0x13, 0x86, 0x15, 0x35, 0x16] {
        cpu.tap(key);
    }
    assert_eq!(cpu.text().trim(), "20.0000");
}
#[test]
fn original_keys_record_and_execute_square() {
    let mut cpu = Nut::boot();
    // PRGM, SHIFT STO (LBL), 00, ENTER, *, SHIFT EEX (RTN), PRGM.
    for key in [0xc5, 0x12, 0x72, 0x37, 0x37, 0x13, 0x16, 0x12, 0x83, 0xc5] {
        cpu.tap(key);
    }
    // GTO .000, 3, R/S.
    for key in [0x12, 0x82, 0x77, 0x37, 0x37, 0x37, 0x86, 0x87] {
        cpu.tap(key);
    }
    assert_eq!(cpu.text().trim(), "9.0000");
    let bytes = serde_json::to_vec(&cpu).unwrap();
    let restored = calculadoras_classicas::hp_hardware::HpHardware::restore(&bytes).unwrap();
    assert_eq!(restored.cpu.ram, cpu.ram);
    assert_eq!(restored.cpu.text(), cpu.text());
}
#[test]
fn continuous_memory_has_cv_capacity() {
    let mut cpu = Nut::boot();
    cpu.tap(0xc5);
    assert!(cpu.text().contains("REG 46"), "{}", cpu.text());
}
#[test]
fn queued_physical_keys_are_not_lost() {
    let mut hp = calculadoras_classicas::hp_hardware::HpHardware::default();
    for i in [33, 19, 34, 27, 28, 31] {
        hp.key_index(i);
    }
    for _ in 0..150 {
        hp.tick(100);
    }
    assert_eq!(hp.cpu.text(), "20.0000");
}
#[test]
fn math_vectors_through_rom_keyboard() {
    use calculadoras_classicas::{hp_hardware::KEYS, skin};
    let skin = skin::load().into_iter().next().unwrap();
    let vectors: serde_json::Value =
        serde_json::from_str(include_str!("vectors/hp41.json")).unwrap();
    for vector in vectors.as_array().unwrap() {
        if vector["keys"]
            .as_array()
            .unwrap()
            .iter()
            .any(|k| matches!(k.as_str(), Some("D-R" | "%CH")))
        {
            continue;
        }
        let mut cpu = Nut::boot();
        for token in vector["keys"].as_array().unwrap() {
            let token = token.as_str().unwrap();
            let alias = match token {
                "%" => "PERCENT",
                other => other,
            };
            if let Some(i) = skin.keys.iter().position(|k| k.action == alias) {
                cpu.tap(KEYS[i]);
            } else if let Some(i) = skin.keys.iter().position(|k| k.shift == alias) {
                cpu.tap(KEYS[14]);
                cpu.tap(KEYS[i]);
            } else {
                cpu.tap(KEYS[15]);
                cpu.tap(KEYS[3]);
                for letter in token.chars() {
                    let i = skin
                        .keys
                        .iter()
                        .position(|k| k.alpha == letter.to_string())
                        .unwrap();
                    cpu.tap(KEYS[i]);
                }
                cpu.tap(KEYS[3]);
            }
        }
        let text = cpu.text().replace(',', "");
        let value: f64 = text
            .parse()
            .unwrap_or_else(|_| panic!("{}: {}", vector["name"], text));
        let expected = vector["x"].as_f64().unwrap();
        assert!(
            (value - expected).abs() <= 0.000051,
            "{}: {} != {}",
            vector["name"],
            value,
            expected
        );
    }
}
