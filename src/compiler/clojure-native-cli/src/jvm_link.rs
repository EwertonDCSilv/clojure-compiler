//! Linking of the generic JVM bridge (ADR-0024 amendment, spike #437).
//!
//! **Spike code.** When `CLJN_JVM_INTEROP` is set, the build compiles
//! `cljn.bridge.Invoke` with the JDK's `javac`, embeds its class bytes as a C
//! array, appends [`clojure_codegen::JVM_BRIDGE_C`] to the runtime, and adds the
//! JDK's JNI headers and `-ldl` to the link. The JDK is `$JAVA_HOME`, else the
//! installation that owns `javac` on `PATH`. Without the variable the runtime and
//! link are unchanged, so programs without interop never contain the bridge.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The runtime source to compile and the extra C compiler arguments.
pub(crate) struct RuntimeLink {
    /// The complete C translation unit of the runtime.
    pub(crate) source: String,
    /// Include paths and libraries the bridge needs; empty without it.
    pub(crate) cc_args: Vec<String>,
}

/// The runtime for this build, with the bridge when `CLJN_JVM_INTEROP` is set.
///
/// # Errors
///
/// A Portuguese message when the JDK or `javac` is unavailable or fails.
pub(crate) fn runtime(tmp: &Path, out_name: &str) -> Result<RuntimeLink, String> {
    let mut link = RuntimeLink {
        source: clojure_codegen::RUNTIME_C.to_string(),
        cc_args: Vec::new(),
    };
    if std::env::var_os("CLJN_JVM_INTEROP").is_none() {
        return Ok(link);
    }
    let jdk = jdk_home()?;
    let class = compile_invoke(&jdk, &tmp.join(format!("{out_name}.cljn_jvm")))?;
    link.source.push_str(&c_array(&class));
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

/// The C definitions of `cljn_bridge_class` and `cljn_bridge_class_len`.
fn c_array(bytes: &[u8]) -> String {
    let items: Vec<String> = bytes.iter().map(|b| b.to_string()).collect();
    format!(
        "\nstatic const unsigned char cljn_bridge_class[] = {{{}}};\nstatic const int cljn_bridge_class_len = {};\n",
        items.join(","),
        bytes.len()
    )
}

#[cfg(test)]
#[path = "../tests/unit/jvm_link/mod.rs"]
mod tests;
