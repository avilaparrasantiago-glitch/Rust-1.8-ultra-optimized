//! One producer and one consumer per player and direction. Moving a player to
//! another room transfers its endpoints without duplicating them.
use crossbeam_channel::{Receiver, Sender, TryRecvError, TrySendError};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub(crate) struct Producer<T> {
    queue: Sender<T>,
    capacity: usize,
    closed: Arc<AtomicBool>,
}

pub(crate) struct Consumer<T> {
    queue: Receiver<T>,
    closed: Arc<AtomicBool>,
}

pub(crate) fn bounded<T>(capacity: usize) -> (Producer<T>, Consumer<T>) {
    let (send, recv) = crossbeam_channel::bounded(capacity);
    let closed = Arc::new(AtomicBool::new(false));
    (
        Producer {
            queue: send,
            capacity,
            closed: closed.clone(),
        },
        Consumer {
            queue: recv,
            closed,
        },
    )
}

impl<T> Producer<T> {
    pub(crate) fn try_send(&self, value: T) -> Result<(), TrySendError<T>> {
        self.queue.try_send(value)
    }

    pub(crate) fn remaining(&self) -> usize {
        self.capacity - self.queue.len()
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }
}

impl<T> Consumer<T> {
    pub(crate) fn try_recv(&self) -> Result<T, TryRecvError> {
        self.queue.try_recv()
    }
}

impl<T> Drop for Consumer<T> {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_lane_preserves_order_backpressure_and_disconnect() {
        let (tx, rx) = bounded(2);
        assert_eq!(rx.try_recv(), Err(TryRecvError::Empty));
        assert_eq!(tx.try_send(1), Ok(()));
        assert_eq!(tx.try_send(2), Ok(()));
        assert_eq!(tx.remaining(), 0);
        assert_eq!(tx.try_send(3), Err(TrySendError::Full(3)));
        assert_eq!(rx.try_recv(), Ok(1));
        assert_eq!(tx.remaining(), 1);
        drop(tx);
        assert_eq!(rx.try_recv(), Ok(2));
        assert_eq!(rx.try_recv(), Err(TryRecvError::Disconnected));

        let (tx, rx) = bounded(1);
        drop(rx);
        assert!(tx.is_closed());
        assert_eq!(tx.try_send(4), Err(TrySendError::Disconnected(4)));
    }
}
