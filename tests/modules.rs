use calculadoras_classicas::{
    execution::Command,
    hp_hardware::{HpHardware, KEYS},
    modules::{HpModules, TiLibrary},
    program_listing as listing, skin,
    ti_hardware::TiHardware,
};
fn xeq_start(hp: &mut HpHardware, name: &str) {
    let skin = skin::load().into_iter().next().unwrap();
    hp.cpu.tap(KEYS[15]);
    hp.cpu.tap(KEYS[3]);
    for c in name.chars() {
        let i = skin
            .keys
            .iter()
            .position(|k| k.alpha == c.to_string())
            .unwrap();
        hp.cpu.tap(KEYS[i]);
    }
    hp.key_index(3);
}
fn hp_settle(hp: &mut HpHardware) {
    for _ in 0..3000 {
        hp.tick(16);
        if hp.breakpoint_cursor().is_some() || hp.execution_status().run {
            return;
        }
    }
    panic!("HP {} {:x}", hp.cpu.text(), hp.cpu.pc);
}
#[test]
fn hp_original_images_map_in_ports_and_execute_math() {
    let mut hp = HpHardware::default();
    hp.select_modules(HpModules {
        math_stat: true,
        surveying: true,
        financial: false,
    })
    .unwrap();
    assert_eq!(hp.cpu.rom_word(0x8000), 1);
    assert_eq!(hp.cpu.rom_word(0x9000), 2);
    assert_eq!(hp.cpu.rom_word(0xa000), 3);
    for (page, label) in [(8, "SINH"), (9, "NORMD"), (10, "TRAV")] {
        let list = listing::hp_rom(&hp.cpu, page);
        assert!(
            list.lines.iter().any(|l| l.text.contains(label)),
            "{page}: {:?}",
            list.lines.iter().take(5).collect::<Vec<_>>()
        );
    }
    xeq_start(&mut hp, "COSH");
    hp_settle(&mut hp);
    assert_eq!(
        calculadoras_classicas::registers::hp_number(&hp.cpu.ram[3]),
        "1"
    );
    let bytes = serde_json::to_vec(&hp.cpu).unwrap();
    let restored = HpHardware::restore(&bytes).unwrap();
    assert_eq!(restored.cpu.rom_word(0x8000), 1);
    assert!(restored.cpu.modules.surveying);
}
#[test]
fn hp_rom_breakpoint_is_before_instruction_and_steps_to_next_rom_line() {
    let mut hp = HpHardware::default();
    hp.select_modules(HpModules {
        math_stat: true,
        surveying: false,
        financial: false,
    })
    .unwrap();
    let list = listing::hp_rom(&hp.cpu, 8);
    let i = list
        .lines
        .iter()
        .position(|l| l.text == "LBL \"COSH\"")
        .unwrap();
    let target = &list.lines[i + 1];
    let address = target.address;
    hp.breakpoints.toggle(1, address);
    xeq_start(&mut hp, "COSH");
    hp_settle(&mut hp);
    assert_eq!(
        hp.breakpoint_cursor(),
        Some((1, address)),
        "{} pc {:x}",
        hp.cpu.text(),
        hp.cpu.pc
    );
    let list = listing::hp_hardware(&hp);
    assert_eq!(list.source_id, 1);
    assert_eq!(list.lines[list.active.unwrap()].address, address);
    let before = serde_json::to_vec(&hp.cpu).unwrap();
    for _ in 0..40 {
        hp.tick(16);
    }
    assert_eq!(before, serde_json::to_vec(&hp.cpu).unwrap());
    assert!(hp.select_modules(Default::default()).is_err());
    hp.execution_command(Command::Step).unwrap();
    hp_settle(&mut hp);
    assert!(hp.breakpoint_cursor().is_some());
    assert_ne!(hp.breakpoint_cursor(), Some((1, address)));
    hp.execution_command(Command::Run).unwrap();
    hp_settle(&mut hp);
    assert_eq!(
        calculadoras_classicas::registers::hp_number(&hp.cpu.ram[3]),
        "1"
    );
}
#[test]
fn ti_library_selection_preserves_ram_and_selects_real_rom() {
    let mut ti = TiHardware::default();
    let skin = skin::load().into_iter().nth(1).unwrap();
    ti.tap(83);
    ti.tap(42);
    ti.tap(92);
    ti.tap(92);
    let ram = ti.cpu.ram;
    for selection in TiLibrary::ALL {
        ti.select_library(selection).unwrap();
        assert_eq!(ti.cpu.ram, ram);
        assert_eq!(ti.library, selection);
        assert_eq!(ti.cpu.library_bytes().len(), 5000);
        let list = listing::ti_view(&ti, &skin, true);
        assert_eq!(list.source_id, 1);
        assert!(list.source.contains(selection.title()));
        for (line, byte) in list.lines.iter().zip(ti.cpu.library_bytes()) {
            assert_eq!(line.bytes, [*byte]);
        }
    }
}

