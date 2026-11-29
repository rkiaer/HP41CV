use calculadoras_classicas::{hp_hardware::KEYS, nut::Nut, skin};
#[test]
fn ti_print_button_immediately_after_connect() {
    let mut ti = calculadoras_classicas::ti_hardware::TiHardware::default();
    ti.set_printer(true);
    ti.print_button(false);
    for _ in 0..200 {
        ti.tick(16);
    }
    assert!(
        !ti.paper.is_empty(),
        "PC={:04x} FA={:04x} FB={:04x}",
        ti.cpu.pc,
        ti.cpu.fa,
        ti.cpu.fb
    );
}
fn xeq(cpu: &mut Nut, name: &str) {
    let skin = skin::load().into_iter().next().unwrap();
    cpu.tap(KEYS[15]);
    cpu.tap(KEYS[3]);
    for c in name.chars() {
        let i = skin
            .keys
            .iter()
            .position(|k| k.alpha == c.to_string())
            .unwrap();
        cpu.tap(KEYS[i]);
    }
    cpu.tap(KEYS[3]);
}
#[test]
fn hp_printer_prx_executes_module_rom() {
    let mut cpu = Nut::boot();
    cpu.set_printer(true);
    cpu.tap(0x76);
    cpu.tap(0x13);
    xeq(&mut cpu, "PRX");
    cpu.settle(2_000_000);
    let text = cpu
        .printer
        .paper
        .iter()
        .map(|l| l.text())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        text.contains("2.0000"),
        "display: {}, paper: {:?}, pc {:x}",
        cpu.text(),
        text,
        cpu.pc
    );
}
#[test]
fn hp_register_view_reads_live_memory_without_changes() {
    let mut cpu = Nut::boot();
    for k in [0x76, 0x72, 0x37, 0x37, 0x86, 0x72, 0x37, 0x36] {
        cpu.tap(k);
    }
    let mut hp = calculadoras_classicas::hp_hardware::HpHardware::default();
    hp.cpu = cpu;
    let before = serde_json::to_vec(&hp.cpu).unwrap();
    let snapshot = calculadoras_classicas::registers::hp_snapshot(&hp);
    assert_eq!(snapshot.memory.len(), 273);
    assert_eq!(snapshot.memory[0].1, "2");
    assert_eq!(snapshot.memory[1].1, "3");
    assert_eq!(serde_json::to_vec(&hp.cpu).unwrap(), before);
    xeq(&mut hp.cpu, "SIZE");
    for key in [0x37, 0x76, 0x37] {
        hp.cpu.tap(key);
    }
    assert_eq!(
        calculadoras_classicas::registers::hp_snapshot(&hp)
            .memory
            .len(),
        20
    );
}
#[test]
fn hp_printer_pra_and_graphics_use_module_rom() {
    let mut cpu = Nut::boot();
    cpu.set_printer(true);
    cpu.tap(KEYS[3]);
    for i in [11, 8, 16, 16, 20] {
        cpu.tap(KEYS[i]);
    }
    cpu.tap(KEYS[3]);
    xeq(&mut cpu, "PRA");
    let text = cpu
        .printer
        .paper
        .iter()
        .map(|l| l.text())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("HELLO"), "{text:?}, {}", cpu.text());
    for key in [0x36, 0x76, 0x34] {
        cpu.tap(key);
    }
    xeq(&mut cpu, "ACCOL");
    xeq(&mut cpu, "PRBUF");
    assert!(cpu
        .printer
        .paper
        .iter()
        .any(|line| line.columns.iter().any(|c| *c == 127)));
}
#[test]
fn hp_printer_physical_print_button() {
    let mut hp = calculadoras_classicas::hp_hardware::HpHardware::default();
    hp.cpu.set_printer(true);
    hp.cpu.tap(KEYS[0]);
    hp.cpu.tap(KEYS[0]);
    hp.cpu.tap(0x86);
    hp.cpu.tap(0x13);
    hp.print_button(false);
    for _ in 0..200 {
        hp.tick(100);
    }
    let text = hp
        .cpu
        .printer
        .paper
        .iter()
        .map(|l| l.text())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("3.0000"), "{text:?}, {}", hp.cpu.text());
}
#[test]
fn ti_register_view_and_printer() {
    let mut ti = calculadoras_classicas::ti_hardware::TiHardware::default();
    for k in [84, 42, 92, 82] {
        ti.tap(k);
    }
    let before = ti.cpu.reference_state();
    let snapshot = calculadoras_classicas::registers::ti_snapshot(&ti);
    assert_eq!(snapshot.memory[1].1, "3");
    assert_eq!(snapshot.memory[60].1, "programa");
    assert_eq!(ti.cpu.reference_state(), before);
    ti.set_printer(true);
    ti.tap(25);
    ti.tap(73);
    ti.tap(21);
    ti.tap(94);
    for _ in 0..100 {
        ti.tick(100);
    }
    assert!(ti.paper.contains('5'), "{:?}", ti.paper);
    let old = ti.paper.len();
    ti.print_button(true);
    for _ in 0..50 {
        ti.tick(100);
    }
    assert!(ti.paper.len() > old);
    let old = ti.paper.len();
    ti.print_button(false);
    for _ in 0..50 {
        ti.tick(100);
    }
    assert!(ti.paper.len() > old);
}
#[test]
fn hp_printer_normal_mode_follows_calculator() {
    let mut hp = calculadoras_classicas::hp_hardware::HpHardware::default();
    hp.cpu.set_printer(true);
    hp.cpu.printer.set_mode(1);
    for key in [0x76, 0x13, 0x86, 0x15] {
        hp.cpu.tap(key);
    }
    let text = hp
        .cpu
        .printer
        .paper
        .iter()
        .map(|l| l.text())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        text.contains("2.0000") && text.contains("3.0000"),
        "{text:?}, {}",
        hp.cpu.text()
    );
}

