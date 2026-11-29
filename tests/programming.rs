use calculadoras_classicas::{hp41::Hp41, ti_hardware::TiHardware};
fn hp_keys(keys: &[&str]) -> Hp41 {
    let mut hp = Hp41::default();
    for key in keys {
        hp.key(key);
        assert!(hp.error.is_empty(), "{key}: {}", hp.error);
    }
    hp
}

#[test]
fn hp_alpha_literal_is_one_program_step() {
    let mut hp = hp_keys(&[
        "RECORD", "ALPHA", "ALPHA:H", "ALPHA:I", "ALPHA", "AVIEW", "RTN", "RECORD", "GTO", ".",
        "0", "0", "0", "RUN",
    ]);
    assert_eq!(hp.state.program.len(), 3);
    hp.tick(16);
    assert_eq!(hp.state.alpha_reg, "HI");
    assert!(hp.running);
    hp.tick(1000);
    assert!(!hp.running);
    assert!(hp.error.is_empty());
}
#[test]
fn hp_conditional_skips_next_instruction() {
    for value in ["3", "-3"] {
        let mut hp = hp_keys(&[
            "RECORD", "LBL", "0", "0", "X>0?", "CHS", "RTN", "RECORD", "GTO", ".", "0", "0", "0",
        ]);
        for ch in value.trim_start_matches('-').chars() {
            hp.key(&ch.to_string());
        }
        if value.starts_with('-') {
            hp.key("CHS");
        }
        hp.key("RUN");
        hp.tick(16);
        assert_eq!(hp.state.stack.x.to_f64(), Some(-3.));
        assert!(hp.error.is_empty());
    }
}
#[test]
fn hp_dse_loop_and_flag_test() {
    let mut hp = hp_keys(&[
        "3", "STO", "0", "0", "RECORD", "LBL", "0", "0", "DSE", "0", "0", "GTO", "0", "0", "RTN",
        "RECORD", "GTO", ".", "0", "0", "0", "RUN",
    ]);
    hp.tick(16);
    assert!(!hp.running);
    assert_eq!(hp.state.regs[0].as_numeric().unwrap().to_f64(), Some(0.));
    let mut hp = hp_keys(&[
        "SF", "0", "0", "RECORD", "FS?", "0", "0", "CHS", "RTN", "RECORD", "2", "RUN",
    ]);
    hp.tick(16);
    assert_eq!(hp.state.stack.x.to_f64(), Some(-2.));
}
#[test]
fn hp_errors_and_recovery_match_the_display() {
    let mut hp = hp_keys(&["0", "ENTER"]);
    hp.key("/");
    assert_eq!(hp.display(), "DATA ERROR");
    hp.key("BACK");
    assert!(hp.error.is_empty());
}
#[test]
fn hp_asn_user_key_calls_a_standard_function() {
    let hp = hp_keys(&[
        "ASN", "ALPHA", "ALPHA:S", "ALPHA:Q", "ALPHA:R", "ALPHA:T", "ALPHA", "SIGMA+", "USER", "9",
        "SIGMA+",
    ]);
    assert!(hp.error.is_empty());
    assert_eq!(hp.state.stack.x.to_f64(), Some(3.));
}
#[test]
fn ti_labels_are_entered_through_2nd_sbr() {
    let mut ti = TiHardware::default();
    for key in [31, 21, 71, 11, 33, 91, 31, 83, 11] {
        ti.tap(key);
    }
    for _ in 0..300 {
        ti.tick(16);
    }
    assert_eq!(ti.text.trim().trim_end_matches('.'), "4");
}
#[test]
fn ti_queued_keyboard_input_is_not_lost() {
    let mut ti = TiHardware::default();
    for key in [83, 85, 84, 65, 72, 95] {
        ti.key(key);
    }
    for _ in 0..600 {
        ti.tick(16);
    }
    assert_eq!(ti.text.trim().trim_end_matches('.'), "14");
}
#[test]
fn ti_second_inverse_trigonometry_uses_rom() {
    let mut ti = TiHardware::default();
    for key in [93, 73, 22, 21, 33] {
        ti.tap(key);
    }
    assert!((ti.text.trim().parse::<f64>().unwrap() - 30.).abs() < 1e-8);
}
