use std::hint::black_box;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use allocation_counter::{AllocationInfo, measure};
use xyn_control::rt::{self, Empty, Full};

fn assert_no_heap_activity(info: AllocationInfo) {
    assert_eq!(info.count_total, 0, "unexpected allocation: {info:?}");
    assert_eq!(info.bytes_total, 0, "unexpected allocated bytes: {info:?}");
    assert_eq!(info.count_current, 0, "unexpected deallocation: {info:?}");
    assert_eq!(info.bytes_current, 0, "unexpected freed bytes: {info:?}");
}

// A watchdog catches a regression that waits for a stalled peer. The deadline
// is a test liveness guard, independent of audio timing or callback budgets.
fn with_watchdog<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    let (send, receive) = mpsc::channel();
    let worker = thread::spawn(move || {
        let _ = send.send(work());
    });
    match receive.recv_timeout(Duration::from_secs(5)) {
        Ok(result) => {
            worker.join().unwrap();
            result
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            worker.join().unwrap();
            panic!("queue worker exited without reporting");
        }
        Err(mpsc::RecvTimeoutError::Timeout) => panic!("queue handoff did not make progress"),
    }
}

#[test]
fn saturated_handoff_neither_waits_for_a_peer_nor_touches_the_heap() {
    let one = 1.try_into().unwrap();
    let (mut control, mut audio) = rt::channel::<u32, u32>(one);

    with_watchdog(move || {
        let mut apply = |value| black_box(value * 2);
        let mut should_not_run = |_| panic!("empty or backpressured drain invoked callback");

        // Both endpoints are polled consecutively on one thread. No peer can
        // rescue a blocking push, pop or drain from full or empty queues.
        let info = measure(|| {
            assert!(!audio.process_one(&mut should_not_run));
            assert_eq!(control.acknowledgments.pop(), Err(Empty::Empty));

            assert_eq!(control.commands.push(4), Ok(()));
            assert_eq!(control.commands.push(5), Err(Full::Full(5)));
            assert!(audio.process_one(&mut apply));

            assert_eq!(control.commands.push(5), Ok(()));
            assert!(!audio.process_one(&mut should_not_run));
            assert_eq!(control.commands.push(6), Err(Full::Full(6)));
            assert_eq!(control.acknowledgments.pop(), Ok(8));

            assert!(audio.process_one(&mut apply));
            assert_eq!(control.acknowledgments.pop(), Ok(10));
            assert!(!audio.process_one(&mut should_not_run));
        });
        assert_no_heap_activity(info);
    });
}

#[test]
fn callback_state_and_queue_storage_are_reclaimed_on_control_thread() {
    let (mut control, mut audio) = rt::channel::<usize, u8>(2.try_into().unwrap());
    let resource = black_box(Box::new([7u8, 11]));
    let mut apply = move |slot: usize| -> u8 { resource[slot] };
    control.commands.push(1).unwrap();

    let (audio, apply) = with_watchdog(move || {
        let info = measure(|| {
            assert!(audio.process_one(&mut apply));
            assert!(!audio.process_one(&mut apply));
        });
        assert_no_heap_activity(info);
        // Transfer ownership after the measured callback. Neither last queue
        // references nor the callback's preallocated resource drop here.
        (audio, apply)
    });

    assert_eq!(control.acknowledgments.pop(), Ok(11));
    // Drop the final queue references and the captured resource on control.
    let queue_frees = measure(|| {
        drop(control);
        drop(audio);
    });
    let callback_frees = measure(|| drop(apply));
    for info in [queue_frees, callback_frees] {
        assert_eq!(info.count_total, 0);
        assert!(
            info.count_current < 0,
            "expected frees on control: {info:?}"
        );
        assert!(
            info.bytes_current < 0,
            "expected freed bytes on control: {info:?}"
        );
    }
}

#[test]
fn allocation_counter_detects_an_allocating_audio_callback() {
    let (mut control, mut audio) = rt::channel::<u32, u32>(1.try_into().unwrap());
    control.commands.push(7).unwrap();
    let mut allocating_callback = |command| {
        let heap_value = black_box(Box::new(black_box(command)));
        *heap_value
    };

    let info = measure(|| assert!(audio.process_one(&mut allocating_callback)));
    assert!(info.count_total > 0, "instrumentation missed allocation");
    assert!(info.bytes_total > 0);
    assert_eq!(control.acknowledgments.pop(), Ok(7));
}

#[test]
fn automation_block_values_hold_endpoints_and_allocate_nothing() {
    use xyn_protocol::{AutomationCurve, NormalizedPoint};
    let points = [
        NormalizedPoint {
            tick: 100,
            value: 0.25,
        },
        NormalizedPoint {
            tick: 200,
            value: 0.75,
        },
    ];
    let ticks = [0, 100, 150, 200, 300];
    let mut output = [0.0; 5];
    let measured = measure(|| {
        assert!(AutomationCurve::Linear.render(&points, &ticks, &mut output));
    });
    assert_eq!(measured, AllocationInfo::default());
    assert_eq!(output, [0.25, 0.25, 0.5, 0.75, 0.75]);
    assert!(AutomationCurve::Step.render(&points, &ticks, &mut output));
    assert_eq!(output, [0.25, 0.25, 0.25, 0.75, 0.75]);
    assert_eq!(AutomationCurve::Linear.evaluate(&points, 150), Some(0.5));
    assert_eq!(AutomationCurve::Linear.evaluate(&[], 150), None);
    assert!(!AutomationCurve::Step.render(&points, &ticks, &mut output[..4]));
}
