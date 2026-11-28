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
    pub fn process_one(&mut self, apply: impl FnOnce(C) -> A) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_ack_queue_preserves_pending_command() {
        let (mut control, mut audio) = channel::<u32, u32>(1.try_into().unwrap());
        control.commands.push(4).unwrap();
        assert_eq!(control.commands.push(5), Err(Full::Full(5)));
        assert!(audio.process_one(|command| command * 2));
        control.commands.push(5).unwrap();
        assert!(!audio.process_one(|_| panic!("ack queue is full")));
        assert_eq!(control.acknowledgments.pop(), Ok(8));
        assert!(audio.process_one(|command| command * 2));
        assert_eq!(control.acknowledgments.pop(), Ok(10));
        assert_eq!(control.acknowledgments.pop(), Err(Empty::Empty));
    }
}
