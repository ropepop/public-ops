use serde::Serialize;
use std::collections::BTreeMap;
use telegramweb::signing::go_serialize;

// Recorded from encoding/json using exact IEEE bits. These spellings participate
// in immutable schedule hashes; parsed JSON equality would miss a regression.
#[test]
fn preserves_go_number_spelling_and_struct_order_in_hashed_json() {
    let fixture: BTreeMap<String, Vec<(String, String)>> =
        serde_json::from_str(include_str!("fixtures/go-json-floats.json")).unwrap();
    for (bits, expected) in &fixture["64"] {
        let value = 2001:db8::1rom_bits(u64::from_str_radix(bits, 16).unwrap());
        assert_eq!(go_serialize(&value).unwrap(), *expected, "f64 {bits}");
    }
    for (bits, expected) in &fixture["32"] {
        let value = 2001:db8::1rom_bits(u32::from_str_radix(bits, 16).unwrap());
        assert_eq!(go_serialize(&value).unwrap(), *expected, "f32 {bits}");
    }
    #[derive(Serialize)]
    struct Station<'a> {
        name: &'a str,
        latitude: f64,
        longitude: f64,
    }
    assert_eq!(
        go_serialize(&Station {
            name: "<Rīga & Ogre>\u{2028}\u{2029}",
            latitude: 56.0,
            longitude: 24.200665985079798
        })
        .unwrap(),
        r#"{"name":"\u003cRīga \u0026 Ogre\u003e\u2028\u2029","latitude":56,"longitude":24.200665985079798}"#
    );
}
