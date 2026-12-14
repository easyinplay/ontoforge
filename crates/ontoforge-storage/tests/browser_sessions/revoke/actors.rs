//! T6a deterministic public races: three protocol orders driven through the
//! public restore/`revoke_cookie` seams with injected gate/counting clocks.
//! GREEN-on-add coverage of existing lock/attempt semantics; SQLite asserts
//! single-poll Pending only, PG additionally observes a Lock-waiting peer on
//! the owned embedded instance.

use super::super::*;

#[path = "actors_cleanup.rs"]
mod cleanup;
#[path = "actors_clock.rs"]
mod clock;
#[cfg(feature = "embedded-pg")]
#[path = "actors_pg.rs"]
mod pg_obs;
#[path = "actors_run.rs"]
mod run;

/// Closed protocol orders; only static labels are printed.
#[derive(Clone, Copy)]
pub(super) enum Order {
    TouchFirst,
    RevokeFirst,
    Repeat,
}

impl Order {
    fn label(self) -> &'static str {
        match self {
            Self::TouchFirst => "touch_first",
            Self::RevokeFirst => "revoke_first",
            Self::Repeat => "repeat",
        }
    }
}

const ORDERS: [Order; 3] = [Order::TouchFirst, Order::RevokeFirst, Order::Repeat];

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn revoke_races_sqlite() {
    for order in ORDERS {
        println!("case {}", order.label());
        let t = support::sqlite_store().await;
        let i = Inspect::Sqlite(t.side_pool().await);
        run::run(t.store.clone(), &i, order).await;
    }
}

#[cfg(feature = "embedded-pg")]
mod pg {
    use super::*;

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn revoke_races_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        for order in ORDERS {
            println!("case {}", order.label());
            let (store, inspect) = crate::pg::pg_store(&url).await;
            run::run(std::sync::Arc::new(store), &inspect, order).await;
        }
    }
}