#[test]
fn ti_original_libraries_run_by_pgm_and_break_before_library_byte() {
    let skin = skin::load().into_iter().nth(1).unwrap();
    for selection in [TiLibrary::Statistics, TiLibrary::Investment] {
        let mut ti = TiHardware::default();
        ti.select_library(selection).unwrap();
        for key in [21, 31, 92, 82] {
            ti.tap(key);
        } // Pgm 01
        for address in 0..5000 {
            ti.breakpoints.toggle(1, address);
        }
        ti.tap(71);
        ti.key(95); // SBR =, diagnóstico original da biblioteca
        for _ in 0..3000 {
            ti.tick(16);
            if ti.breakpoint_cursor().is_some() {
                break;
            }
        }
        let (source, address) = ti.breakpoint_cursor().expect("despacho da biblioteca");
        assert_eq!(source, 1);
        assert_eq!(ti.cpu.pc, 0x837);
        let list = listing::ti(&ti, &skin);
        assert_eq!(list.active, Some(address));
        assert_eq!(list.lines[address].bytes, [ti.cpu.library_bytes()[address]]);
        let before = ti.cpu.reference_state();
        let ram = ti.cpu.ram;
        for _ in 0..50 {
            ti.tick(16);
        }
        assert_eq!(before, ti.cpu.reference_state());
        assert_eq!(ram, ti.cpu.ram);
        assert!(ti.select_library(TiLibrary::Master).is_err());
        ti.execution_command(Command::Step).unwrap();
        for _ in 0..3000 {
            ti.tick(16);
            if ti.breakpoint_cursor().is_some() {
                break;
            }
        }
        assert_ne!(ti.breakpoint_cursor(), Some((source, address)));
        assert!(
            ti.breakpoint_cursor().is_some(),
            "{:?} start {} raw {:02x} after {} source {} PC {:x} flags {:x}/{:x}",
            selection,
            address,
            ti.cpu.library_bytes()[address],
            ti.text,
            ti.cpu.program_source(),
            ti.cpu.pc,
            ti.cpu.fa,
            ti.cpu.fb
        );
    }
}
#[test]
fn survey_rom_can_break_and_resume_through_original_xeq() {
    let mut hp = HpHardware::default();
    hp.select_modules(HpModules {
        math_stat: false,
        surveying: true,
        financial: false,
    })
    .unwrap();
    let list = listing::hp_rom(&hp.cpu, 10);
    let i = list
        .lines
        .iter()
        .position(|l| l.text == "LBL \"TRAV\"")
        .unwrap();
    let address = list.lines[i + 1].address;
    hp.breakpoints.toggle(1, address);
    xeq_start(&mut hp, "TRAV");
    hp_settle(&mut hp);
    assert_eq!(hp.breakpoint_cursor(), Some((1, address)));
    hp.execution_command(Command::Step).unwrap();
    hp_settle(&mut hp);
    assert!(hp.breakpoint_cursor().is_some());
}

#[test]
fn hp_program_import_preserves_connected_modules() {
    use calculadoras_classicas::program_file::ProgramFile;
    let mut hp = HpHardware::default();
    let modules = HpModules {
        math_stat: true,
        surveying: true,
        financial: false,
    };
    hp.select_modules(modules).unwrap();
    ProgramFile::from_bytes(include_bytes!("../examples/programas/quadrado.hp41prog"))
        .unwrap()
        .apply_hp(&mut hp)
        .unwrap();
    assert_eq!(hp.cpu.modules, modules);
    assert_eq!(hp.cpu.rom_word(0x8000), 1);
    assert_eq!(hp.cpu.rom_word(0xa000), 3);
    assert!(listing::hp(&hp.cpu).lines.iter().any(|l| l.text == "×"));
}
#[test]
fn hp_mod_parser_rejects_truncation_and_unsupported_banks() {
    use calculadoras_classicas::modules::hp_pages;
    let mut image = include_bytes!("../assets/roms/hp41cv/mathstat.mod").to_vec();
    assert_eq!(hp_pages(&image).unwrap().len(), 2);
    assert!(hp_pages(&image[..image.len() - 1]).is_err());
    image[729 + 31] = 2;
    assert!(hp_pages(&image).is_err());
}

