//! Windows integration tests. They run on a real Windows machine and NEVER modify the real environment:
//! registry tests use `HKCU\Software\OSEnvManagerTests\<random>`, WSL tests use `/tmp/osenvmanager-test-*`.
//! WSL tests are skipped automatically when WSL or a running distribution is not available.
#![cfg(windows)]

use envcore::winenv::{RegKind, derive_base, simulate_fresh_env, simulation_mismatches};
use envsys::store::{WinEnvStore, WinScope};
use envsys::win::envkeys::{EnvKeys, RegistryStore, fresh_environment, load_state, read_volatile};
use envsys::win::misc;
use envsys::win::registry::{Hive, delete_tree};
use envsys::wsl::{self, WriteOutcome, Wsl};

fn unique_id() -> String {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("t{}-{}", std::process::id(), t)
}

struct TestKeys {
    id: String,
    keys: EnvKeys,
}

impl TestKeys {
    fn new() -> Self {
        let id = unique_id();
        Self {
            keys: EnvKeys::test(&id),
            id,
        }
    }
}

impl Drop for TestKeys {
    fn drop(&mut self) {
        let _ = delete_tree(
            Hive::CurrentUser,
            &format!(r"Software\OSEnvManagerTests\{}", self.id),
        );
    }
}

#[test]
fn test_keys_never_point_at_the_real_environment() {
    let k = EnvKeys::test("x");
    for (hive, path) in [&k.user, &k.system, &k.volatile] {
        assert_eq!(*hive, Hive::CurrentUser);
        assert!(path.starts_with(r"Software\OSEnvManagerTests\"), "{path}");
    }
    assert!(!k.real);
}

#[test]
fn registry_round_trip_preserves_types_and_values() {
    let t = TestKeys::new();
    let store = RegistryStore::new(t.keys.clone());
    assert!(store.read(WinScope::User).unwrap().is_empty());
    store
        .write(
            WinScope::User,
            "JAVA_HOME",
            r"C:\Program Files\Java\jdk-21",
            RegKind::Sz,
        )
        .unwrap();
    store
        .write(
            WinScope::User,
            "Path",
            r"%JAVA_HOME%\bin;C:\tools",
            RegKind::ExpandSz,
        )
        .unwrap();
    let unicode = "Ünïcödé – 日本語 – emoji 🚀";
    store
        .write(WinScope::User, "UNICODE_VALUE", unicode, RegKind::Sz)
        .unwrap();
    let long = "x".repeat(32_767);
    store
        .write(WinScope::System, "LONG_VALUE", &long, RegKind::Sz)
        .unwrap();
    store.write(WinScope::User, "EMPTY", "", RegKind::Sz).unwrap();

    let user = store.read(WinScope::User).unwrap();
    let names: Vec<&str> = user.iter().map(|v| v.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["JAVA_HOME", "Path", "UNICODE_VALUE", "EMPTY"],
        "enumeration order is insertion order"
    );
    assert_eq!(user[0].kind, RegKind::Sz);
    assert_eq!(user[1].kind, RegKind::ExpandSz);
    assert_eq!(user[1].value, r"%JAVA_HOME%\bin;C:\tools");
    assert_eq!(user[2].value, unicode);
    assert_eq!(user[3].value, "");
    assert_eq!(store.read(WinScope::System).unwrap()[0].value.len(), 32_767);

    // Overwrite keeps the position; changing type works.
    store
        .write(
            WinScope::User,
            "JAVA_HOME",
            "%ProgramFiles%\\Java\\jdk-17",
            RegKind::ExpandSz,
        )
        .unwrap();
    let user = store.read(WinScope::User).unwrap();
    assert_eq!(user[0].name, "JAVA_HOME");
    assert_eq!(user[0].kind, RegKind::ExpandSz);

    store.delete(WinScope::User, "UNICODE_VALUE").unwrap();
    store.delete(WinScope::User, "DOES_NOT_EXIST").unwrap();
    assert_eq!(store.read(WinScope::User).unwrap().len(), 3);
}

#[test]
fn load_state_with_test_keys_simulates_fresh_environment() {
    let t = TestKeys::new();
    let store = RegistryStore::new(t.keys.clone());
    store
        .write(WinScope::System, "Path", r"C:\sys", RegKind::Sz)
        .unwrap();
    store
        .write(WinScope::User, "Path", r"%TOOLS%\bin", RegKind::ExpandSz)
        .unwrap();
    store
        .write(WinScope::User, "TOOLS", r"C:\tools", RegKind::Sz)
        .unwrap();
    let state = load_state(&t.keys).unwrap();
    assert_eq!(state.user.len(), 2);
    assert_eq!(state.fresh.get("PATH"), Some(r"C:\sys;C:\tools\bin"));
    assert!(read_volatile(&t.keys).unwrap().is_empty());
}

#[test]
fn real_environment_is_readable_and_simulation_matches_windows() {
    // Read-only: compares our CreateEnvironmentBlock emulation with Windows itself on this machine.
    let keys = EnvKeys::real();
    let state = load_state(&keys).unwrap();
    assert!(state.fresh.get("SystemRoot").is_some());
    assert!(state.fresh.get("Path").is_some());
    assert!(!state.system.is_empty());
    let fresh = fresh_environment().unwrap();
    let base = derive_base(&fresh, &state.system, &state.volatile, &state.user);
    let simulated = simulate_fresh_env(&base, &state.system, &state.volatile, &state.user);
    let mismatches = simulation_mismatches(&simulated, &fresh);
    assert!(
        mismatches.is_empty(),
        "simulation differs from Windows for: {mismatches:?}"
    );
}

#[test]
fn dpapi_round_trip() {
    let secret = b"token=ghp_example_not_real";
    let enc = misc::dpapi_protect(secret).unwrap();
    assert_ne!(&enc[..], &secret[..]);
    assert_eq!(misc::dpapi_unprotect(&enc).unwrap(), secret);
    let mut tampered = enc.clone();
    let last = tampered.len() - 1;
    tampered[last] ^= 0xFF;
    assert!(misc::dpapi_unprotect(&tampered).is_err());
}

#[test]
fn file_versions_and_aliases() {
    let sysroot = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let v = misc::file_version(&format!(r"{sysroot}\System32\kernel32.dll"));
    assert!(v.is_some_and(|v| v.starts_with("10.")), "kernel32 version");
    assert!(misc::file_version(r"C:\definitely\not\here.exe").is_none());
    assert!(!misc::is_app_execution_alias(&format!(
        r"{sysroot}\System32\cmd.exe"
    )));
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let alias = format!(r"{local}\Microsoft\WindowsApps\wsl.exe");
        if std::path::Path::new(&alias).exists() {
            assert!(
                misc::is_app_execution_alias(&alias),
                "WindowsApps\\wsl.exe is an alias"
            );
        }
    }
}

fn running_distro() -> Option<String> {
    let w = Wsl::default();
    let distros = wsl::list_distros(&w).ok()?;
    distros
        .into_iter()
        .find(|d| d.state == envcore::model::DistroState::Running)
        .map(|d| d.name)
}

#[test]
fn wsl_listing_does_not_start_distributions() {
    let w = Wsl::default();
    let Ok(before) = wsl::list_distros(&w) else { return };
    let after = wsl::list_distros(&w).unwrap();
    for (a, b) in before.iter().zip(after.iter()) {
        assert_eq!(
            a.state, b.state,
            "listing must not change the state of {}",
            a.name
        );
    }
}

#[test]
fn wsl_arguments_arrive_verbatim() {
    let Some(distro) = running_distro() else { return };
    let w = Wsl::default();
    let tricky = [
        "plain",
        "with space",
        "double\"quote",
        "single'quote",
        "$(echo injected)",
        "`echo injected`",
        "back\\slash\\",
        "trailing\\",
        "semi;colon && echo x",
        "unicode – 日本 🚀",
        "",
    ];
    let mut argv = vec!["printf", "%s\\0"];
    argv.extend_from_slice(&tricky);
    let out = wsl::run_program(&w, &distro, &argv, std::time::Duration::from_secs(30)).unwrap();
    let got: Vec<String> = out
        .stdout
        .split(|&b| b == 0)
        .map(|s| String::from_utf8_lossy(s).into_owned())
        .collect();
    let expected: Vec<String> = tricky
        .iter()
        .map(|s| s.to_string())
        .chain(std::iter::once(String::new()))
        .collect();
    assert_eq!(got, expected);
}

#[test]
fn wsl_capture_and_guarded_writes() {
    let Some(distro) = running_distro() else { return };
    let w = Wsl::default();
    let state = wsl::capture(&w, &distro).unwrap();
    assert!(!state.user.is_empty());
    assert!(state.home.starts_with('/'));
    assert_eq!(state.base_env.get("WSL_DISTRO_NAME"), Some(distro.as_str()));
    assert!(state.effective_env.get("PATH").is_some());

    let dir = format!("/tmp/osenvmanager-test-{}", unique_id());
    let file = format!("{dir}/profile.sh");
    let r = wsl::write_file(&w, &distro, false, &file, "", b"export A=1\n").unwrap();
    let WriteOutcome::Written { sha256 } = r else {
        panic!("expected write")
    };
    assert_eq!(sha256, wsl::sha256_hex(b"export A=1\n"));
    // Wrong expected hash: refused, content unchanged.
    assert_eq!(
        wsl::write_file(&w, &distro, false, &file, "0000", b"x").unwrap(),
        WriteOutcome::Conflict
    );
    // "Must not exist" for an existing file: refused.
    assert_eq!(
        wsl::write_file(&w, &distro, false, &file, "", b"x").unwrap(),
        WriteOutcome::Conflict
    );
    let r = wsl::write_file(&w, &distro, false, &file, &sha256, b"export A=2\n").unwrap();
    assert!(matches!(r, WriteOutcome::Written { .. }));
    let out = wsl::run_program(
        &w,
        &distro,
        &["cat", &file, &format!("{file}.osenvmanager.bak")],
        std::time::Duration::from_secs(30),
    )
    .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "export A=2\nexport A=1\n");
    let _ = wsl::run_program(
        &w,
        &distro,
        &["rm", "-rf", &dir],
        std::time::Duration::from_secs(30),
    );
}
