use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=libmpv-2.dll");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let src = manifest_dir.join("libmpv-2.dll");
    if !src.exists() {
        return;
    }

    // OUT_DIR = <target_dir>/<profile>/build/<pkg>-<hash>/out
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let profile_dir = out_dir
        .ancestors()
        .nth(3)
        .expect("layout OUT_DIR tidak terduga");
    let dst = profile_dir.join("libmpv-2.dll");

    // Lewati bila DLL tujuan sudah sama (menghindari gagal saat DLL sedang dipakai).
    if let (Ok(src_meta), Ok(dst_meta)) = (fs::metadata(&src), fs::metadata(&dst))
        && src_meta.len() == dst_meta.len()
    {
        return;
    }

    if let Err(e) = fs::copy(&src, &dst) {
        panic!("gagal menyalin libmpv-2.dll ke {}: {e}", dst.display());
    }
}
