use calculadoras_classicas::{
    execution::Command, hp_hardware::HpHardware, program_file::ProgramFile, ti_hardware::TiHardware,
};
fn hp_wait(hp: &mut HpHardware) {
    for _ in 0..1000 {
        hp.tick(16);
        let s = hp.execution_status();
        if s.run || s.pause || s.step {
            return;
        }
    }
    panic!("HP: {}", hp.execution_status().label);
}
fn ti_wait(ti: &mut TiHardware) {
    for _ in 0..2000 {
        ti.tick(16);
        let s = ti.execution_status();
        if s.run || s.pause || s.step {
            return;
        }
    }
    panic!("TI: {}, PC {:04x}", ti.execution_status().label, ti.cpu.pc);
}
#[test]
fn hp_panel_sst_executes_native_instructions_one_at_a_time() {
    let mut hp = HpHardware::default();
    ProgramFile::from_bytes(include_bytes!("../examples/programas/quadrado.hp41prog"))
        .unwrap()
        .apply_hp(&mut hp)
        .unwrap();
    for key in [0x12, 0x82, 0x77, 0x37, 0x37, 0x37, 0x86] {
        hp.cpu.tap(key);
    }
    let program = hp.cpu.ram[0xc0..0xef].to_vec();
    for _ in 0..3 {
        hp.execution_command(Command::Step).unwrap();
        hp_wait(&mut hp);
    }
    assert_eq!(hp.cpu.text(), "9.0000");
    assert_eq!(&hp.cpu.ram[0xc0..0xef], program);
    hp.execution_command(Command::Stop).unwrap();
    hp_wait(&mut hp);
    assert_eq!(hp.cpu.text(), "9.0000");
    let list = calculadoras_classicas::program_listing::hp(&hp.cpu);
    assert_eq!(list.active, Some(0));
}
#[test]
fn ti_panel_sst_and_reset_keep_program_and_value() {
    let mut ti = TiHardware::default();
    ProgramFile::from_bytes(include_bytes!("../examples/programas/quadrado.ti59prog"))
        .unwrap()
        .apply_ti(&mut ti)
        .unwrap();
    ti.tap(83);
    let program = ti.cpu.ram[..60].to_vec();
    ti.execution_command(Command::Step).unwrap();
    ti_wait(&mut ti);
    assert_eq!(ti.text.trim().trim_end_matches('.'), "4");
    assert_eq!(ti.cpu.program_counter(), 0);
    let mut original = TiHardware::default();
    ProgramFile::from_bytes(include_bytes!("../examples/programas/quadrado.ti59prog"))
        .unwrap()
        .apply_ti(&mut original)
        .unwrap();
    original.tap(83);
    original.tap(41);
    assert_eq!(ti.cpu.program_counter(), original.cpu.program_counter());
    assert_eq!(ti.text.trim(), original.text.trim());
    ti.execution_command(Command::Step).unwrap();
    ti_wait(&mut ti);
    assert_eq!(ti.cpu.program_counter(), 1);
    ti.execution_command(Command::Stop).unwrap();
    ti_wait(&mut ti);
    assert_eq!(ti.cpu.program_counter(), 0);
    assert_eq!(ti.text.trim().trim_end_matches('.'), "4");
    assert_eq!(&ti.cpu.ram[..60], program);
}
#[test]
fn hp_pause_resume_and_stop_use_rs_and_gto() {
    let mut hp = HpHardware::default();
    // LBL 00; 1; +; PSE; GTO 00. A pausa torna cada passagem observável.
    for key in [
        0xc5, 0x12, 0x72, 0x37, 0x37, 0x36, 0x15, 0x32, 0xc4, 0x83, 0x74, 0xc0, 0xc4, 0x12, 0x82,
        0x37, 0x37, 0xc5, 0x12, 0x82, 0x77, 0x37, 0x37, 0x37,
    ] {
        hp.cpu.tap(key);
    }
    hp.execution_command(Command::Run).unwrap();
    hp_wait(&mut hp);
    assert!(hp.program_running());
    hp.execution_command(Command::Pause).unwrap();
    hp_wait(&mut hp);
    assert!(!hp.program_running());
    let pointer = hp.cpu.ram[12];
    let stack = hp.cpu.ram[..5].to_vec();
    for _ in 0..100 {
        hp.tick(16);
    }
    assert_eq!(hp.cpu.ram[12], pointer);
    assert_eq!(&hp.cpu.ram[..5], stack);
    hp.execution_command(Command::Run).unwrap();
    hp_wait(&mut hp);
    assert!(hp.program_running());
    hp.execution_command(Command::Stop).unwrap();
    hp_wait(&mut hp);
    assert!(!hp.program_running());
    assert_eq!(
        calculadoras_classicas::program_listing::hp(&hp.cpu).active,
        Some(0)
    );
}
#[test]
fn ti_pause_is_delivered_while_rom_is_running_and_resume_keeps_counter() {
    let mut ti = TiHardware::default();
    // 1; +; 1; =; Pause; GTO 000.
    for key in [31, 82, 85, 82, 95, 21, 61, 61, 92, 92, 92, 31, 81] {
        ti.tap(key);
    }
    ti.execution_command(Command::Run).unwrap();
    ti_wait(&mut ti);
    assert!(ti.program_running());
    ti.execution_command(Command::Pause).unwrap();
    ti_wait(&mut ti);
    assert!(!ti.program_running());
    let counter = ti.cpu.program_counter();
    let ram = ti.cpu.ram;
    for _ in 0..100 {
        ti.tick(16);
    }
    assert_eq!(ti.cpu.program_counter(), counter);
    assert_eq!(ti.cpu.ram, ram);
    ti.execution_command(Command::Run).unwrap();
    ti_wait(&mut ti);
    assert!(ti.program_running());
    ti.execution_command(Command::Stop).unwrap();
    ti_wait(&mut ti);
    assert!(!ti.program_running());
    assert_eq!(ti.cpu.program_counter(), 0);
}
#[test]
fn controls_do_not_record_commands_in_prgm_or_lrn() {
    let mut hp = HpHardware::default();
    hp.cpu.tap(0xc5);
    let before = hp.cpu.ram.clone();
    for c in [Command::Run, Command::Pause, Command::Stop, Command::Step] {
        assert!(hp.execution_command(c).is_err());
    }
    assert_eq!(hp.cpu.ram, before);
    let mut ti = TiHardware::default();
    ti.tap(31);
    let before = ti.cpu.reference_state();
    for c in [Command::Run, Command::Pause, Command::Stop, Command::Step] {
        assert!(ti.execution_command(c).is_err());
    }
    assert_eq!(ti.cpu.reference_state(), before);
}
#[test]
fn ti_sst_executes_a_goto_with_its_address_operands() {
    let mut ti = TiHardware::default();
    for key in [31, 61, 92, 92, 84, 33, 91, 31, 81, 83] {
        ti.tap(key);
    }
    assert_eq!(
        (0..5).map(|i| ti.program_step(i)).collect::<Vec<_>>(),
        vec![61, 0, 3, 33, 91]
    );
    for expected in [0, 1, 3] {
        ti.execution_command(Command::Step).unwrap();
        ti_wait(&mut ti);
        assert_eq!(ti.cpu.program_counter(), expected);
        assert_eq!(ti.text.trim().trim_end_matches('.'), "2");
    }
    ti.execution_command(Command::Step).unwrap();
    ti_wait(&mut ti);
    assert_eq!(ti.text.trim().trim_end_matches('.'), "4");
}

