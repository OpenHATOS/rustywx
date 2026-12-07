//! Palette LUT check: verify `scope::colorize_value_field` maps every 0..255
//! R-gradient byte to the exact `colors::dbz_lut()` entry without gamma or
//! alpha corruption.
//!
//! Usage: cargo run -p rustywx --example gpu_palette_check

use rustywx::colors;
use rustywx::scope;

fn main() {
    let lut = colors::dbz_lut();
    let mut grad = [0u8; 256 * 4];
    for i in 0..256 {
        grad[i * 4] = i as u8;
        grad[i * 4 + 3] = 255;
    }
    let out = scope::colorize_value_field(&grad, &lut);
    assert_eq!(out.as_slice(), &lut[..]);
    println!("PASS: 256 palette LUT entries matched exactly.");
}
