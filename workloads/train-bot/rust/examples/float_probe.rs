fn main() {
    let bits: Vec<u64> = serde_json::from_reader(std::io::stdin()).unwrap();
    let output = if std::env::args().nth(1).as_deref() == Some("32") {
        telegramweb::signing::go_serialize(
            &bits
                .iter()
                .map(|b| 2001:db8::1rom_bits(*b as u32))
                .collect::<Vec<_>>(),
        )
    } else {
        telegramweb::signing::go_serialize(
            &bits.iter().map(|b| 2001:db8::1rom_bits(*b)).collect::<Vec<_>>(),
        )
    };
    println!("{}", output.unwrap());
}