#[test]
fn hp_sst_honors_a_conditional_skip() {
    let mut hp = HpHardware::default();
    for key in [
        0xc5, 0x12, 0x72, 0x37, 0x37, 0x12, 0x17, 0x73, 0x12, 0x83, 0xc5, 0x12, 0x82, 0x77, 0x37,
        0x37, 0x37, 0x76,
    ] {
        hp.cpu.tap(key);
    }
    for _ in 0..2 {
        hp.execution_command(Command::Step).unwrap();
        hp_wait(&mut hp);
    }
    let list = calculadoras_classicas::program_listing::hp(&hp.cpu);
    assert_eq!(list.lines[list.active.unwrap()].text, "RTN");
    assert_eq!(hp.cpu.text(), "2.0000");
}
#[test]
fn hp_stop_from_a_program_that_enabled_alpha() {
    let mut hp = HpHardware::default();
    for key in [
        0xc5, 0x12, 0x72, 0x37, 0x37, 0x32, 0xc4, 0x10, 0x73, 0x13, 0xc4, 0x32, 0xc4, 0x83, 0x74,
        0xc0, 0xc4, 0x12, 0x82, 0x37, 0x37, 0xc5, 0x12, 0x82, 0x77, 0x37, 0x37, 0x37,
    ] {
        hp.cpu.tap(key);
    }
    hp.execution_command(Command::Run).unwrap();
    hp_wait(&mut hp);
    for _ in 0..20 {
        hp.tick(16);
    }
    assert!(hp.program_running());
    hp.execution_command(Command::Stop).unwrap();
    hp_wait(&mut hp);
    assert!(!hp.program_running());
    assert!(!hp.alpha());
    assert_eq!(
        calculadoras_classicas::program_listing::hp(&hp.cpu).active,
        Some(0)
    );
}
#[test]
fn physical_ti_sst_does_not_leave_a_false_operand_status() {
    let mut ti = TiHardware::default();
    ProgramFile::from_bytes(include_bytes!("../examples/programas/quadrado.ti59prog"))
        .unwrap()
        .apply_ti(&mut ti)
        .unwrap();
    ti.tap(83);
    ti.tap(41);
    assert_eq!(ti.execution_status().label, "Parado");
    assert!(ti.execution_status().run);
}

