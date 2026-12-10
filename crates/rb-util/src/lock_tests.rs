use std::sync::{Arc, Condvar, Mutex, RwLock};

use super::{condvar_wait, lock, mutex_into_inner, read_lock, write_lock};

#[test]
fn locks_and_gives_the_guard() {
    let mutex = Mutex::new(1);
    *lock(&mutex) += 1;
    assert_eq!(*lock(&mutex), 2);
}

#[test]
fn a_poisoned_mutex_still_locks_with_its_data() {
    let mutex = Arc::new(Mutex::new(vec![1]));
    let poisoner = Arc::clone(&mutex);
    let panicked = std::thread::spawn(move || {
        let _guard = lock(&poisoner);
        panic!("holder panics");
    })
    .join();
    assert!(panicked.is_err());
    assert!(mutex.is_poisoned());
    assert_eq!(*lock(&mutex), vec![1]);
}

#[test]
fn unsized_data_locks_too() {
    let boxed: Box<Mutex<[u8]>> = Box::new(Mutex::new([1, 2, 3]));
    assert_eq!(lock(&boxed).len(), 3);
}

#[test]
fn a_poisoned_rwlock_still_reads_and_writes_its_data() {
    let rwlock = RwLock::new(vec![1]);
    std::thread::scope(|scope| {
        let panicked = scope
            .spawn(|| {
                let _guard = write_lock(&rwlock);
                panic!("holder panics");
            })
            .join();
        assert!(panicked.is_err());
    });
    assert!(rwlock.is_poisoned());
    write_lock(&rwlock).push(2);
    assert_eq!(*read_lock(&rwlock), vec![1, 2]);
}

#[test]
fn a_poisoned_mutex_gives_up_its_data() {
    let mutex = Mutex::new(vec![1]);
    std::thread::scope(|scope| {
        let panicked = scope
            .spawn(|| {
                let _guard = lock(&mutex);
                panic!("holder panics");
            })
            .join();
        assert!(panicked.is_err());
    });
    assert!(mutex.is_poisoned());
    assert_eq!(mutex_into_inner(mutex), vec![1]);
}

#[test]
fn a_wait_wakes_with_the_guard() {
    let pair = Arc::new((Mutex::new(false), Condvar::new()));
    let other = Arc::clone(&pair);
    let waker = std::thread::spawn(move || {
        *lock(&other.0) = true;
        other.1.notify_all();
    });
    let mut ready = lock(&pair.0);
    while !*ready {
        ready = condvar_wait(&pair.1, ready);
    }
    drop(ready);
    waker.join().expect("waker");
}
