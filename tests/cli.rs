use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

const BIN: &str = env!("CARGO_BIN_EXE_steam-prefix-links");

fn tempdir() -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let d = std::env::temp_dir().join(format!(
        "spl-test-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn write(p: &Path, s: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, s).unwrap();
}

fn manifest(id: u32, name: &str) -> String {
    format!("\"AppState\"\n{{\n\t\"appid\"\t\"{id}\"\n\t\"name\"\t\"{name}\"\n}}\n")
}

fn shortcuts(id: i32, name: &str) -> Vec<u8> {
    let mut v = b"\x00shortcuts\x00\x000\x00\x02appid\x00".to_vec();
    v.extend(id.to_le_bytes());
    v.extend(b"\x01AppName\x00");
    v.extend(name.as_bytes());
    v.extend(b"\x00\x08\x08\x08");
    v
}

struct Fake {
    tmp: PathBuf,
    root: PathBuf,
    lib2: PathBuf,
    out: PathBuf,
}

const SHORTCUT_ID: i32 = -5;

fn fake() -> Fake {
    let tmp = tempdir();
    let root = tmp.join("Steam");
    let lib2 = tmp.join("ssd/SteamLibrary");
    let missing = tmp.join("unmounted/SteamLibrary");
    write(
        &root.join("steamapps/libraryfolders.vdf"),
        &format!(
            "\"libraryfolders\"\n{{\n \"0\" {{ \"path\" \"{}\" }}\n \"1\" {{ \"path\" \"{}\" }}\n \"2\" {{ \"path\" \"{}\" }}\n}}",
            root.display(), lib2.display(), missing.display()
        ),
    );
    write(
        &root.join("steamapps/appmanifest_1245620.acf"),
        &manifest(1245620, "ELDEN RING"),
    );
    write(
        &lib2.join("steamapps/appmanifest_570940.acf"),
        &manifest(570940, "DARK SOULS™: REMASTERED"),
    );
    write(&lib2.join("steamapps/appmanifest_junk.acf"), "garbage {{{");
    let sc = root.join("userdata/123/config/shortcuts.vdf");
    fs::create_dir_all(sc.parent().unwrap()).unwrap();
    fs::write(&sc, shortcuts(SHORTCUT_ID, "Heroic/Epic")).unwrap();
    for (lib, id) in [
        (&root, 1245620u32),
        (&lib2, 570940),
        (&root, SHORTCUT_ID as u32),
        (&lib2, 999),
    ] {
        fs::create_dir_all(lib.join(format!("steamapps/compatdata/{id}/pfx"))).unwrap();
    }
    fs::create_dir_all(root.join("steamapps/compatdata/notanid")).unwrap();
    let out = tmp.join("Proton Prefixes");
    Fake {
        tmp,
        root,
        lib2,
        out,
    }
}

fn run(f: &Fake) -> String {
    let o = Command::new(BIN)
        .args([
            "--steam-root".as_ref(),
            f.root.as_os_str(),
            "-o".as_ref(),
            f.out.as_os_str(),
        ])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}

fn links(out: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<_> = fs::read_dir(out)
        .unwrap()
        .flatten()
        .filter(|e| e.file_type().unwrap().is_symlink())
        .map(|e| {
            (
                e.file_name().into_string().unwrap(),
                fs::read_link(e.path()).unwrap(),
            )
        })
        .collect();
    v.sort();
    v
}

#[test]
fn full_run_names_everything() {
    let f = fake();
    run(&f);
    let sid = SHORTCUT_ID as u32;
    assert_eq!(
        links(&f.out),
        vec![
            (
                "DARK SOULS™: REMASTERED (570940)".into(),
                f.lib2.join("steamapps/compatdata/570940")
            ),
            (
                "ELDEN RING (1245620)".into(),
                f.root.join("steamapps/compatdata/1245620")
            ),
            (
                format!("Heroic-Epic ({sid})"),
                f.root.join(format!("steamapps/compatdata/{sid}"))
            ),
            (
                "Unknown (999)".into(),
                f.lib2.join("steamapps/compatdata/999")
            ),
        ]
    );
}

#[test]
fn preserves_user_files_and_fixes_links() {
    let f = fake();
    fs::create_dir_all(&f.out).unwrap();
    std::os::unix::fs::symlink(&f.tmp, f.out.join("Old Game (1)")).unwrap();
    std::os::unix::fs::symlink(&f.tmp, f.out.join("ELDEN RING (1245620)")).unwrap();
    write(&f.out.join("notes.txt"), "mine");
    fs::create_dir(f.out.join("Unknown (999)")).unwrap();
    run(&f);
    assert!(fs::symlink_metadata(f.out.join("Old Game (1)")).is_err());
    assert_eq!(
        fs::read_link(f.out.join("ELDEN RING (1245620)")).unwrap(),
        f.root.join("steamapps/compatdata/1245620")
    );
    assert_eq!(fs::read_to_string(f.out.join("notes.txt")).unwrap(), "mine");
    let meta = fs::symlink_metadata(f.out.join("Unknown (999)")).unwrap();
    assert!(meta.is_dir() && !meta.file_type().is_symlink());
}

#[test]
fn second_run_changes_nothing() {
    let f = fake();
    run(&f);
    assert!(run(&f).contains("(+0 / -0)"));
}

#[test]
fn no_steam_exits_zero_without_creating_output() {
    let f = fake();
    let o = Command::new(BIN)
        .args([
            "--steam-root".as_ref(),
            f.tmp.join("nope").as_os_str(),
            "-o".as_ref(),
            f.out.as_os_str(),
        ])
        .output()
        .unwrap();
    assert!(o.status.success());
    assert!(String::from_utf8_lossy(&o.stdout).contains("No Steam"));
    assert!(!f.out.exists());
}

/// libraryfolders.vdf and appmanifest as current Steam clients write them (extra keys, nested maps).
fn real_layout(home: &Path) -> PathBuf {
    let root = home.join(".local/share/Steam");
    write(
        &root.join("steamapps/libraryfolders.vdf"),
        &format!(
            r#""libraryfolders"
{{
	"0"
	{{
		"path"		"{}"
		"label"		""
		"contentid"		"6241823091378246114"
		"totalsize"		"0"
		"update_clean_bytes_tally"		"9876543"
		"time_last_update_verified"		"1734512345"
		"apps"
		{{
			"228980"		"512345678"
			"1245620"		"49283749201"
		}}
	}}
}}
"#,
            root.display()
        ),
    );
    write(
        &root.join("steamapps/appmanifest_1245620.acf"),
        r#""AppState"
{
	"appid"		"1245620"
	"universe"		"1"
	"LauncherPath"		"/home/max/.local/share/Steam/ubuntu12_32/steam"
	"name"		"ELDEN RING"
	"StateFlags"		"4"
	"installdir"		"ELDEN RING"
	"InstalledDepots"
	{
		"1245621"
		{
			"manifest"		"7457397693018398410"
			"size"		"49283749201"
		}
	}
	"UserConfig"
	{
		"language"		"german"
	}
	"MountedConfig"
	{
		"language"		"german"
	}
}
"#,
    );
    fs::create_dir_all(root.join("steamapps/compatdata/1245620/pfx")).unwrap();
    // ~/.steam/steam is a symlink to the real root on most installs
    fs::create_dir_all(home.join(".steam")).unwrap();
    std::os::unix::fs::symlink(&root, home.join(".steam/steam")).unwrap();
    root
}

#[test]
fn autodetects_steam_with_real_file_layout_and_dedupes_symlinked_root() {
    let home = tempdir();
    let root = real_layout(&home);
    // also list the symlinked path as a second library: must not double count
    let lf = root.join("steamapps/libraryfolders.vdf");
    let extra = format!(
        "{}\n\"x\" {{ \"1\" {{ \"path\" \"{}\" }} }}",
        fs::read_to_string(&lf).unwrap(),
        home.join(".steam/steam").display()
    );
    fs::write(&lf, extra).unwrap();
    let o = Command::new(BIN).env("HOME", &home).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stdout).starts_with("1 prefixes"));
    let out = home.join("Games/Proton Prefixes");
    assert_eq!(
        links(&out),
        vec![(
            "ELDEN RING (1245620)".into(),
            root.join("steamapps/compatdata/1245620")
        )]
    );
}

