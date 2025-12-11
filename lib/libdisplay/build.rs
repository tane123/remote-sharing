use std::env;
use std::path::PathBuf;

fn main() {
    // Retrieve macOS SDK path
    let sdk_path = std::process::Command::new("xcrun")
        .arg("--show-sdk-path")
        .output()
        .expect("Failed to retrieve macOS SDK path")
        .stdout;

    let sdk_path = String::from_utf8(sdk_path).expect("Invalid SDK path").trim().to_string();

    // Add paths to Cocoa and CoreGraphics frameworks
    let framework_path = format!("{}/System/Library/Frameworks", sdk_path);

    println!("cargo:warning= {:?}", framework_path);
    // Generate bindings
    let bindings = bindgen::Builder::default()
        .header("./CGVirtualDisplayPrivate.h") // Your custom header file
        .clang_args(&[
            "-I", &framework_path,       // Add explicit framework include path
            "-isysroot", &sdk_path,     // Use the correct SDK root
            "-nostdinc",                // Disable default include paths
        ])
        .generate()
        .expect("Unable to generate bindings");

    // Write the bindings to the output directory
    let out_path = PathBuf::from(env::var("OUT_DIR").unwrap());
    bindings
        .write_to_file(out_path.join("bindings.rs"))
        .expect("Couldn't write bindings!");
}
