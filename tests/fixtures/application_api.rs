#[path = ".ubi-build/ubi.rs"]
mod api;
use std::{
    cell::RefCell,
    future::{ready, Future},
    rc::Rc,
    task::{Context, Poll, Waker},
};
fn complete<T>(future: impl Future<Output = T>) -> T {
    let Poll::Ready(v) = Box::pin(future)
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    else {
        panic!()
    };
    v
}
fn main() {
    assert!(api::ubi_main().unwrap());
    let http: api::Host = Rc::new(|op, args| {
        assert_eq!(op, "httpRequest");
        assert_eq!(
            args,
            [
                "POST",
                "https://example.test/items",
                r#"{"Accept":"application/json","Content-Type":"application/json"}"#,
                r#"{"name":"Tea"}"#
            ]
        );
        Box::pin(ready(Ok(Some(
            r#"[201,"{}","{\"id\":7,\"name\":\"Tea\"}"]"#.into(),
        ))))
    });
    let item = complete(api::ubi_create(http)).unwrap().unwrap();
    assert_eq!((item.v_id, item.v_name.as_str()), (7, "Tea"));
    let cancelled: api::Host = Rc::new(|_, args| {
        assert_eq!(
            args,
            [
                "GET",
                "https://example.test/items/7",
                r#"{"Accept":"application/json"}"#,
                ""
            ]
        );
        Box::pin(ready(Err(api::HostError::Cancelled("stop".into()))))
    });
    assert!(complete(api::ubi_wasCancelled(cancelled)).unwrap());
    let state = RefCell::new(None);
    let store: api::Host = Rc::new(move |op, args| {
        assert_eq!(args[0], "item");
        let reply = match op {
            "storageGet" | "storageGetAsync" => state.borrow().clone(),
            "storageSet" | "storageSetAsync" => {
                assert_eq!(args[1], r#"{"id":7,"name":"Tea"}"#);
                state.replace(Some(args[1].clone()));
                None
            }
            _ => panic!(),
        };
        Box::pin(ready(Ok(reply)))
    });
    assert_eq!(
        api::ubi_local(store.clone()).unwrap().unwrap().as_ref(),
        Some(&item)
    );
    assert_eq!(
        complete(api::ubi_cache(store)).unwrap().unwrap(),
        Some(item)
    );
}
