//! Run a function over items on `jobs` threads, handing results back in input order as they complete.
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

pub fn map_ordered<T: Sync, R: Send>(
    items: &[T],
    jobs: usize,
    f: impl Fn(&T) -> R + Sync,
    mut each: impl FnMut(usize, &R),
) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let (tx, rx) = mpsc::channel::<(usize, R)>();
    let mut done: Vec<Option<R>> = (0..items.len()).map(|_| None).collect();
    std::thread::scope(|scope| {
        for _ in 0..jobs.max(1).min(items.len().max(1)) {
            let tx = tx.clone();
            let (next, f) = (&next, &f);
            scope.spawn(move || loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= items.len() {
                    break;
                }
                if tx.send((i, f(&items[i]))).is_err() {
                    break;
                }
            });
        }
        drop(tx);
        let (mut waiting, mut emitted) = (BTreeMap::new(), 0);
        for (i, r) in rx {
            waiting.insert(i, r);
            while let Some(r) = waiting.remove(&emitted) {
                each(emitted, &r);
                done[emitted] = Some(r);
                emitted += 1;
            }
        }
    });
    done.into_iter().map(|r| r.expect("a worker thread panicked")).collect()
}
