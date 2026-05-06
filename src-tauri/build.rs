use std::env;
use std::path::Path;
use std::process::Command;

fn main() {
    let target_triple = env::var("TARGET").expect("TARGET must be set");
    let binary_name = if cfg!(windows) {
        format!("whisper-cpp-{}.exe", target_triple)
    } else {
        format!("whisper-cpp-{}", target_triple)
    };
    let binary_path = Path::new("binaries").join(&binary_name);

    if !binary_path.exists() {
        println!("cargo:warning=Building whisper.cpp sidecar...");

        let whisper_dir = Path::new("..").join("whisper.cpp");

        if !whisper_dir.exists() {
            let status = Command::new("git")
                .args(["clone", "--depth", "1", "https://github.com/ggml-org/whisper.cpp.git"])
                .arg(&whisper_dir)
                .status()
                .expect("Failed to clone whisper.cpp");
            assert!(status.success(), "git clone failed");
        }

        let status = Command::new("cmake")
            .args(["-B", "build", "-S", "."])
            .current_dir(&whisper_dir)
            .status()
            .expect("Failed to run cmake configure");
        assert!(status.success(), "cmake configure failed");

        let status = Command::new("cmake")
            .args(["--build", "build", "--config", "Release", "-j"])
            .current_dir(&whisper_dir)
            .status()
            .expect("Failed to build whisper.cpp");
        assert!(status.success(), "cmake build failed");

        std::fs::create_dir_all("binaries").expect("Failed to create binaries directory");

        let built_binary = if cfg!(windows) {
            whisper_dir.join("build").join("bin").join("Release").join("whisper-cli.exe")
        } else {
            whisper_dir.join("build").join("bin").join("whisper-cli")
        };

        let built_binary = if built_binary.exists() {
            built_binary
        } else {
            let fallback = if cfg!(windows) {
                whisper_dir.join("build").join("bin").join("Release").join("main.exe")
            } else {
                whisper_dir.join("build").join("bin").join("main")
            };
            assert!(fallback.exists(), "whisper.cpp built binary not found");
            fallback
        };

        std::fs::copy(&built_binary, &binary_path)
            .expect("Failed to copy whisper.cpp binary to sidecar path");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&binary_path, std::fs::Permissions::from_mode(0o755))
                .expect("Failed to set executable permissions");
        }

        println!("cargo:warning=whisper-cpp sidecar built successfully at {:?}", binary_path);
    } else {
        println!("cargo:warning=whisper-cpp sidecar already exists, skipping build");
    }

    tauri_build::build();
}
