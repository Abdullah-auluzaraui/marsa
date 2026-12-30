//! What Marsa sees: `cargo run -p smooth-gear --example list`. With a mouse on its cable it also waits for it to come off.
fn main() {
    let all = smooth_gear::read(&[]);
    println!("{all:#?}");
    if let Some(now) = smooth_gear::unplugged(&all, 290_000) {
        println!("{now:#?}");
    }
}
