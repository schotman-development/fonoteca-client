//! Waiting for several reads at once, so a page does not pay the time of each one in turn.

use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::task::Poll;

/// What every future in `futures` gives, in their order, once all are done.
pub async fn all<F: Future>(futures: impl IntoIterator<Item = F>) -> Vec<F::Output> {
    let mut pending: Vec<Pin<Box<F>>> = futures.into_iter().map(Box::pin).collect();
    let mut done: Vec<Option<F::Output>> = pending.iter().map(|_| None).collect();
    poll_fn(|cx| {
        let mut is_waiting = false;
        for (future, slot) in pending.iter_mut().zip(done.iter_mut()) {
            if slot.is_some() {
                continue;
            }
            match future.as_mut().poll(cx) {
                Poll::Ready(output) => *slot = Some(output),
                Poll::Pending => is_waiting = true,
            }
        }
        if is_waiting {
            Poll::Pending
        } else {
            Poll::Ready(())
        }
    })
    .await;
    done.into_iter()
        .map(|slot| slot.expect("every future was polled to its end"))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn reads_that_wait_overlap_and_answer_in_order() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let started = Instant::now();
        let answers = runtime.block_on(all((0..5).map(|n| async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            n
        })));
        assert_eq!(answers, vec![0, 1, 2, 3, 4]);
        assert!(started.elapsed() < Duration::from_millis(300));
    }
}
