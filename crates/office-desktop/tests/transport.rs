use office_desktop::{Workspace, launch_file};
use office_web::{DESKTOP_ORIGIN, DESKTOP_WEB_ORIGIN, Request};
use std::{fs, path::Path};

#[test]
fn only_the_application_scheme_host_and_origin_can_use_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let room = Workspace::restore(dir.path(), &dir.path().join("config")).unwrap();
    let get = |uri: &str, origin: &str, host: &str| {
        room.handle(
            Request::get(uri)
                .header("origin", origin)
                .header("host", host)
                .body(vec![])
                .unwrap(),
        )
        .status()
        .as_u16()
    };
    assert_eq!(
        get(
            &format!("{DESKTOP_ORIGIN}/api/library"),
            DESKTOP_WEB_ORIGIN,
            "localhost"
        ),
        200
    );
    for (uri, origin, host) in [
        (
            "jkoffice://other/api/library",
            DESKTOP_WEB_ORIGIN,
            "localhost",
        ),
        (
            "http://localhost/api/library",
            DESKTOP_WEB_ORIGIN,
            "localhost",
        ),
        (
            "jkoffice://localhost:80/api/library",
            DESKTOP_WEB_ORIGIN,
            "localhost",
        ),
        (
            "jkoffice://localhost/api/library",
            "https://example.org",
            "localhost",
        ),
        ("jkoffice://localhost/api/library", "null", "localhost"),
        (
            "jkoffice://localhost/api/library",
            DESKTOP_WEB_ORIGIN,
            "name.localhost",
        ),
    ] {
        assert_eq!(get(uri, origin, host), 403);
    }
}
#[test]
fn native_signing_is_read_only_including_the_direct_api_path() {
    let dir = tempfile::tempdir().unwrap();
    let mut room = Workspace::restore(dir.path(), &dir.path().join("config")).unwrap();
    let contract = dir.path().join("contract.jmd");
    fs::copy("../../tests/fixtures/display/contract.jmd", &contract).unwrap();
    let page = room.activate(&contract, false).unwrap();
    assert_eq!(
        room.handle(
            Request::get(format!("{DESKTOP_ORIGIN}{page}api/signing"))
                .body(vec![])
                .unwrap()
        )
        .status(),
        200
    );
    for path in ["/api/signing".to_owned(), format!("{page}api/signing")] {
        assert_eq!(
            room.handle(
                Request::post(format!("{DESKTOP_ORIGIN}{path}"))
                    .body(vec![])
                    .unwrap()
            )
            .status(),
            405
        );
    }
    assert!(!dir.path().join(".signing").exists());
}
#[test]
fn selected_folder_persists_and_launch_uses_the_senders_directory() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("settings");
    let mut room = Workspace::restore(dir.path(), &config).unwrap();
    assert!(room.folder().ends_with("JKオフィス"));
    let folder = dir.path().join("other");
    fs::create_dir(&folder).unwrap();
    room.activate(&folder, true).unwrap();
    assert_eq!(
        Workspace::restore(dir.path(), &config).unwrap().folder(),
        folder.canonicalize().unwrap()
    );
    assert_eq!(
        launch_file(
            ["jk-office", "--automation", "file with space.jslide"].map(Into::into),
            &folder
        ),
        Some(folder.join("file with space.jslide"))
    );
    assert_eq!(
        launch_file(
            ["jk-office", "--automation"].map(Into::into),
            Path::new(".")
        ),
        None
    );
}
