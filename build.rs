use std::{env, io::Write, path::PathBuf, process::{Command, Stdio}};

fn main() {
    let cfg = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/app.slint", cfg).expect("erro na interface");

    // Ícone, versão e manifesto. O toolchain GNU usa o windres; sem ele o app compila sem ícone.
    println!("cargo:rerun-if-changed=ui/tab.rc");
    println!("cargo:rerun-if-changed=ui/tab.ico");
    println!("cargo:rerun-if-changed=ui/tab.manifest");
    let saida = PathBuf::from(env::var("OUT_DIR").unwrap()).join("tab-recursos.o");
    // O número da versão só existe no Cargo.toml. O texto vai pela entrada padrão do windres.
    let v = env::var("CARGO_PKG_VERSION").unwrap();
    let rc = std::fs::read_to_string("ui/tab.rc").unwrap().replace("VERSAO_N", &format!("{},0", v.replace('.', ","))).replace("\"VERSAO\"", &format!("\"{v}\""));
    let rodar = || {
        let mut p = Command::new("windres").current_dir("ui").args(["-O", "coff", "-o"]).arg(&saida).stdin(Stdio::piped()).spawn()?;
        p.stdin.take().unwrap().write_all(rc.as_bytes())?;
        p.wait()
    };
    match rodar() {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", saida.display()),
        _ => println!("cargo:warning=windres não encontrado: o executável sai sem ícone"),
    }
}
