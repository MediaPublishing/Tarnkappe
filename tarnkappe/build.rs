fn main() {
    println!("cargo:rerun-if-changed=src/pdf_native.m");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        cc::Build::new().file("src/pdf_native.m").flag("-fobjc-arc").compile("tk_pdf");
        for framework in ["Foundation", "PDFKit", "CoreGraphics"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
}