#[test]
fn hp_breakpoint_pauses_loop_and_can_resume_and_remove() {
    let mut hp = HpHardware::default();
    for key in [
        0xc5, 0x12, 0x72, 0x37, 0x37, 0x36, 0x15, 0x32, 0xc4, 0x83, 0x74, 0xc0, 0xc4, 0x12, 0x82,
        0x37, 0x37, 0xc5, 0x12, 0x82, 0x77, 0x37, 0x37, 0x37,
    ] {
        hp.cpu.tap(key);
    }
    let list = calculadoras_classicas::program_listing::hp(&hp.cpu);
    let address = list.lines.iter().find(|l| l.text == "PSE").unwrap().address;
    hp.breakpoints.toggle(0, address);
    for _ in 0..2 {
        hp.execution_command(Command::Run).unwrap();
        for _ in 0..4000 {
            hp.tick(16);
            if hp.execution_status().label == "Ponto de parada · antes do passo" {
                break;
            }
        }
        assert_eq!(
            hp.execution_status().label,
            "Ponto de parada · antes do passo"
        );
        assert!(!hp.program_running());
        assert_eq!(hp.breakpoints.hit, Some((0, address)));
        let pointer = hp.cpu.ram[12];
        let stack = hp.cpu.ram[..5].to_vec();
        for _ in 0..100 {
            hp.tick(16);
        }
        assert_eq!(hp.cpu.ram[12], pointer);
        assert_eq!(&hp.cpu.ram[..5], stack);
    }
    hp.breakpoints.toggle(0, address);
    hp.execution_command(Command::Run).unwrap();
    for _ in 0..1000 {
        hp.tick(16);
    }
    assert!(hp.program_running());
}
#[test]
fn ti_breakpoint_pauses_loop_and_can_resume_and_remove() {
    let mut ti = TiHardware::default();
    for key in [31, 82, 85, 82, 95, 21, 61, 61, 92, 92, 92, 31, 81] {
        ti.tap(key);
    }
    ti.breakpoints.toggle(0, 4);
    for _ in 0..2 {
        ti.execution_command(Command::Run).unwrap();
        for _ in 0..4000 {
            ti.tick(16);
            if ti.execution_status().label == "Ponto de parada · antes do passo" {
                break;
            }
        }
        assert_eq!(
            ti.execution_status().label,
            "Ponto de parada · antes do passo"
        );
        assert_eq!(ti.breakpoints.hit, Some((0, 4)));
        assert!(!ti.program_running());
        let ram = ti.cpu.ram;
        let pointer = ti.cpu.program_counter();
        for _ in 0..100 {
            ti.tick(16);
        }
        assert_eq!(ti.cpu.ram, ram);
        assert_eq!(ti.cpu.program_counter(), pointer);
    }
    ti.breakpoints.clear();
    ti.execution_command(Command::Run).unwrap();
    for _ in 0..1000 {
        ti.tick(16);
    }
    assert!(ti.program_running());
}
#[test]
fn breakpoints_are_source_specific() {
    use calculadoras_classicas::execution::Breakpoints;
    let mut b = Breakpoints::default();
    b.toggle(1, 4);
    assert!(!b.contains(0, 4));
    assert!(b.contains(1, 4));
    b.toggle(1, 4);
    assert!(b.is_empty());
    b.toggle(8, 4);
    b.clear();
    assert!(b.is_empty());
}
#[test]
fn hp_exact_breakpoint_precedes_multiply_and_step_preserves_position() {
    use calculadoras_classicas::{program_listing, registers};
    let mut hp = HpHardware::default();
    ProgramFile::from_bytes(include_bytes!("../examples/programas/quadrado.hp41prog"))
        .unwrap()
        .apply_hp(&mut hp)
        .unwrap();
    for key in [0x12, 0x82, 0x77, 0x37, 0x37, 0x37, 0x86] {
        hp.cpu.tap(key);
    }
    let list = program_listing::hp_hardware(&hp);
    let address = list.lines.iter().find(|l| l.text == "×").unwrap().address;
    hp.breakpoints.toggle(0, address);
    hp.execution_command(Command::Run).unwrap();
    for _ in 0..2000 {
        hp.tick(16);
        if hp.breakpoint_cursor().is_some() {
            break;
        }
    }
    assert_eq!(hp.breakpoint_cursor(), Some((0, address)));
    assert_eq!(registers::hp_number(&hp.cpu.ram[3]), "3");
    assert_eq!(registers::hp_number(&hp.cpu.ram[2]), "3");
    let before = serde_json::to_vec(&hp.cpu).unwrap();
    for _ in 0..100 {
        hp.tick(16);
    }
    assert_eq!(before, serde_json::to_vec(&hp.cpu).unwrap());
    let list = program_listing::hp_hardware(&hp);
    assert_eq!(list.lines[list.active.unwrap()].text, "×");
    hp.execution_command(Command::Step).unwrap();
    for _ in 0..2000 {
        hp.tick(16);
        if hp.breakpoint_cursor().is_some() {
            break;
        }
    }
    let list = program_listing::hp_hardware(&hp);
    assert_eq!(list.lines[list.active.unwrap()].text, "RTN");
    assert_eq!(registers::hp_number(&hp.cpu.ram[3]), "9");
    hp.execution_command(Command::Run).unwrap();
    for _ in 0..1000 {
        hp.tick(16);
    }
    assert!(!hp.program_running());
    assert!(hp.breakpoint_cursor().is_none());
    assert_eq!(registers::hp_number(&hp.cpu.ram[3]), "9");
}
#[test]
fn ti_exact_breakpoint_precedes_square_and_step_reaches_next_dispatch() {
    use calculadoras_classicas::registers;
    let mut ti = TiHardware::default();
    ProgramFile::from_bytes(include_bytes!("../examples/programas/quadrado.ti59prog"))
        .unwrap()
        .apply_ti(&mut ti)
        .unwrap();
    ti.tap(83);
    ti.breakpoints.toggle(0, 0);
    ti.execution_command(Command::Run).unwrap();
    for _ in 0..2000 {
        ti.tick(16);
        if ti.breakpoint_cursor().is_some() {
            break;
        }
    }
    assert_eq!(ti.breakpoint_cursor(), Some((0, 0)));
    assert_eq!(
        registers::raw_register(&ti.cpu.r[0], registers::Base::Hexadecimal),
        "0x0000000000002000"
    );
    let before = ti.cpu.reference_state();
    let ram = ti.cpu.ram;
    for _ in 0..100 {
        ti.tick(16);
    }
    assert_eq!(before, ti.cpu.reference_state());
    assert_eq!(ram, ti.cpu.ram);
    ti.execution_command(Command::Step).unwrap();
    for _ in 0..2000 {
        ti.tick(16);
        if ti.breakpoint_cursor().is_some() {
            break;
        }
    }
    assert_eq!(ti.breakpoint_cursor(), Some((0, 1)));
    assert_eq!(
        registers::raw_register(&ti.cpu.r[0], registers::Base::Hexadecimal),
        "0x0000000000004000"
    );
    ti.execution_command(Command::Run).unwrap();
    for _ in 0..1000 {
        ti.tick(16);
    }
    assert!(!ti.program_running());
    assert!(ti.breakpoint_cursor().is_none());
    assert_eq!(ti.text.trim().trim_end_matches('.'), "4");
}

