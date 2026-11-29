use calculadoras_classicas::{hp41::Hp41, ti_hardware::TiHardware};
use serde::Deserialize;

#[derive(Deserialize)]
struct HpVector {
    name: String,
    keys: Vec<String>,
    x: f64,
    #[serde(default)]
    tolerance: f64,
}
#[derive(Deserialize)]
struct TiVector {
    name: String,
    keys: Vec<u8>,
    x: f64,
    #[serde(default)]
    tolerance: f64,
}

fn hp_keys(keys: &[&str]) -> Hp41 {
    let mut hp = Hp41::default();
    for key in keys {
        hp.key(key);
        assert!(hp.error.is_empty(), "{key}: {}", hp.error);
    }
    hp
}

#[test]
fn hp_manual_key_vectors() {
    let cases: Vec<HpVector> = serde_json::from_str(include_str!("vectors/hp41.json")).unwrap();
    for case in cases {
        let mut hp = Hp41::default();
        for key in &case.keys {
            hp.key(key);
            assert!(hp.error.is_empty(), "{} / {key}: {}", case.name, hp.error);
        }
        let x = hp.state.stack.x.to_f64().unwrap();
        assert!(
            (x - case.x).abs() <= case.tolerance.max(1e-10),
            "{}: {x} vs {}",
            case.name,
            case.x
        );
    }
}

#[test]
fn ti_rom_key_vectors() {
    let cases: Vec<TiVector> = serde_json::from_str(include_str!("vectors/ti59.json")).unwrap();
    for case in cases {
        let mut ti = TiHardware::default();
        for key in case.keys {
            ti.tap(key);
        }
        let text = ti.text.replace(' ', "");
        let x = text
            .parse::<f64>()
            .unwrap_or_else(|_| panic!("{}: visor {:?}", case.name, ti.text));
        assert!(
            (x - case.x).abs() <= case.tolerance.max(1e-8),
            "{}: {x} vs {} ({:?})",
            case.name,
            case.x,
            ti.text
        );
    }
}

#[test]
fn hp_program_entered_with_original_keys() {
    let mut hp = hp_keys(&[
        "RECORD", "LBL", "0", "0", "ENTER", "*", "RTN", "RECORD", "GTO", ".", "0", "0", "0", "3",
        "RUN",
    ]);
    for _ in 0..50 {
        hp.tick(16);
        if !hp.running {
            break;
        }
    }
    assert!(hp.error.is_empty(), "{}", hp.error);
    assert_eq!(hp.state.stack.x.to_f64(), Some(9.));
    assert_eq!(hp.state.program.len(), 4);
}
#[test]
fn hp_alpha_named_program_and_subroutine() {
    let mut hp = hp_keys(&[
        "RECORD", "LBL", "ALPHA", "ALPHA:S", "ALPHA:Q", "ALPHA", "ENTER", "*", "RTN", "RECORD",
        "4", "XEQ", "ALPHA", "ALPHA:S", "ALPHA:Q", "ALPHA",
    ]);
    for _ in 0..50 {
        hp.tick(16);
        if !hp.running {
            break;
        }
    }
    assert!(hp.error.is_empty(), "{}", hp.error);
    assert_eq!(hp.state.stack.x.to_f64(), Some(16.));
}
#[test]
fn hp_step_backward_delete_and_insert() {
    let mut hp = hp_keys(&["RECORD", "1", "ENTER", "2", "+", "SST", "BST", "BACK"]);
    assert!(hp.state.prgm_mode);
    assert_eq!(hp.state.program.len(), 3);
    hp.key("*");
    assert!(hp.error.is_empty());
}
#[test]
fn hp_stat_registers_match_the_machine() {
    let hp = hp_keys(&["2", "ENTER", "1", "SIGMA+", "4", "ENTER", "3", "SIGMA+"]);
    for (n, x) in [
        (11, 4.),
        (12, 10.),
        (13, 6.),
        (14, 20.),
        (15, 14.),
        (16, 2.),
    ] {
        assert_eq!(
            hp.state.regs[n].as_numeric().unwrap().to_f64(),
            Some(x),
            "R{n}"
        );
    }
}
#[test]
fn hp_cv_memory_above_255_and_program_survives_save() {
    let mut hp = hp_keys(&[
        "SIZE", "3", "1", "0", "3", "0", "0", "STO", "0", "0", "7", "STO", "SHIFT", "0", "0",
        "CLX", "RCL", "SHIFT", "0", "0",
    ]);
    assert_eq!(hp.state.stack.x.to_f64(), Some(7.));
    let saved = serde_json::to_string(&hp).unwrap();
    hp = serde_json::from_str(&saved).unwrap();
    assert_eq!(hp.state.regs.len(), 310);
    assert_eq!(hp.state.stack.x.to_f64(), Some(7.));
}
#[test]
fn hp_repeating_program_can_be_stopped() {
    let mut hp = hp_keys(&[
        "RECORD", "LBL", "0", "0", "GTO", "0", "0", "RECORD", "GTO", ".", "0", "0", "0", "RUN",
    ]);
    hp.tick(16);
    assert!(hp.running);
    hp.key("RUN");
    assert!(!hp.running);
    assert!(hp.error.is_empty());
}
#[test]
fn ti_lrn_records_native_keycodes_and_runs() {
    let mut ti = TiHardware::default();
    for key in [31, 33, 91, 31] {
        ti.tap(key);
    }
    assert_eq!(ti.program_step(0), 33);
    assert_eq!(ti.program_step(1), 91);
    for key in [81, 83, 91] {
        ti.tap(key);
    }
    for _ in 0..300 {
        ti.tick(16);
    }
    assert_eq!(ti.text.trim().trim_end_matches('.'), "4");
}
#[test]
fn ti_default_memory_partition_is_480_steps() {
    let ti = TiHardware::default();
    assert_eq!(ti.partition(), 480);
}
#[test]
fn ti_power_off_loses_ram_as_the_original() {
    let mut ti = TiHardware::default();
    for key in [84, 42, 92, 82] {
        ti.tap(key);
    }
    assert_eq!(ti.register(1), 3.);
    ti.toggle_power();
    ti.toggle_power();
    assert_eq!(ti.register(1), 0.);
}
