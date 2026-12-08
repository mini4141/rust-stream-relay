use std::collections::{HashSet, VecDeque};
use std::sync::Mutex;

/// Remembers the most recent message ids so a redelivery is recognised and dropped.
pub struct Dedupe {
    cap: usize,
    inner: Mutex<(HashSet<String>, VecDeque<String>)>,
}

impl Dedupe {
    pub fn new(cap: usize) -> Self {
        Self {
            cap,
            inner: Mutex::new((HashSet::new(), VecDeque::new())),
        }
    }

    /// True the first time an id is seen, false for every repeat.
    pub fn first_seen(&self, id: &str) -> bool {
        let mut guard = self.inner.lock().expect("dedupe lock");
        let (set, order) = &mut *guard;
        if !set.insert(id.to_string()) {
            return false;
        }
        order.push_back(id.to_string());
        if order.len() > self.cap {
            if let Some(old) = order.pop_front() {
                set.remove(&old);
            }
        }
        true
    }

    /// Forget an id (used when a downstream step failed and the client will retry).
    pub fn forget(&self, id: &str) {
        let mut guard = self.inner.lock().expect("dedupe lock");
        guard.0.remove(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeat_is_dropped_and_forget_allows_retry() {
        let d = Dedupe::new(10);
        assert!(d.first_seen("a"));
        assert!(!d.first_seen("a"));
        d.forget("a");
        assert!(d.first_seen("a"));
    }

    #[test]
    fn oldest_id_is_evicted_at_capacity() {
        let d = Dedupe::new(2);
        d.first_seen("a");
        d.first_seen("b");
        d.first_seen("c");
        assert!(d.first_seen("a"));
    }
}
