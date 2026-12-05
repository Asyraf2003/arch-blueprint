use std::env;
use std::fs;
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
    let so_path = out_dir.join("libbp_camera_ml.so");

    // Compile as a standalone on-demand shared library so core CLI commands and
    // resident daemons never load OpenCV/OpenGL/LAPACK via DT_NEEDED.
    let mut compile = Command::new("g++");
    compile
        .args([
            "-std=c++17",
            "-O2",
            "-fPIC",
            "-shared",
            "-Wall",
            "-Wextra",
            "csrc/camera_ml.cpp",
            "-o",
        ])
        .arg(&so_path)
        .args(&cflags);
    if PathBuf::from("/usr/include/onnxruntime/onnxruntime_c_api.h").is_file() {
        compile.arg("-I/usr/include/onnxruntime");
    }
    compile.args([
        "-lopencv_ximgproc",
        "-lopencv_objdetect",
        "-lopencv_dnn",
        "-lopencv_geometry",
        "-lopencv_imgcodecs",
        "-lopencv_imgproc",
        "-lopencv_core",
        "-ldl",
    ]);
    let status = compile.status().expect("failed to invoke g++");
    if !status.success() {
        panic!("g++ failed compiling csrc/camera_ml.cpp into libbp_camera_ml.so");
    }

    // Also mirror next to the target/{debug,release} binary if discoverable.
    if let Some(profile_dir) = out_dir.ancestors().nth(3) {
        let _ = fs::copy(&so_path, profile_dir.join("libbp_camera_ml.so"));
    }

    println!("cargo:rustc-cfg=has_camera_ml");
    println!("cargo:rustc-env=BP_CAMERA_ML_BUILD_PATH={}", so_path.display());
}