#[test]
fn unwritable_output_fails_with_message() {
    let f = fake();
    write(&f.tmp.join("afile"), "x");
    let o = Command::new(BIN)
        .args([
            "--steam-root".as_ref(),
            f.root.as_os_str(),
            "-o".as_ref(),
            f.tmp.join("afile/sub").as_os_str(),
        ])
        .output()
        .unwrap();
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("error updating"));
}

#[test]
fn bad_arguments_exit_2() {
    let o = Command::new(BIN).arg("--nope").output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    let o = Command::new(BIN).arg("-o").output().unwrap();
    assert_eq!(o.status.code(), Some(2));
}

fn write_config(home: &Path, body: &str) {
    write(&home.join(".config/steam-prefix-links/config"), body);
}

#[test]
fn config_file_sets_output_folder() {
    let home = tempdir();
    real_layout(&home);
    write_config(&home, "# my folder\noutput = ~/My Prefixes\n");
    let o = Command::new(BIN)
        .env("HOME", &home)
        .env_remove("XDG_CONFIG_HOME")
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(links(&home.join("My Prefixes")).len(), 1);
    assert!(!home.join("Games").exists());
}

#[test]
fn output_flag_overrides_config_file() {
    let home = tempdir();
    real_layout(&home);
    write_config(&home, "output = ~/From Config\n");
    let o = Command::new(BIN)
        .env("HOME", &home)
        .env_remove("XDG_CONFIG_HOME")
        .args(["-o".as_ref(), home.join("From Flag").as_os_str()])
        .output()
        .unwrap();
    assert!(o.status.success());
    assert_eq!(links(&home.join("From Flag")).len(), 1);
    assert!(!home.join("From Config").exists());
}

#[test]
fn xdg_config_home_is_respected() {
    let home = tempdir();
    real_layout(&home);
    let xdg = home.join("xdg");
    write(
        &xdg.join("steam-prefix-links/config"),
        "output=\"/tmp/ignored-if-wrong\"\n",
    );
    let out = home.join("Elsewhere");
    write(
        &xdg.join("steam-prefix-links/config"),
        &format!("output = \"{}\"\n", out.display()),
    );
    let o = Command::new(BIN)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &xdg)
        .output()
        .unwrap();
    assert!(o.status.success());
    assert_eq!(links(&out).len(), 1);
}
