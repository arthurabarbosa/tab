use std::{env, path::PathBuf, process::Command};

fn main() {
    let cfg = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/app.slint", cfg).expect("erro na interface");

    // Ícone, versão e manifesto. O toolchain GNU usa o windres; sem ele o app compila sem ícone.
    println!("cargo:rerun-if-changed=ui/tab.rc");
    println!("cargo:rerun-if-changed=ui/tab.ico");
    println!("cargo:rerun-if-changed=ui/tab.manifest");
    let saida = PathBuf::from(env::var("OUT_DIR").unwrap()).join("tab-recursos.o");
    match Command::new("windres").current_dir("ui").args(["tab.rc", "-O", "coff", "-o"]).arg(&saida).status() {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", saida.display()),
        _ => println!("cargo:warning=windres não encontrado: o executável sai sem ícone"),
    }
}
