//! Fixed-capacity single-producer/single-consumer audio handoff.

use rtrb::{Consumer, Producer, RingBuffer};

/// Control-to-audio producer and audio-to-control consumer.
#[derive(Debug)]
pub struct ControlEnd<C, A> {
    pub commands: Producer<C>,
    pub acknowledgments: Consumer<A>,
}

/// Audio thread endpoints. Keep these alive across callbacks and drop them off the audio thread.
#[derive(Debug)]
pub struct AudioEnd<C, A> {
    commands: Consumer<C>,
    acknowledgments: Producer<A>,
}

/// Allocate both queues off the audio thread, in O(capacity) space.
pub fn channel<C: Copy, A: Copy>(
    capacity: std::num::NonZeroUsize,
) -> (ControlEnd<C, A>, AudioEnd<C, A>) {
    let (send, receive) = RingBuffer::new(capacity.get());
    let (acknowledge, acknowledgment) = RingBuffer::new(capacity.get());
    (
        ControlEnd {
            commands: send,
            acknowledgments: acknowledgment,
        },
        AudioEnd {
            commands: receive,
            acknowledgments: acknowledge,
        },
    )
}

impl<C: Copy, A: Copy> AudioEnd<C, A> {
    /// Apply at most one command, in O(1) queue work, plus the bounded work in `apply`.
    /// A full acknowledgment queue leaves the command queued. The callback supplied by the
    /// adapter must also be allocation-free, lock-free and syscall-free.
    /// Borrow a persistent callback so this call cannot drop its captured state.
    /// Create it before entering the audio thread and reclaim it off-thread.
    pub fn process_one(&mut self, apply: &mut impl FnMut(C) -> A) -> bool {
        if self.acknowledgments.is_full() {
            return false;
        }
        let Ok(command) = self.commands.pop() else {
            return false;
        };
        // The audio endpoint is the sole producer. After the capacity check the consumer
        // may only increase available capacity.
        let result = self.acknowledgments.push(apply(command));
        debug_assert!(result.is_ok());
        true
    }
}

// Expose the queue errors to engine adapters using the endpoints.
pub use rtrb::{PopError as Empty, PushError as Full};
