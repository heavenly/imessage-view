fn main() {
    println!("cargo:rerun-if-changed=src/web/thumbnail.m");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }

    cc::Build::new()
        .file("src/web/thumbnail.m")
        .flag("-fobjc-arc")
        .flag("-fblocks")
        .compile("thumbnail");

    println!("cargo:rustc-link-lib=objc");
    for framework in [
        "Foundation",
        "CoreGraphics",
        "CoreMedia",
        "ImageIO",
        "AVFoundation",
    ] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
}
