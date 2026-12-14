//! T5R regression surface for the private cookie-parser extraction: the
//! existing literal-cookie and malformed/replay scenarios must behave
//! identically before and after the pure move. Same scenarios, fresh
//! stores/schemas; no new production seam.

use super::super::restore::{sc_cookie_form_and_replay, sc_restore_literal_noop};
use super::super::*;

#[tokio::test]
async fn cookie_parser_literal_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_restore_literal_noop(&t.store, &i).await;
}

#[tokio::test]
async fn cookie_parser_forms_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_cookie_form_and_replay(&t.store, &i).await;
}

#[cfg(feature = "embedded-pg")]
mod pg {
    use super::*;

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn cookie_parser_literal_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_restore_literal_noop(&store, &inspect).await;
    }

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn cookie_parser_forms_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_cookie_form_and_replay(&store, &inspect).await;
    }
}
