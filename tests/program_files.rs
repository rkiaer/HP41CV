use calculadoras_classicas::{
    hp_hardware::HpHardware, program_file::ProgramFile, ti_hardware::TiHardware,
};

#[test]
fn supplied_hp_example_saved_by_desktop_runs() {
    let file =
        ProgramFile::from_bytes(include_bytes!("../examples/programas/quadrado.hp41prog")).unwrap();
    let mut hp = HpHardware::default();
    file.apply_hp(&mut hp).unwrap();
    hp_keys(&mut hp, &[0x12, 0x82, 0x77, 0x37, 0x37, 0x37, 0x86, 0x87]);
    assert_eq!(hp.cpu.text(), "9.0000");
}
#[test]
fn supplied_ti_example_saved_by_desktop_runs() {
    let file =
        ProgramFile::from_bytes(include_bytes!("../examples/programas/quadrado.ti59prog")).unwrap();
    let mut ti = TiHardware::default();
    file.apply_ti(&mut ti).unwrap();
    for key in [83, 91] {
        ti.tap(key);
    }
    assert_eq!(ti.text.trim().trim_end_matches('.'), "4");
}
fn hp_keys(hp: &mut HpHardware, keys: &[u8]) {
    for k in keys {
        hp.cpu.tap(*k);
    }
}
fn hp_xeq(hp: &mut HpHardware, name: &str) {
    let skin = calculadoras_classicas::skin::load()
        .into_iter()
        .next()
        .unwrap();
    hp_keys(hp, &[0x32, 0xc4]);
    for c in name.chars() {
        let i = skin
            .keys
            .iter()
            .position(|k| k.alpha == c.to_string())
            .unwrap();
        hp.cpu.tap(calculadoras_classicas::hp_hardware::KEYS[i]);
    }
    hp.cpu.tap(0xc4);
}
#[test]
fn hp_native_program_round_trip_keeps_current_stack_and_data() {
    let mut source = HpHardware::default();
    hp_keys(
        &mut source,
        &[0xc5, 0x12, 0x72, 0x37, 0x37, 0x13, 0x16, 0x12, 0x83, 0xc5],
    );
    let file = ProgramFile::capture_hp(&source).unwrap();
    let bytes = file.to_bytes().unwrap();
    let file = ProgramFile::from_bytes(&bytes).unwrap();
    let mut target = HpHardware::default();
    hp_keys(&mut target, &[0x34, 0x72, 0x37, 0x36]);
    let saved = target.cpu.ram[0xf0];
    let stack = target.cpu.ram[..5].to_vec();
    file.apply_hp(&mut target).unwrap();
    assert_eq!(target.cpu.ram[0xf0], saved);
    assert_eq!(&target.cpu.ram[..5], stack);
    hp_keys(
        &mut target,
        &[0x12, 0x82, 0x77, 0x37, 0x37, 0x37, 0x86, 0x87],
    );
    assert_eq!(target.cpu.text(), "9.0000");
}
#[test]
fn ti_native_steps_round_trip_and_execute() {
    let mut source = TiHardware::default();
    for key in [31, 21, 71, 11, 33, 91, 31] {
        source.tap(key);
    }
    let before = (0..source.partition())
        .map(|i| source.program_step(i))
        .collect::<Vec<_>>();
    let file = ProgramFile::from_bytes(
        &ProgramFile::capture_ti(&source)
            .unwrap()
            .to_bytes()
            .unwrap(),
    )
    .unwrap();
    let mut target = TiHardware::default();
    for key in [84, 42, 92, 82] {
        target.tap(key);
    }
    file.apply_ti(&mut target).unwrap();
    assert_eq!(target.register(1), 3.);
    assert_eq!(
        (0..target.partition())
            .map(|i| target.program_step(i))
            .collect::<Vec<_>>(),
        before
    );
    for key in [83, 11] {
        target.tap(key);
    }
    assert_eq!(target.text.trim().trim_end_matches('.'), "4");
}
#[test]
fn wrong_model_corruption_and_future_version_do_not_mutate_machine() {
    let hp = HpHardware::default();
    let file = ProgramFile::capture_hp(&hp).unwrap();
    let mut ti = TiHardware::default();
    let before = ti.cpu.reference_state();
    assert!(file.apply_ti(&mut ti).is_err());
    assert_eq!(ti.cpu.reference_state(), before);
    let mut json: serde_json::Value = serde_json::from_slice(&file.to_bytes().unwrap()).unwrap();
    json["payload"]["program"]["native"]["ram"][200][0] = serde_json::json!(9);
    assert!(ProgramFile::from_bytes(&serde_json::to_vec(&json).unwrap()).is_err());
    json["version"] = serde_json::json!(2);
    assert!(ProgramFile::from_bytes(&serde_json::to_vec(&json).unwrap()).is_err());
    assert!(ProgramFile::from_bytes(b"{").is_err());
}
#[test]
fn files_write_replace_and_read_on_disk() {
    let path = std::env::temp_dir().join(format!(
        "ti59-program-roundtrip-{}.ti59prog",
        std::process::id()
    ));
    let mut ti = TiHardware::default();
    let file = ProgramFile::capture_ti(&ti).unwrap();
    file.write(&path).unwrap();
    for key in [31, 33, 91, 31] {
        ti.tap(key);
    }
    ProgramFile::capture_ti(&ti).unwrap().write(&path).unwrap();
    let file = ProgramFile::read(&path).unwrap();
    let mut loaded = TiHardware::default();
    file.apply_ti(&mut loaded).unwrap();
    assert_eq!(loaded.program_step(0), 33);
    std::fs::remove_file(path).unwrap();
}
#[test]
fn hp_changed_size_warns_and_preserves_logical_registers() {
    let mut source = HpHardware::default();
    hp_keys(
        &mut source,
        &[0xc5, 0x12, 0x72, 0x37, 0x37, 0x13, 0x16, 0x12, 0x83, 0xc5],
    );
    hp_xeq(&mut source, "SIZE");
    hp_keys(&mut source, &[0x37, 0x76, 0x37]);
    let file = ProgramFile::from_bytes(
        &ProgramFile::capture_hp(&source)
            .unwrap()
            .to_bytes()
            .unwrap(),
    )
    .unwrap();
    let mut target = HpHardware::default();
    hp_keys(
        &mut target,
        &[0x34, 0x72, 0x86, 0x37, 0x75, 0x72, 0x37, 0x36],
    );
    let preview = file.preview_hp(&target).unwrap();
    assert_eq!(preview.lost_registers, vec![30]);
    file.apply_hp(&mut target).unwrap();
    let snapshot = calculadoras_classicas::registers::hp_snapshot(&target);
    assert_eq!(snapshot.memory.len(), 20);
    assert_eq!(snapshot.memory[1].1, "5");
    hp_keys(
        &mut target,
        &[0x12, 0x82, 0x77, 0x37, 0x37, 0x37, 0x86, 0x87],
    );
    assert_eq!(target.cpu.text(), "9.0000");
}
#[test]
fn ti_partition_change_warns_before_overwriting_data() {
    let mut source = TiHardware::default();
    for key in [73, 21, 64, 82, 62] {
        source.tap(key);
    } // 5 OP 17 -> 560 passos
    assert_eq!(source.partition(), 560);
    for key in [31, 33, 91, 31] {
        source.tap(key);
    }
    let file = ProgramFile::from_bytes(
        &ProgramFile::capture_ti(&source)
            .unwrap()
            .to_bytes()
            .unwrap(),
    )
    .unwrap();
    let mut target = TiHardware::default();
    for key in [84, 42, 73, 73, 72, 42, 92, 82] {
        target.tap(key);
    } // R55=3, R01=4
    assert_eq!(file.preview_ti(&target).unwrap().lost_registers, vec![55]);
    file.apply_ti(&mut target).unwrap();
    assert_eq!(target.partition(), 560);
    assert_eq!(target.register(1), 4.);
    for key in [83, 91] {
        target.tap(key);
    }
    assert_eq!(target.text.trim().trim_end_matches('.'), "4");
}
#[test]
fn saving_and_loading_reject_pending_keyboard_or_running_program() {
    let hp = HpHardware::default();
    let file = ProgramFile::capture_hp(&hp).unwrap();
    let mut hp = hp;
    hp.key_index(33);
    assert!(ProgramFile::capture_hp(&hp).is_err());
    assert!(file.apply_hp(&mut hp).is_err());
    let mut ti = TiHardware::default();
    ti.key(31);
    assert!(ProgramFile::capture_ti(&ti).is_err());
}
#[test]
fn hp_named_program_saved_in_prgm_mode_runs_after_load() {
    let mut source = HpHardware::default();
    hp_keys(
        &mut source,
        &[
            0xc5, 0x12, 0x72, 0xc4, 0x74, 0x14, 0xc4, 0x13, 0x16, 0x12, 0x83,
        ],
    );
    assert_ne!(source.cpu.ann & 2, 0);
    let file = ProgramFile::from_bytes(
        &ProgramFile::capture_hp(&source)
            .unwrap()
            .to_bytes()
            .unwrap(),
    )
    .unwrap();
    let mut target = HpHardware::default();
    file.apply_hp(&mut target).unwrap();
    if target.cpu.ann & 2 != 0 {
        target.cpu.tap(0xc5);
    }
    target.cpu.tap(0x35);
    hp_xeq(&mut target, "SQ");
    assert_eq!(target.cpu.text(), "16.0000");
}
