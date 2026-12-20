#[path = "../../examples/typed-app/.ubi-build/ubi.rs"]
mod api;
#[path = "../../std/storage/sqlite.rs"]
mod sqlite;

use rusqlite::Connection;
use sqlite::sqlite_storage;

fn main() {
    let file = "file:storage-test?mode=memory&cache=shared";
    let _keeper = Connection::open(file).unwrap();
    let open = |scope, read_only| {
        sqlite_storage(Connection::open(&file).unwrap(), scope, read_only).unwrap()
    };
    let store = open("demo", false);
    assert!(api::ubi_cached(store.clone()).unwrap().unwrap().is_none());
    // The SQLite adapter finishes before returning the ready future.
    drop(store("storageSetAsync", vec!["tasks".into(), "[]".into()]));
    drop(store);
    assert_eq!(
        api::ubi_cached(open("demo", true))
            .unwrap()
            .unwrap()
            .unwrap()
            .len(),
        0
    );
    assert!(api::ubi_cached(open("other", false))
        .unwrap()
        .unwrap()
        .is_none());
    let ro = open("demo", true);
    let mut write = ro("storageRemove", vec!["tasks".into()]);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    assert!(matches!(
        write.as_mut().poll(&mut cx),
        std::task::Poll::Ready(Err(_))
    ));
}
