use std::fs;

use photo_editor_core::{Kind, PhotoStore, StoreError};
use photo_editor_storage::DiskStore;
use tempfile::TempDir;

fn store() -> (TempDir, DiskStore) {
    let dir = TempDir::new().unwrap();
    let store = DiskStore::open(dir.path()).unwrap();
    (dir, store)
}

#[test]
fn a_working_file_is_found_by_its_id() {
    let (_dir, store) = store();
    let a = store.add(b"one", Kind::Jpeg).unwrap();
    let b = store.add(b"two", Kind::Png).unwrap();
    assert_ne!(a, b);
    assert_eq!(fs::read(store.path(&a).unwrap()).unwrap(), b"one");
    assert_eq!(store.path(&b).unwrap().extension().unwrap(), "png");
}

#[test]
fn unknown_id_is_not_found() {
    let (_dir, store) = store();
    for id in ["abc", "", "../Listas", "a/b"] {
        assert!(matches!(store.path(id), Err(StoreError::NotFound)), "{id}");
    }
}

#[test]
fn rejects_names_with_separators_or_dots_first() {
    let (_dir, store) = store();
    let id = store.add(b"x", Kind::Png).unwrap();
    let long = "a".repeat(101);
    for name in [
        "", " ", "a/b", "a\\b", "..", ".a", "a.", "a ", "a:b", "a\n", &long,
    ] {
        assert!(
            matches!(store.save(&id, name), Err(StoreError::BadName)),
            "{name:?}"
        );
    }
}

#[test]
fn never_overwrites_a_saved_name() {
    let (dir, store) = store();
    let first = store.add(b"first", Kind::Png).unwrap();
    let second = store.add(b"second", Kind::Jpeg).unwrap();
    store.save(&first, "Juan y Ana").unwrap();
    for id in [&first, &second] {
        assert!(matches!(
            store.save(id, "Juan y Ana"),
            Err(StoreError::Exists)
        ));
    }
    let saved = dir.path().join("Listas/Juan y Ana.png");
    assert_eq!(fs::read(saved).unwrap(), b"first");
    assert!(!dir.path().join("Listas/Juan y Ana.jpg").exists());
}

#[test]
fn lists_saved_photos_by_name_and_finds_them() {
    let (dir, store) = store();
    for name in ["b", "a v2.1"] {
        let id = store.add(name.as_bytes(), Kind::Jpeg).unwrap();
        store.save(&id, name).unwrap();
    }
    fs::write(dir.path().join("Listas/notes.txt"), "x").unwrap();
    fs::write(dir.path().join("Listas/b-mascara.png"), "x").unwrap();
    assert_eq!(store.saved().unwrap(), ["a v2.1", "b"]);
    assert_eq!(fs::read(store.saved_path("b").unwrap()).unwrap(), b"b");
    assert!(matches!(store.saved_path("c"), Err(StoreError::NotFound)));
    assert!(matches!(store.saved_path("../x"), Err(StoreError::BadName)));
}

#[test]
fn opening_again_drops_working_files_and_keeps_saved_ones() {
    let (dir, store) = store();
    let id = store.add(b"x", Kind::Png).unwrap();
    store.save(&id, "keep").unwrap();
    let again = DiskStore::open(dir.path()).unwrap();
    assert!(matches!(again.path(&id), Err(StoreError::NotFound)));
    assert_eq!(again.saved().unwrap(), ["keep"]);
}

#[test]
fn opening_leaves_alone_what_the_store_did_not_make() {
    let (dir, store) = store();
    let id = store.add(b"x", Kind::Jpeg).unwrap();
    let work = dir.path().join(".work");
    let foreign = ["notes.txt", "holiday.jpg", "cafe-1.doc", "abc.png"];
    for name in foreign {
        fs::write(work.join(name), "mine").unwrap();
    }
    fs::create_dir(work.join("1a-2.png")).unwrap();

    let again = DiskStore::open(dir.path()).unwrap();

    assert!(matches!(again.path(&id), Err(StoreError::NotFound)));
    for name in foreign {
        assert!(work.join(name).is_file(), "{name}");
    }
    assert!(work.join("1a-2.png").is_dir());
}
