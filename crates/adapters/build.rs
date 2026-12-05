use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo::rustc-check-cfg=cfg(has_camera_ml)");
    println!("cargo:rerun-if-changed=csrc/camera_ml.cpp");

    let cflags_out = Command::new("pkg-config")
        .args(["--cflags", "opencv5"])
        .output();
    let Ok(cflags_out) = cflags_out else {
        return;
    };
    if !cflags_out.status.success() {
        return;
    }

    let cflags: Vec<String> = String::from_utf8_lossy(&cflags_out.stdout)
        .split_whitespace()
        .map(String::from)
        .collect();
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let obj = out_dir.join("camera_ml.o");
    let lib = out_dir.join("libbp_camera_ml.a");

    let mut compile = Command::new("g++");
    compile
        .args(["-std=c++17", "-O2", "-fPIC", "-Wall", "-Wextra", "-c", "csrc/camera_ml.cpp", "-o"])
        .arg(&obj)
        .args(&cflags);
    let status = compile.status().expect("failed to invoke g++");
    if !status.success() {
        panic!("g++ failed compiling csrc/camera_ml.cpp");
    }

    let ar_status = Command::new("ar")
        .arg("crus")
        .arg(&lib)
        .arg(&obj)
        .status()
        .expect("failed to invoke ar");
    if !ar_status.success() {
        panic!("ar failed building libbp_camera_ml.a");
    }

    println!("cargo:rustc-cfg=has_camera_ml");
    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=bp_camera_ml");
    for lib_name in [
        "opencv_ximgproc",
        "opencv_objdetect",
        "opencv_dnn",
        "opencv_geometry",
        "opencv_imgproc",
        "opencv_core",
        "stdc++",
        "dl",
    ] {
        println!("cargo:rustc-link-lib={lib_name}");
    }
}
