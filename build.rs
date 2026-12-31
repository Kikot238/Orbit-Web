use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // A 64px BGRA icon with a transparent mask, supersampled at 4x.
    let mut ico = vec![0, 0, 1, 0, 1, 0, 64, 64, 0, 0, 1, 0, 32, 0];
    for value in [
        40u32 + 64 * 64 * 4 + 512,
        22,
        40,
        64,
        128,
        0x00200001,
        0,
        0,
        0,
        0,
        0,
        0,
    ] {
        ico.extend(value.to_le_bytes());
    }
    for j in 0..64 {
        for i in 0..64 {
            let mut rgba = [0u32; 4];
            for sy in 0..4 {
                for sx in 0..4 {
                    let x = (i * 4 + sx) as f64 - 127.5;
                    let y = (j * 4 + sy) as f64 - 127.5;
                    let u = 0.866 * x + 0.5 * y;
                    let v = -0.5 * x + 0.866 * y;
                    let d = (u / 130.).powi(2) + (v / 44.).powi(2);
                    let color = if (0.61..1.).contains(&d) && (v < 0. || x * x + y * y > 85. * 85.)
                    {
                        [255, 171, 44]
                    } else if x * x + y * y < 85. * 85. {
                        [234, (97. + 0.42 * y) as u32, 41]
                    } else {
                        continue;
                    };
                    for k in 0..3 {
                        rgba[k] += color[k];
                    }
                    rgba[3] += 1;
                }
            }
            for val in &rgba[..3] {
                ico.push((val / rgba[3].max(1)) as u8);
            }
            ico.push((rgba[3] * 255 / 16) as u8);
        }
    }
    ico.extend([0; 512]);
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("orbit.ico");
    fs::write(&path, ico).unwrap();
    winresource::WindowsResource::new()
        .set("ProductName", "Orbit")
        .set("FileDescription", "Orbit Browser")
        .set_icon(path.to_str().unwrap())
        .compile()
        .unwrap();
}
