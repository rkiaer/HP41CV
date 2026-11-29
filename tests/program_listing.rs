use calculadoras_classicas::{
    hp_hardware::HpHardware, program_file::ProgramFile, program_listing as listing, skin,
    ti_hardware::TiHardware,
};
#[test]
fn hp_listing_decodes_real_memory_and_tracks_prgm_sst_bst() {
    let file =
        ProgramFile::from_bytes(include_bytes!("../examples/programas/quadrado.hp41prog")).unwrap();
    let mut hp = HpHardware::default();
    file.apply_hp(&mut hp).unwrap();
    let before = serde_json::to_vec(&hp.cpu).unwrap();
    let list = listing::hp(&hp.cpu);
    assert_eq!(
        list.lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>(),
        ["LBL 00", "ENTER↑", "×", "RTN", ".END."]
    );
    assert_eq!(before, serde_json::to_vec(&hp.cpu).unwrap());
    for key in [0x12, 0x82, 0x77, 0x37, 0x37, 0x37, 0xc5] {
        hp.cpu.tap(key);
    }
    for expected in ["LBL 00", "ENTER↑", "×", "RTN"] {
        hp.cpu.tap(0xc2);
        let list = listing::hp(&hp.cpu);
        assert_eq!(
            list.active.map(|i| list.lines[i].text.clone()),
            Some(expected.into()),
            "visor {}",
            hp.cpu.text()
        );
    }
    hp.cpu.tap(0x12);
    hp.cpu.tap(0xc2);
    let list = listing::hp(&hp.cpu);
    assert_eq!(list.lines[list.active.unwrap()].text, "×");
}
#[test]
fn hp_decode_labels_numbers_strings_and_multibyte_registers() {
    for (raw, text) in [
        (vec![0xc0, 0, 0xf3, 0, 0x53, 0x51], "LBL \"SQ\""),
        (vec![0x11, 0x12, 0x1a, 0x15], "12.5"),
        (vec![0x91, 0x81], "STO IND 01"),
        (vec![0xf3, 0x41, 0x42, 0x43], "\"ABC\""),
        (vec![0xe0, 0, 0x66], "XEQ A"),
    ] {
        let (n, decoded) = listing::decode_hp(&raw);
        assert_eq!(n, raw.len());
        assert_eq!(decoded, text);
    }
}

#[test]
fn ti_library_uses_bcd_codes_without_changing_cpu() {
    let mut ti = TiHardware::default();
    let skin = skin::load().into_iter().nth(1).unwrap();
    let address = ti
        .cpu
        .library_bytes()
        .iter()
        .enumerate()
        .skip(54)
        .find(|(_, b)| **b == 0x33)
        .map(|(i, _)| i)
        .unwrap();
    ti.cpu.scom[0][3] = 1;
    let before = ti.cpu.reference_state();
    let list = listing::ti(&ti, &skin);
    assert!(!list.lines[0].executable);
    assert_eq!(list.entry_points[0].0, 54);
    assert!(list.lines[address].executable);
    assert_eq!(list.lines[address].text, "x^2");
    assert_eq!(list.lines[address].bytes, vec![0x33]);
    for (line, raw) in list.lines.iter().zip(ti.cpu.library_bytes()) {
        assert_eq!(line.bytes, vec![*raw]);
    }
    assert_eq!(before, ti.cpu.reference_state());
}
#[test]
fn ti_listing_decodes_original_codes_and_is_read_only() {
    let mut ti = TiHardware::default();
    for k in [31, 21, 71, 11, 33, 91, 31] {
        ti.tap(k);
    }
    let skin = skin::load().into_iter().nth(1).unwrap();
    let before = ti.cpu.reference_state();
    let list = listing::ti(&ti, &skin);
    assert_eq!(list.lines.len(), 480);
    assert_eq!(list.lines[0].text, "Lbl");
    assert_eq!(list.lines[1].text, "A");
    assert_eq!(list.lines[2].text, "x^2");
    assert_eq!(list.lines[3].text, "R/S");
    assert_eq!(ti.cpu.reference_state(), before);
    ti.tap(81);
    ti.tap(31);
    let list = listing::ti(&ti, &skin);
    assert_eq!(list.active, Some(0));
    ti.tap(41);
    assert_eq!(listing::ti(&ti, &skin).active, Some(1));
    ti.tap(51);
    assert_eq!(listing::ti(&ti, &skin).active, Some(0));
}
#[test]
fn ti_cursor_observes_rom_dispatch_during_program_execution() {
    let mut ti = TiHardware::default();
    for k in [31, 73, 21, 61, 91, 31, 81] {
        ti.tap(k);
    }
    let skin = skin::load().into_iter().nth(1).unwrap();
    ti.cpu.key(91, true);
    let mut seen = std::collections::BTreeSet::new();
    for n in 0..200000 {
        if n == 1422 {
            ti.cpu.key(91, false);
        }
        ti.cpu.step();
        if let Some(active) = ti.cpu.active_ram_step() {
            seen.insert(active);
            let list = listing::ti(&ti, &skin);
            assert_eq!(list.active, Some(active));
        }
    }
    assert!(
        seen.contains(&0) && seen.contains(&1) && seen.contains(&2),
        "{seen:?}"
    );
}
#[test]
fn hp_pause_highlights_the_instruction_being_executed() {
    let mut hp = HpHardware::default();
    for key in [
        0xc5, 0x12, 0x72, 0x37, 0x37, 0x36, 0x32, 0xc4, 0x83, 0x74, 0xc0, 0xc4, 0x76, 0x12, 0x83,
        0xc5, 0x12, 0x82, 0x77, 0x37, 0x37, 0x37,
    ] {
        hp.cpu.tap(key);
    }
    hp.cpu.press(0x87);
    hp.cpu.run_cycles(2000);
    hp.cpu.release();
    hp.cpu.run_cycles(3000);
    let list = listing::hp(&hp.cpu);
    assert_eq!(list.lines[list.active.unwrap()].text, "PSE");
    assert_ne!(hp.cpu.ram[14][0] & 2, 0);
}
