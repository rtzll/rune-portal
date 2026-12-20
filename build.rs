fn main() {
    for file in [
        "macos/desktop.m",
        "macos/live.m",
        "macos/setup.m",
        "macos/aim.m",
    ] {
        println!("cargo:rerun-if-changed={file}");
    }
    let mut native = cc::Build::new();
    if std::env::var("PROFILE").as_deref() == Ok("debug") {
        native.define("RP_CHECK", None);
    }
    native
        .files([
            "macos/desktop.m",
            "macos/live.m",
            "macos/setup.m",
            "macos/aim.m",
        ])
        .flag("-fobjc-arc")
        .flag("-mmacosx-version-min=14.0")
        .compile("desktop");
    for name in [
        "AppKit",
        "ApplicationServices",
        "ScreenCaptureKit",
        "CoreMedia",
        "CoreVideo",
    ] {
        println!("cargo:rustc-link-lib=framework={name}");
    }
}
