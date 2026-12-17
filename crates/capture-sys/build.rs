//! Compila `native/` (captura, encoder, áudio) com RNNoise e Opus, tudo estático.

use std::{
    fs,
    path::{Path, PathBuf},
};

fn main() {
    let native = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../native");
    let vendor = native.join("vendor");
    let (rnnoise, opus, nvenc) = (vendor.join("rnnoise"), vendor.join("opus"), vendor.join("nvenc"));
    for dir in [&rnnoise, &opus] {
        // Versão fixada no script: trocar de versão regrava o arquivo e recompila.
        let version = dir.join(".version");
        println!("cargo:rerun-if-changed={}", version.display());
        assert!(version.exists(), "falta {}: rode `sh scripts/fetch-vendor.sh`", dir.display());
    }
    println!("cargo:rerun-if-changed={}", native.join("src").display());
    println!("cargo:rerun-if-changed={}", nvenc.display());

    let mut sources = with_extension(&native.join("src"), "cpp");
    sources.push(nvenc.join("NvEncoder.cpp"));
    sources.push(nvenc.join("NvEncoderD3D11.cpp"));
    cpp()
        .files(sources)
        .include(native.join("src"))
        .include(&nvenc)
        .include(nvenc.join("Interface"))
        .include(rnnoise.join("include"))
        .include(opus.join("include"))
        .compile("ocs_capture");

    // Como no ocs-screen: caminho SSE ligado em compilação e SSE4.1 conferido em execução.
    c().define("OPUS_X86_MAY_HAVE_SSE", None)
        .define("OPUS_X86_MAY_HAVE_SSE2", None)
        .include(rnnoise.join("include"))
        .include(rnnoise.join("src"))
        .files(with_extension(&rnnoise.join("src"), "c"))
        .compile("ocs_rnnoise");

    // Todo x64 tem SSE2, então "PRESUME" dispensa a detecção em execução.
    c().define("OPUS_BUILD", None)
        .define("USE_ALLOCA", None)
        .define("OPUS_X86_MAY_HAVE_SSE", None)
        .define("OPUS_X86_PRESUME_SSE", None)
        .define("OPUS_X86_MAY_HAVE_SSE2", None)
        .define("OPUS_X86_PRESUME_SSE2", None)
        .define("PACKAGE_VERSION", "\"1.5.2\"")
        .include(&opus)
        .include(opus.join("include"))
        .include(opus.join("celt"))
        .include(opus.join("silk"))
        .include(opus.join("silk/float"))
        .files(opus_sources(&opus))
        .compile("ocs_opus");

    println!("cargo:rustc-link-search=native={}", nvenc.join("Lib").display());
    for lib in [
        "nvencodeapi",
        "d3d11",
        "dxgi",
        "user32",
        "version",
        "gdi32",
        "shell32",
        "avrt",
        "ole32",
        "dwmapi",
        "windowsapp",
        "mfplat",
        "mfuuid",
        "propsys",
        "mmdevapi",
        "delayimp",
    ] {
        println!("cargo:rustc-link-lib={lib}");
    }
}

/// `/O2` mesmo em debug e com `opt-level = "s"`: é o código que roda por quadro.
fn c() -> cc::Build {
    let mut build = cc::Build::new();
    build.opt_level(2).warnings(false);
    build
}

fn cpp() -> cc::Build {
    let mut build = c();
    build
        .cpp(true)
        .std("c++17")
        .flag("/EHsc")
        .flag("/utf-8")
        // O node-gyp definia os dois: sem NOMINMAX o FramePacer.h não compila; sem WIN32 o wrapper
        // da NVIDIA procura dlfcn.h.
        .define("NOMINMAX", None)
        .define("WIN32", None);
    build
}

fn with_extension(dir: &Path, extension: &str) -> Vec<PathBuf> {
    let mut files: Vec<_> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == extension))
        .collect();
    files.sort();
    files
}

/// Lê as listas oficiais (`*_sources.mk`) em vez de repetir ~150 nomes aqui.
fn opus_sources(opus: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for (list, variables) in [
        ("opus_sources.mk", &["OPUS_SOURCES", "OPUS_SOURCES_FLOAT"][..]),
        ("celt_sources.mk", &["CELT_SOURCES", "CELT_SOURCES_SSE", "CELT_SOURCES_SSE2"]),
        ("silk_sources.mk", &["SILK_SOURCES", "SILK_SOURCES_FLOAT"]),
    ] {
        let text = fs::read_to_string(opus.join(list)).unwrap().replace("\r\n", "\n").replace("\\\n", " ");
        for variable in variables {
            let (_, value) = text
                .lines()
                .filter_map(|line| line.split_once('='))
                .find(|(name, _)| name.trim() == *variable)
                .unwrap_or_else(|| panic!("{list}: falta {variable}"));
            files.extend(value.split_whitespace().map(|file| opus.join(file)));
        }
    }
    files
}