#[test]
fn register_bases_decode_bcd_or_preserve_raw_nibbles_without_mutation() {
    use calculadoras_classicas::{
        hp_hardware::HpHardware,
        registers::{self, Base},
        ti_hardware::TiHardware,
    };
    let mut hp = HpHardware::default();
    for key in [0x76, 0x72, 0x37, 0x37] {
        hp.cpu.tap(key);
    }
    let before = serde_json::to_vec(&hp.cpu).unwrap();
    let dec = registers::hp_snapshot_base(&hp, Base::Decimal);
    let hex = registers::hp_snapshot_base(&hp, Base::Hexadecimal);
    assert_eq!(dec.memory[0].1, "2");
    assert_eq!(hex.memory[0].1, "0x02000000000000");
    assert_eq!(before, serde_json::to_vec(&hp.cpu).unwrap());
    let mut ti = TiHardware::default();
    for key in [83, 42, 92, 92] {
        ti.tap(key);
    }
    let before = ti.cpu.reference_state();
    let ram = ti.cpu.ram;
    let dec = registers::ti_snapshot_base(&ti, Base::Decimal);
    let hex = registers::ti_snapshot_base(&ti, Base::Hexadecimal);
    assert_eq!(dec.memory[0].1, "2");
    assert_eq!(
        hex.memory[0].1,
        registers::raw_register(ti.data_register_raw(0).unwrap(), Base::Hexadecimal)
    );
    assert_eq!(before, ti.cpu.reference_state());
    assert_eq!(ram, ti.cpu.ram);
    assert_eq!(
        registers::raw_register(&[15; 16], Base::Decimal),
        "18446744073709551615"
    );
    assert_eq!(
        registers::raw_register(&[0; 14], Base::Hexadecimal),
        "0x00000000000000"
    );
    assert_eq!(registers::raw_register(&[10, 1], Base::Decimal), "26");
}