#[test]
fn ti_exact_steps_follow_goto_operands_and_destination() {
    let mut ti = TiHardware::default();
    for key in [31, 61, 92, 92, 84, 33, 91, 31, 81, 83] {
        ti.tap(key);
    }
    ti.breakpoints.toggle(0, 0);
    ti.execution_command(Command::Run).unwrap();
    for _ in 0..2000 {
        ti.tick(16);
        if ti.breakpoint_cursor().is_some() {
            break;
        }
    }
    assert_eq!(ti.breakpoint_cursor(), Some((0, 0)));
    for address in [1, 2, 3, 4] {
        ti.key(41); // SST original também comanda o avanço do depurador.
        for _ in 0..2000 {
            ti.tick(16);
            if ti.breakpoint_cursor().is_some() {
                break;
            }
        }
        assert_eq!(ti.breakpoint_cursor(), Some((0, address)));
    }
    assert_eq!(
        calculadoras_classicas::registers::raw_register(
            &ti.cpu.r[0],
            calculadoras_classicas::registers::Base::Hexadecimal
        ),
        "0x0000000000004000"
    );
    ti.execution_command(Command::Stop).unwrap();
    for _ in 0..2000 {
        ti.tick(16);
        if ti.execution_status().run {
            break;
        }
    }
    assert!(ti.breakpoint_cursor().is_none());
    assert_eq!(ti.cpu.program_counter(), 0);
}
#[test]
fn hp_exact_step_obeys_conditional_skip_without_stopping_on_skipped_line() {
    use calculadoras_classicas::program_listing;
    let mut hp = HpHardware::default();
    for key in [
        0xc5, 0x12, 0x72, 0x37, 0x37, 0x12, 0x17, 0x73, 0x12, 0x83, 0xc5, 0x12, 0x82, 0x77, 0x37,
        0x37, 0x37, 0x76,
    ] {
        hp.cpu.tap(key);
    }
    let list = program_listing::hp_hardware(&hp);
    let test = list
        .lines
        .iter()
        .find(|l| l.text == "X=0?")
        .unwrap()
        .address;
    let skipped = list.lines.iter().find(|l| l.text == "CHS").unwrap().address;
    hp.breakpoints.toggle(0, test);
    hp.breakpoints.toggle(0, skipped);
    hp.execution_command(Command::Run).unwrap();
    for _ in 0..2000 {
        hp.tick(16);
        if hp.breakpoint_cursor().is_some() {
            break;
        }
    }
    assert_eq!(hp.breakpoint_cursor(), Some((0, test)));
    hp.key_index(18);
    for _ in 0..2000 {
        hp.tick(16);
        if hp.breakpoint_cursor().is_some() {
            break;
        }
    }
    let list = program_listing::hp_hardware(&hp);
    assert_eq!(list.lines[list.active.unwrap()].text, "RTN");
    assert_eq!(
        calculadoras_classicas::registers::hp_number(&hp.cpu.ram[3]),
        "2"
    );
    hp.execution_command(Command::Stop).unwrap();
    for _ in 0..2000 {
        hp.tick(16);
        if hp.execution_status().run {
            break;
        }
    }
    assert!(hp.breakpoint_cursor().is_none());
    assert_eq!(program_listing::hp_hardware(&hp).active, Some(0));
}
