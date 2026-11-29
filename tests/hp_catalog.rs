use calculadoras_classicas::hp41::{Hp41, FUNCTIONS};
#[test]
fn every_catalog_name_resolves_from_original_xeq_alpha_prompt() {
    for name in FUNCTIONS {
        let mut hp = Hp41::default();
        hp.key("XEQ");
        hp.key("ALPHA");
        for c in name.chars() {
            hp.key(&format!("ALPHA:{c}"));
        }
        hp.key("ALPHA");
        assert_ne!(hp.error, "NONEXISTENT", "{name}");
    }
}
#[test]
fn cv_starts_with_273_data_registers_and_46_free_registers() {
    let mut hp = Hp41::default();
    assert_eq!(hp.state.regs.len(), 273);
    hp.key("RECORD");
    assert_eq!(hp.display(), "00 REG 46");
}
#[test]
fn asto_arcl_round_trip_through_original_keys() {
    let mut hp = Hp41::default();
    for key in [
        "ALPHA", "ALPHA:H", "ALPHA:I", "ALPHA", "ASTO", "0", "1", "CLA", "ARCL", "0", "1",
    ] {
        hp.key(key);
        assert!(hp.error.is_empty(), "{}", hp.error);
    }
    assert_eq!(hp.state.alpha_reg, "HI");
}
#[test]
fn named_register_arithmetic_uses_the_same_prompt() {
    let mut hp = Hp41::default();
    for key in ["5", "STO", "0", "1", "2", "ST+", "0", "1", "RCL", "0", "1"] {
        hp.key(key);
        assert!(hp.error.is_empty(), "{}", hp.error);
    }
    assert_eq!(hp.state.stack.x.to_f64(), Some(7.));
}