#[test]
fn financial_pac_loads_with_other_modules_and_breaks_before_money_step() {
    let mut hp = HpHardware::default();
    hp.select_modules(HpModules {
        math_stat: true,
        surveying: true,
        financial: true,
    })
    .unwrap();
    assert_eq!(hp.cpu.rom_word(0xc000), 4);
    let list = listing::hp_rom(&hp.cpu, 12);
    for name in ["MONEY", "IRR", "NPV", "AMORT", "BOND", "DAYS"] {
        assert!(
            list.lines
                .iter()
                .any(|l| l.text == format!("LBL \"{name}\"")),
            "{name}"
        );
    }
    let index = list
        .lines
        .iter()
        .position(|l| l.text == "LBL \"MONEY\"")
        .unwrap();
    let address = list.lines[index + 1].address;
    hp.breakpoints.toggle(1, address);
    xeq_start(&mut hp, "MONEY");
    hp_settle(&mut hp);
    assert_eq!(hp.breakpoint_cursor(), Some((1, address)));
    let before = serde_json::to_vec(&hp.cpu).unwrap();
    for _ in 0..50 {
        hp.tick(16);
    }
    assert_eq!(before, serde_json::to_vec(&hp.cpu).unwrap());
    hp.execution_command(Command::Step).unwrap();
    hp_settle(&mut hp);
    assert!(hp.breakpoint_cursor().is_some());
    assert_ne!(hp.breakpoint_cursor(), Some((1, address)));
    let bytes = serde_json::to_vec(&hp.cpu).unwrap();
    let restored = HpHardware::restore(&bytes).unwrap();
    assert!(restored.cpu.modules.financial);
    assert_eq!(restored.cpu.rom_word(0xc000), 4);
}

#[test]
fn financial_days_follows_manual_dates() {
    let mut hp = HpHardware::default();
    hp.select_modules(HpModules {
        financial: true,
        ..Default::default()
    })
    .unwrap();
    xeq_start(&mut hp, "DAYS");
    for _ in 0..100 {
        hp.tick(100);
    }
    assert_eq!(hp.cpu.text(), "CLR?");
    hp.cpu.tap(KEYS[38]);
    assert_eq!(hp.cpu.text(), "DATE1=?");
    let skin = skin::load().into_iter().next().unwrap();
    for value in ["5.011975", "11.121980"] {
        for c in value.chars() {
            let i = skin
                .keys
                .iter()
                .position(|k| k.action == c.to_string())
                .unwrap();
            hp.cpu.tap(KEYS[i]);
        }
        hp.cpu.tap(KEYS[38]);
        assert_eq!(
            hp.cpu.text(),
            if value == "5.011975" {
                "DATE2=?"
            } else {
                "365?"
            }
        );
    }
    hp.cpu.tap(KEYS[38]);
    assert_eq!(hp.cpu.text(), "DAYS=2022");
    assert_eq!(
        calculadoras_classicas::registers::hp_number(&hp.cpu.ram[3]),
        "2022"
    );
}

#[test]
fn ti_investment_compound_interest_follows_integrated_manual() {
    let mut ti = TiHardware::default();
    ti.select_library(TiLibrary::Investment).unwrap();
    // Pgm 04, E′, 2 A, 10 B, 1000 C, 0 D.
    for key in [
        21, 31, 92, 72, 21, 15, 83, 11, 82, 92, 12, 82, 92, 92, 92, 13, 92, 14,
    ] {
        ti.tap(key);
    }
    assert_eq!(ti.text.trim(), "1210.00");
}

#[test]
fn ti_library_diagnostics_follow_integrated_manual() {
    for (library, expected) in [
        (TiLibrary::Master, "1."),
        (TiLibrary::Statistics, "2."),
        (TiLibrary::Investment, "3."),
    ] {
        let mut ti = TiHardware::default();
        ti.select_library(library).unwrap();
        for key in [21, 31, 92, 82, 71, 95] {
            ti.tap(key);
        }
        assert_eq!(ti.text.trim(), expected);
    }
}
