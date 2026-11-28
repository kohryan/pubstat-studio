//! Windows resources, and the build-time channel and version baked into the binary.
//!
//! `PUBLIKASI_TATALETAK_BUILD_CHANNEL=nightly-v1` selects the Launcher's nightly-v1 flavor: it must come
//! with an exact `PUBLIKASI_TATALETAK_VERSION` feed identity (`X.Y.Z-nightly.YYYYMMDD.<run>.<attempt>.g<sha12>`)
//! plus the matching `PUBLIKASI_TATALETAK_BUILD_SHA` and `PUBLIKASI_TATALETAK_BUILD_DATE`. Unset, empty or `stable`
//! is the stable build; anything else is a build error, so a runtime environment cannot promote it.
//!
//! The icon and VERSIONINFO go into `tataletak.exe` only. A missing resource compiler is a
//! warning, so a cross-compile from macOS or Linux still links, unless `PUBLIKASI_TATALETAK_REQUIRE_WINRES=1`
//! (set by the release workflow) turns it into an error.

#[path = "src/build_channel.rs"]
mod build_channel;

fn die(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(1);
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=PUBLIKASI_TATALETAK_BUILD_CHANNEL");
    println!("cargo:rerun-if-env-changed=PUBLIKASI_TATALETAK_VERSION");
    println!("cargo:rerun-if-env-changed=PUBLIKASI_TATALETAK_OVERRIDE_VERSION");
    println!("cargo:rerun-if-env-changed=PUBLIKASI_TATALETAK_BUILD_SHA");
    println!("cargo:rerun-if-env-changed=PUBLIKASI_TATALETAK_BUILD_DATE");
    println!("cargo:rustc-check-cfg=cfg(tataletak_nightly_v1)");
    let nightly = match std::env::var("PUBLIKASI_TATALETAK_BUILD_CHANNEL").as_deref() {
        Ok("nightly-v1") => {
            println!("cargo:rustc-cfg=tataletak_nightly_v1");
            true
        }
        // An empty value (an unset CI input) means the default stable build.
        Ok("stable" | "") | Err(std::env::VarError::NotPresent) => false,
        // A non-UTF-8 value is as unusable as an unknown one: refuse it instead of guessing.
        Ok(_) | Err(std::env::VarError::NotUnicode(_)) => die("unsupported PUBLIKASI_TATALETAK_BUILD_CHANNEL (expected stable or nightly-v1)"),
    };
    let built_version = if nightly {
        // The shared workflow exports the prepared version as `PUBLIKASI_TATALETAK_VERSION` and, for the
        // binary, an override of the same value; both must agree when both are set.
        let prepared = std::env::var("PUBLIKASI_TATALETAK_VERSION").ok();
        let overridden = std::env::var("PUBLIKASI_TATALETAK_OVERRIDE_VERSION").ok();
        if let (Some(prepared), Some(overridden)) = (&prepared, &overridden)
            && prepared != overridden
        {
            die("PUBLIKASI_TATALETAK_VERSION and PUBLIKASI_TATALETAK_OVERRIDE_VERSION disagree");
        }
        let Some(version) = overridden.or(prepared) else {
            die("nightly-v1 requires an explicit PUBLIKASI_TATALETAK_VERSION feed identity");
        };
        if !build_channel::is_nightly_version(&version) {
            die("nightly-v1 requires PUBLIKASI_TATALETAK_VERSION to be X.Y.Z-nightly.YYYYMMDD.<run>.<attempt>.g<sha12>");
        }
        let sha = std::env::var("PUBLIKASI_TATALETAK_BUILD_SHA").unwrap_or_default();
        if sha.len() != 40 || !sha.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
            die("nightly-v1 requires PUBLIKASI_TATALETAK_BUILD_SHA to be the 40-hex source commit");
        }
        if build_channel::nightly_commit(&version) != Some(&sha[..12]) {
            die("PUBLIKASI_TATALETAK_VERSION names a different commit than PUBLIKASI_TATALETAK_BUILD_SHA");
        }
        let date = std::env::var("PUBLIKASI_TATALETAK_BUILD_DATE").unwrap_or_default();
        let digits: Vec<char> = date.chars().filter(|c| c.is_ascii_digit()).collect();
        if date.len() != 10 || date.as_bytes()[4] != b'-' || date.as_bytes()[7] != b'-' || digits.iter().collect::<String>() != date.replace('-', "")
        {
            die("nightly-v1 requires PUBLIKASI_TATALETAK_BUILD_DATE as YYYY-MM-DD");
        }
        if build_channel::nightly_date_digits(&version) != Some(&date.replace('-', "")) {
            die("PUBLIKASI_TATALETAK_VERSION names a different date than PUBLIKASI_TATALETAK_BUILD_DATE");
        }
        // A nightly-only name: `option_env!` reads the compiler's process environment, and stable
        // packaging always exports PUBLIKASI_TATALETAK_BUILD_SHA, which must not turn a Stable build nightly.
        println!("cargo:rustc-env=PUBLIKASI_TATALETAK_NIGHTLY_COMMIT={sha}");
        println!("cargo:rustc-env=PUBLIKASI_TATALETAK_BUILD_DATE={date}");
        version
    } else {
        std::env::var("CARGO_PKG_VERSION").unwrap_or_default()
    };
    // One compile-time identity for `--version`, About and the session record.
    println!("cargo:rustc-env=PUBLIKASI_TATALETAK_BUILT_VERSION={built_version}");

    println!("cargo:rerun-if-changed=../../assets/app-icon/tataletak.ico");
    println!("cargo:rerun-if-changed=../../assets/app-icon/tataletak-nightly.ico");
    println!("cargo:rerun-if-env-changed=PUBLIKASI_TATALETAK_REQUIRE_WINRES");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon(build_channel::windows_icon_path(nightly))
        .set("ProductName", if nightly { "Publikasi Studio Nightly" } else { "Publikasi Studio" })
        .set("FileDescription", if nightly { "Publikasi Studio Nightly page layout" } else { "Publikasi Studio page layout" })
        .set("CompanyName", "Learning Machines LLC")
        .set("LegalCopyright", "Copyright (c) the Publikasi Studio authors. MIT OR Apache-2.0.")
        .set("OriginalFilename", "tataletak.exe")
        .set("InternalName", "designcraft");
    if nightly {
        // The Launcher checks the PE ProductVersion against the exact feed identity, not FileVersion.
        res.set("ProductVersion", &built_version);
    }
    if let Err(e) = res.compile() {
        if std::env::var_os("PUBLIKASI_TATALETAK_REQUIRE_WINRES").is_some() {
            die(&format!("embedding Windows resources failed: {e}"));
        }
        println!("cargo:warning=tataletak.exe built without icon/version resources: {e}");
    }
}
