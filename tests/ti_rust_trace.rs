use calculadoras_classicas::ti_hardware::TiHardware;
#[test]
fn rust_matches_cpp_cpu_and_ram_trace() {
    let frames: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/ti59-cpp-trace.json")).unwrap();
    let mut ti = TiHardware::default();
    for (index, frame) in frames.as_array().unwrap().iter().enumerate() {
        let event = &frame["event"];
        if let Some(n) = event["steps"].as_u64() {
            ti.cpu.steps(n as u32);
        }
        if let Some(k) = event["key"].as_array() {
            ti.cpu
                .key(k[0].as_u64().unwrap() as u8, k[1].as_u64() == Some(1));
        }
        if let Some(on) = event["printer"].as_bool() {
            ti.set_printer(on);
        }
        if let Some(k) = event["tap"].as_array() {
            let code = k[0].as_u64().unwrap() as u8;
            ti.cpu.key(code, true);
            ti.cpu.steps(k[1].as_u64().unwrap() as u32);
            ti.cpu.key(code, false);
            ti.cpu.steps(k[2].as_u64().unwrap() as u32);
        }
        let raw = ti.cpu.reference_state();
        let expected: Vec<u16> = serde_json::from_value(frame["control"].clone()).unwrap();
        assert_eq!(
            &raw[..15],
            expected,
            "control at checkpoint {index}, {event}"
        );
        let hash = raw
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .fold(0xcbf29ce484222325u64, |h, b| {
                (h ^ b as u64).wrapping_mul(0x100000001b3)
            });
        assert_eq!(
            hash,
            frame["hash"].as_u64().unwrap(),
            "registers/SCOM/RAM at checkpoint {index}, {event}"
        );
    }
}
