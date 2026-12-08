//! Build options and linking of the generic JVM bridge (ADR-0024, #459).
//!
//! `build --jvm-interop` lowers interop outside the host-class registry to the
//! JVM bridge. The bridge needs three things at link time:
//!
//! - the compiled `cljn.bridge.Invoke` class, built with the JDK's `javac` and
//!   embedded as a C array;
//! - [`clojure_codegen::JVM_BRIDGE_C`], appended to the runtime translation unit;
//! - the JDK's JNI headers and `-ldl`.
//!
//! The JDK is `$JAVA_HOME`, else the installation that owns `javac` on `PATH`.
//! `--jvm-classpath CP` records a classpath in the binary. Without
//! `--jvm-interop`, the runtime and the link are unchanged, so default builds
//! never contain the bridge and never need a JDK.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The JVM-bridge options of one `build`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct JvmOptions {
    /// `--jvm-interop`: lower unregistered interop to the bridge and link it.
    pub(crate) enabled: bool,
    /// `--jvm-classpath CP`: the classpath recorded in the binary.
    pub(crate) classpath: Option<String>,
}

/// The runtime source to compile and the extra C compiler arguments.
pub(crate) struct RuntimeLink {
    /// The complete C translation unit of the runtime.
    pub(crate) source: String,
    /// Include paths and libraries the bridge needs; empty without it.
    pub(crate) cc_args: Vec<String>,
}

/// Splits the JVM-bridge flags out of `build` arguments `args`, returning the
/// remaining arguments in order and the parsed options.
///
/// # Errors
///
/// A Portuguese message for `--jvm-classpath` without a value or without
/// `--jvm-interop`.
pub(crate) fn take_options(args: &[String]) -> Result<(Vec<String>, JvmOptions), String> {
    let mut rest = Vec::new();
    let mut options = JvmOptions::default();
    let mut items = args.iter();
    while let Some(arg) = items.next() {
        match arg.as_str() {
            "--jvm-interop" => options.enabled = true,
            "--jvm-classpath" => {
                let value = items.next().ok_or("--jvm-classpath requer um classpath")?;
                options.classpath = Some(value.clone());
            }
            _ => rest.push(arg.clone()),
        }
    }
    if options.classpath.is_some() && !options.enabled {
        return Err("--jvm-classpath requer --jvm-interop".to_string());
    }
    Ok((rest, options))
}

/// The runtime for this build: [`clojure_codegen::RUNTIME_C`], plus the bridge
/// when `options.enabled`. `scratch` is a temporary directory for `javac`.
///
/// # Errors
///
/// A Portuguese message when the JDK or `javac` is unavailable or fails.
pub(crate) fn runtime(options: &JvmOptions, scratch: &Path) -> Result<RuntimeLink, String> {
    let mut link = RuntimeLink {
        source: clojure_codegen::RUNTIME_C.to_string(),
        cc_args: Vec::new(),
    };
    if !options.enabled {
        return Ok(link);
    }
    let jdk = jdk_home()?;
    let class = compile_invoke(&jdk, scratch)?;
    link.source
        .push_str(&bridge_prelude(&class, options.classpath.as_deref()));
    link.source.push_str(clojure_codegen::JVM_BRIDGE_C);
    let include = jdk.join("include");
    link.cc_args = vec![
        format!("-I{}", include.display()),
        format!("-I{}", include.join("linux").display()),
        "-ldl".to_string(),
    ];
    Ok(link)
}

/// `$JAVA_HOME`, else the parent of the `bin` directory holding `javac`.
fn jdk_home() -> Result<PathBuf, String> {
    if let Some(home) = std::env::var_os("JAVA_HOME").filter(|h| !h.is_empty()) {
        return Ok(PathBuf::from(home));
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .map(|dir| dir.join("javac"))
        .find(|javac| javac.is_file())
        .and_then(|javac| javac.canonicalize().ok())
        .and_then(|javac| Some(javac.parent()?.parent()?.to_path_buf()))
        .ok_or_else(|| "interop JVM: JDK não encontrado (defina JAVA_HOME)".to_string())
}

/// The bytes of `cljn/bridge/Invoke.class`, compiled with the JDK in `jdk`
/// inside the scratch directory `dir`, which is removed afterwards.
fn compile_invoke(jdk: &Path, dir: &Path) -> Result<Vec<u8>, String> {
    let fail = |e: std::io::Error| format!("interop JVM: {e}");
    std::fs::create_dir_all(dir).map_err(fail)?;
    let source = dir.join("Invoke.java");
    std::fs::write(&source, clojure_codegen::JVM_BRIDGE_JAVA).map_err(fail)?;
    let status = Command::new(jdk.join("bin").join("javac"))
        .args(["--release", "11", "-d"])
        .arg(dir)
        .arg(&source)
        .status()
        .map_err(fail)?;
    let class = std::fs::read(dir.join("cljn/bridge/Invoke.class"));
    let _ = std::fs::remove_dir_all(dir);
    if !status.success() {
        return Err(format!("interop JVM: javac falhou com status {status}"));
    }
    class.map_err(fail)
}

/// The C definitions the bridge fragment expects before it: the class bytes
/// (`cljn_bridge_class`, `cljn_bridge_class_len`) and the recorded classpath
/// (`cljn_jvm_classpath`, empty when none).
fn bridge_prelude(class: &[u8], classpath: Option<&str>) -> String {
    let items: Vec<String> = class.iter().map(|b| b.to_string()).collect();
    format!(
        "\nstatic const unsigned char cljn_bridge_class[] = {{{}}};\n\
         static const int cljn_bridge_class_len = {};\n\
         static const char cljn_jvm_classpath[] = \"{}\";\n",
        items.join(","),
        class.len(),
        c_string_body(classpath.unwrap_or(""))
    )
}

/// `text` escaped for a C string literal: backslash, quote and every byte
/// outside printable ASCII as an octal escape.
fn c_string_body(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'\\' => "\\\\".to_string(),
            b'"' => "\\\"".to_string(),
            0x20..=0x7e => (b as char).to_string(),
            _ => format!("\\{b:03o}"),
        })
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/jvm_link/mod.rs"]
mod tests;
