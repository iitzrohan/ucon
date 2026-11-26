fn main() {
    #[cfg(target_os = "macos")]
    {
        println!("cargo:rerun-if-changed=src/firmware/macos_uboot.m");
        println!("cargo:rerun-if-changed=src/transport/macos_iohid.m");

        cc::Build::new()
            .file("src/firmware/macos_uboot.m")
            .file("src/transport/macos_iohid.m")
            .flag("-fobjc-arc")
            .compile("ucon_macos_native");

        println!("cargo:rustc-link-lib=framework=IOUSBHost");
        println!("cargo:rustc-link-lib=framework=Foundation");
        println!("cargo:rustc-link-lib=framework=IOKit");
        println!("cargo:rustc-link-lib=framework=CoreFoundation");
    }

    #[cfg(target_os = "windows")]
    {
        println!("cargo:rustc-link-lib=hid");
        println!("cargo:rustc-link-lib=setupapi");
    }
}
