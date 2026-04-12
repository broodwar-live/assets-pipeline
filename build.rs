use std::path::PathBuf;

fn main() {
    let casc_src = PathBuf::from("vendor/CascLib/src");

    let cpp_sources = [
        "CascDecompress.cpp",
        "CascDecrypt.cpp",
        "CascDumpData.cpp",
        "CascFiles.cpp",
        "CascFindFile.cpp",
        "CascIndexFiles.cpp",
        "CascOpenFile.cpp",
        "CascOpenStorage.cpp",
        "CascReadFile.cpp",
        "CascRootFile_Diablo3.cpp",
        "CascRootFile_Install.cpp",
        "CascRootFile_MNDX.cpp",
        "CascRootFile_OW.cpp",
        "CascRootFile_Text.cpp",
        "CascRootFile_TVFS.cpp",
        "CascRootFile_WoW.cpp",
        "common/Common.cpp",
        "common/Csv.cpp",
        "common/Directory.cpp",
        "common/FileStream.cpp",
        "common/FileTree.cpp",
        "common/ListFile.cpp",
        "common/Mime.cpp",
        "common/RootHandler.cpp",
        "common/Sockets.cpp",
        "hashes/md5.cpp",
        "hashes/sha1.cpp",
        // Overwatch — cmf.cpp #includes cmf-key.cpp internally
        "overwatch/aes.cpp",
        "overwatch/apm.cpp",
        "overwatch/cmf.cpp",
    ];

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .include(&casc_src)
        .include(casc_src.join("common"))
        .include(casc_src.join("jenkins"))
        .include(casc_src.join("overwatch"))
        .define("__CASCLIB_SELF__", None)
        .define("_7ZIP_ST", None)
        .define("CASC_USE_SYSTEM_ZLIB", None);

    if cfg!(target_os = "macos") {
        build.define("PLATFORM_MAC", None);
        println!("cargo:rustc-link-lib=framework=Carbon");
    }

    // Link system zlib
    println!("cargo:rustc-link-lib=z");

    build.flag_if_supported("-std=c++17");
    build.flag_if_supported("-Wno-unused-parameter");
    build.flag_if_supported("-Wno-sign-compare");
    build.flag_if_supported("-Wno-implicit-fallthrough");
    build.flag_if_supported("-Wno-char-subscripts");
    build.flag_if_supported("-Wno-macro-redefined");

    for src in &cpp_sources {
        build.file(casc_src.join(src));
    }

    build.compile("casc");

    // Compile C sources separately (jenkins hash)
    let mut c_build = cc::Build::new();
    c_build
        .include(&casc_src)
        .include(casc_src.join("jenkins"))
        .define("__CASCLIB_SELF__", None);

    if cfg!(target_os = "macos") {
        c_build.define("PLATFORM_MAC", None);
    }

    c_build.flag_if_supported("-Wno-unused-parameter");
    c_build.file(casc_src.join("jenkins/lookup3.c"));
    c_build.compile("casc_c");

    println!("cargo:rerun-if-changed=vendor/CascLib/src");
}
