//! A small runtime for what waits in the bot, written as code that
//! waits: a task is an `async` block, and its waits are where the
//! `.await`s are.
//!
//! **Who polls a task.** There is no executor of its own. Each part of
//! the bot that waits keeps its tasks and polls them itself, where it
//! advances its state, with a `Mailbox` of its own: `Commands` at the
//! end of its entry points, the scripted handlers inside `next`, the bot
//! where the rest of the startup script goes on. A task is polled with
//! `Waker::noop()`, its owner runs what the task asked of it, and polls
//! again for as long as that made progress (`Mailbox::drive`). Nothing
//! wakes a task: its owner is called in every pass of the main loop.
//!
//! **Nothing of the owner's state is held across a wait.** A task holds
//! no reference to its owner. Where it needs the owner's state it hands
//! the owner a closure, `cx.with(|lent| …).await`, which the owner runs
//! with what it lends at that moment: itself, the grid or the view it
//! was lent, the time. A closure cannot `.await`, so every borrow of the
//! state ends before the next wait.
//!
//! **A wait is ended by a value.** A one-shot `Receiver` ends with the
//! value sent into it, or as unanswered when its `Sender` is dropped; a
//! `Slot` holds one such wait and sends the earlier occupant a value of
//! its own when it is taken again. Time is the owner's clock, which the
//! owner sets to the `now` it was given before it polls: a `sleep` is
//! over once the clock has reached its moment, and `Mailbox::earliest`
//! names the earliest moment any sleep waits for.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

thread_local! {
    /// Counts what makes progress on this thread: a closure queued or
    /// run, a wait that ended, a task that finished. An owner polls
    /// again while it changes.
    static PROGRESS: Cell<u64> = const { Cell::new(0) };
}

fn progressed() {
    PROGRESS.with(|count| count.set(count.get().wrapping_add(1)));
}

fn progress() -> u64 {
    PROGRESS.with(Cell::get)
}

/// What an owner lends the closures of its tasks: a family of types,
/// one for each lifetime of the loan.
pub trait Family: 'static {
    type Lent<'a>;
}

/// A closure a task hands its owner.
type Letter<F> = Box<dyn for<'a, 'b> FnOnce(&'b mut <F as Family>::Lent<'a>)>;

/// What an owner and its tasks share.
struct Shared<F: Family> {
    letters: RefCell<VecDeque<Letter<F>>>,
    /// The owner's time, set before it polls.
    clock: Cell<Instant>,
    /// The moments the sleeps that have not ended wait for, by their
    /// number.
    timers: RefCell<BTreeMap<u64, Instant>>,
    next_timer: Cell<u64>,
    /// How often the owner has driven its tasks.
    calls: Cell<u64>,
}

/// The owner's side: it makes the handles its tasks are given, sets the
/// clock and drives the tasks.
pub struct Mailbox<F: Family> {
    shared: Rc<Shared<F>>,
}

impl<F: Family> Clone for Mailbox<F> {
    fn clone(&self) -> Mailbox<F> {
        Mailbox {
            shared: self.shared.clone(),
        }
    }
}

impl<F: Family> Default for Mailbox<F> {
    fn default() -> Mailbox<F> {
        Mailbox::new()
    }
}

impl<F: Family> Mailbox<F> {
    pub fn new() -> Mailbox<F> {
        Mailbox {
            shared: Rc::new(Shared {
                letters: RefCell::new(VecDeque::new()),
                clock: Cell::new(Instant::now()),
                timers: RefCell::new(BTreeMap::new()),
                next_timer: Cell::new(0),
                calls: Cell::new(0),
            }),
        }
    }

    /// The handle a task of this owner reaches it through.
    pub fn cx(&self) -> Cx<F> {
        Cx {
            shared: self.shared.clone(),
        }
    }

    /// Sets the clock, before the tasks are polled.
    pub fn set_clock(&self, now: Instant) {
        self.shared.clock.set(now);
    }

    /// The clock as it was last set.
    pub fn now(&self) -> Instant {
        self.shared.clock.get()
    }

    /// The earliest moment a sleep of a task of this owner waits for.
    pub fn earliest(&self) -> Option<Instant> {
        self.shared.timers.borrow().values().min().copied()
    }

    /// Polls `tasks`, runs the closures they hand over with `lent`, and
    /// does so again while that made progress. Finished tasks are taken
    /// out. Returns whether anything made progress.
    pub fn drive(&self, tasks: &mut Vec<Task>, lent: &mut F::Lent<'_>) -> bool {
        self.shared.calls.set(self.shared.calls.get() + 1);
        let mut any = false;
        loop {
            let before = progress();
            tasks.retain_mut(|task| !task.poll());
            while let Some(letter) = self.pop() {
                progressed();
                letter(&mut *lent);
            }
            if progress() == before {
                return any;
            }
            any = true;
        }
    }

    /// `drive` for a single task, which is `None` once it has finished.
    pub fn drive_one(&self, task: &mut Option<Task>, lent: &mut F::Lent<'_>) -> bool {
        let mut tasks: Vec<Task> = task.take().into_iter().collect();
        let any = self.drive(&mut tasks, lent);
        *task = tasks.pop();
        any
    }

    fn pop(&self) -> Option<Letter<F>> {
        self.shared.letters.borrow_mut().pop_front()
    }
}

/// A task: a future that its owner polls until it has finished. One that
/// is dropped ends where it was waiting, and takes its sleeps with it.
pub struct Task {
    future: Pin<Box<dyn Future<Output = ()>>>,
}

impl Task {
    pub fn new(future: impl Future<Output = ()> + 'static) -> Task {
        Task { future: Box::pin(future) }
    }

    /// Polls once; whether it has finished.
    fn poll(&mut self) -> bool {
        let mut context = Context::from_waker(Waker::noop());
        match self.future.as_mut().poll(&mut context) {
            Poll::Ready(()) => {
                progressed();
                true
            }
            Poll::Pending => false,
        }
    }
}

/// A task's handle on its owner.
pub struct Cx<F: Family> {
    shared: Rc<Shared<F>>,
}

impl<F: Family> Clone for Cx<F> {
    fn clone(&self) -> Cx<F> {
        Cx {
            shared: self.shared.clone(),
        }
    }
}

impl<F: Family> Cx<F> {
    /// Has the owner run `letter` with what it lends, and gives what that
    /// returns. The closure runs once the task waits, in the order the
    /// task's closures were handed over.
    pub fn with<R: 'static>(&self, letter: impl for<'a, 'b> FnOnce(&'b mut F::Lent<'a>) -> R + 'static) -> Wait<R> {
        let (sender, wait) = oneshot();
        let letter: Letter<F> = Box::new(move |lent| {
            let _ = sender.send(letter(lent));
        });
        self.shared.letters.borrow_mut().push_back(letter);
        progressed();
        wait.map_dropped()
    }

    /// The owner's time, as it was set before this poll.
    pub fn now(&self) -> Instant {
        self.shared.clock.get()
    }

    /// Ends once the owner's clock has reached the time it is now plus
    /// `length`.
    pub fn sleep(&self, length: Duration) -> Sleep<F> {
        let at = self.now() + length;
        let id = self.shared.next_timer.get();
        self.shared.next_timer.set(id + 1);
        self.shared.timers.borrow_mut().insert(id, at);
        Sleep {
            shared: self.shared.clone(),
            id,
            at,
        }
    }
}

impl<F: Family> Cx<F> {
    /// Waits for the owner's next call: what follows runs then, and not
    /// in this one.
    pub fn later(&self) -> impl Future<Output = ()> + use<F> {
        let shared = self.shared.clone();
        let mut call = None;
        std::future::poll_fn(move |_| {
            let now = shared.calls.get();
            match *call.get_or_insert(now) == now {
                true => Poll::Pending,
                false => {
                    progressed();
                    Poll::Ready(())
                }
            }
        })
    }
}

/// A wait for the owner's clock to reach a moment.
pub struct Sleep<F: Family> {
    shared: Rc<Shared<F>>,
    id: u64,
    at: Instant,
}

impl<F: Family> Sleep<F> {
    /// The moment it ends at.
    pub fn at(&self) -> Instant {
        self.at
    }
}

impl<F: Family> Future for Sleep<F> {
    type Output = ();

    fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
        if self.shared.clock.get() < self.at {
            return Poll::Pending;
        }
        if self.shared.timers.borrow_mut().remove(&self.id).is_some() {
            progressed();
        }
        Poll::Ready(())
    }
}

impl<F: Family> Drop for Sleep<F> {
    fn drop(&mut self) {
        self.shared.timers.borrow_mut().remove(&self.id);
    }
}

/// The state of a one-shot wait.
struct OneShot<T> {
    value: Option<T>,
    /// The sender is gone: no value comes any more.
    closed: bool,
}

/// What ends a one-shot wait.
pub struct Sender<T> {
    shared: Rc<RefCell<OneShot<T>>>,
}

/// A one-shot wait: ends with `Some` of the value sent, or with `None`
/// once the sender is dropped without one.
pub struct Receiver<T> {
    shared: Rc<RefCell<OneShot<T>>>,
}

/// A one-shot wait and what ends it.
pub fn oneshot<T>() -> (Sender<T>, Receiver<T>) {
    let shared = Rc::new(RefCell::new(OneShot {
        value: None,
        closed: false,
    }));
    (Sender { shared: shared.clone() }, Receiver { shared })
}

impl<T> Sender<T> {
    /// Ends the wait with `value`. Gives it back when nobody waits any
    /// more.
    pub fn send(self, value: T) -> Result<(), T> {
        if Rc::strong_count(&self.shared) < 2 {
            return Err(value);
        }
        self.shared.borrow_mut().value = Some(value);
        progressed();
        Ok(())
    }
}

impl<T> Drop for Sender<T> {
    fn drop(&mut self) {
        let mut state = self.shared.borrow_mut();
        if !state.closed {
            state.closed = true;
            if state.value.is_none() {
                progressed();
            }
        }
    }
}

impl<T> Receiver<T> {
    /// The value, once there is one: `Some(Some(value))`, `Some(None)`
    /// when none will come, `None` while the wait goes on.
    pub fn try_take(&mut self) -> Option<Option<T>> {
        let mut state = self.shared.borrow_mut();
        match state.value.take() {
            Some(value) => Some(Some(value)),
            None if state.closed => Some(None),
            None => None,
        }
    }

    /// The wait as one for a value that is always sent: a dropped
    /// sender is a bug of the runtime's, not an answer.
    fn map_dropped(self) -> Wait<T> {
        Wait { receiver: self }
    }
}

impl<T> Future for Receiver<T> {
    type Output = Option<T>;

    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<T>> {
        match self.try_take() {
            Some(outcome) => {
                progressed();
                Poll::Ready(outcome)
            }
            None => Poll::Pending,
        }
    }
}

/// The result of a closure an owner runs for a task.
pub struct Wait<T> {
    receiver: Receiver<T>,
}

impl<T> Future for Wait<T> {
    type Output = T;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<T> {
        match Pin::new(&mut self.receiver).poll(context) {
            Poll::Ready(Some(value)) => Poll::Ready(value),
            // The owner drops a closure only with the task itself.
            Poll::Ready(None) => Poll::Pending,
            Poll::Pending => Poll::Pending,
        }
    }
}

/// A place for one wait at a time, with what its owner keeps beside it:
/// a newer wait takes the place, and the one that held it is ended with
/// the value given for that.
pub struct Slot<T, M> {
    held: Option<(Sender<T>, M)>,
}

impl<T, M> Default for Slot<T, M> {
    fn default() -> Slot<T, M> {
        Slot { held: None }
    }
}

impl<T, M> Slot<T, M> {
    /// Takes the place for a new wait, marked `mark`; whoever held it is
    /// sent `superseded`.
    pub fn take(&mut self, mark: M, superseded: T) -> Receiver<T> {
        if let Some((earlier, _)) = self.held.take() {
            let _ = earlier.send(superseded);
        }
        let (sender, receiver) = oneshot();
        self.held = Some((sender, mark));
        progressed();
        receiver
    }

    /// Ends the wait that holds the place with `value`, and gives its
    /// mark. Nothing happens when none does.
    pub fn send(&mut self, value: T) -> Option<M> {
        let (sender, mark) = self.held.take()?;
        let _ = sender.send(value);
        Some(mark)
    }

    /// The mark of the wait that holds the place.
    pub fn mark(&self) -> Option<&M> {
        self.held.as_ref().map(|(_, mark)| mark)
    }
}

/// Ends once `poll` gives a value: a wait on something that wakes
/// nobody, such as a `std::sync::mpsc` receiver read with `try_recv`.
pub fn ready<T>(mut poll: impl FnMut() -> Option<T>) -> impl Future<Output = T> {
    std::future::poll_fn(move |_| match poll() {
        Some(value) => {
            progressed();
            Poll::Ready(value)
        }
        None => Poll::Pending,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An owner for the tests: a list of what its tasks did, and a
    /// number they read and change.
    #[derive(Default)]
    struct Owner {
        done: Vec<String>,
        count: u32,
    }

    struct ForOwner;

    impl Family for ForOwner {
        type Lent<'a> = &'a mut Owner;
    }

    fn drive(mailbox: &Mailbox<ForOwner>, tasks: &mut Vec<Task>, owner: &mut Owner) -> bool {
        let mut lent = owner;
        mailbox.drive(tasks, &mut lent)
    }

    #[test]
    fn a_task_that_asks_twice_between_two_waits_finishes_within_one_call() {
        let mailbox = Mailbox::<ForOwner>::new();
        let cx = mailbox.cx();
        let mut owner = Owner {
            count: 1,
            ..Owner::default()
        };
        let (end, wait) = oneshot::<u32>();
        let mut tasks = vec![Task::new(async move {
            let first = cx.with(|owner| owner.count).await;
            let second = cx
                .with(move |owner| {
                    owner.count += first;
                    owner.count
                })
                .await;
            cx.with(move |owner| owner.done.push(format!("asked twice: {second}"))).await;
            let value = wait.await;
            cx.with(move |owner| owner.done.push(format!("then {value:?}"))).await;
        })];
        assert!(drive(&mailbox, &mut tasks, &mut owner));
        assert_eq!(owner.done, ["asked twice: 2"]);
        assert_eq!(tasks.len(), 1);
        // Waiting, it makes no progress.
        assert!(!drive(&mailbox, &mut tasks, &mut owner));
        end.send(7).unwrap();
        assert!(drive(&mailbox, &mut tasks, &mut owner));
        assert_eq!(owner.done, ["asked twice: 2", "then Some(7)"]);
        // Finished, it is taken out and not polled again.
        assert!(tasks.is_empty());
        assert!(!drive(&mailbox, &mut tasks, &mut owner));
    }

    #[test]
    fn closures_run_in_the_order_they_were_handed_over() {
        let mailbox = Mailbox::<ForOwner>::new();
        let mut owner = Owner::default();
        let mut tasks = Vec::new();
        for name in ["a", "b"] {
            let cx = mailbox.cx();
            tasks.push(Task::new(async move {
                let first = cx.with(move |owner| owner.done.push(format!("{name}1")));
                let second = cx.with(move |owner| owner.done.push(format!("{name}2")));
                first.await;
                second.await;
                cx.with(move |owner| owner.done.push(format!("{name}3"))).await;
            }));
        }
        assert!(drive(&mailbox, &mut tasks, &mut owner));
        assert_eq!(owner.done, ["a1", "a2", "b1", "b2", "a3", "b3"]);
        assert!(tasks.is_empty());
    }

    #[test]
    fn a_task_that_waits_reports_no_progress() {
        let mailbox = Mailbox::<ForOwner>::new();
        let mut owner = Owner::default();
        let (_end, wait) = oneshot::<()>();
        let mut task = Some(Task::new(async move {
            wait.await;
        }));
        let mut lent = &mut owner;
        assert!(!mailbox.drive_one(&mut task, &mut lent));
        assert!(task.is_some());
        assert!(!mailbox.drive_one(&mut task, &mut lent));
    }

    #[test]
    fn a_finished_task_is_not_polled_again() {
        let mailbox = Mailbox::<ForOwner>::new();
        let cx = mailbox.cx();
        let mut owner = Owner::default();
        let polls = Rc::new(Cell::new(0));
        let counted = polls.clone();
        let mut task = Some(Task::new(std::future::poll_fn(move |_| {
            counted.set(counted.get() + 1);
            Poll::Ready(())
        })));
        let mut lent = &mut owner;
        assert!(mailbox.drive_one(&mut task, &mut lent));
        assert!(task.is_none());
        assert!(!mailbox.drive_one(&mut task, &mut lent));
        assert_eq!(polls.get(), 1);
        drop(cx);
    }

    #[test]
    fn a_value_sent_ends_the_wait_and_a_dropped_sender_ends_it_unanswered() {
        let (end, mut wait) = oneshot::<&str>();
        assert_eq!(wait.try_take(), None);
        end.send("seated").unwrap();
        assert_eq!(wait.try_take(), Some(Some("seated")));
        let (end, mut wait) = oneshot::<&str>();
        drop(end);
        assert_eq!(wait.try_take(), Some(None));
        // Nobody waits any more: the value comes back.
        let (end, wait) = oneshot::<&str>();
        drop(wait);
        assert_eq!(end.send("late"), Err("late"));
    }

    #[test]
    fn taking_a_slot_sends_superseded_to_whoever_held_it() {
        let mut slot = Slot::<&str, u8>::default();
        let mut first = slot.take(1, "superseded");
        assert_eq!(slot.mark(), Some(&1));
        assert_eq!(first.try_take(), None);
        let mut second = slot.take(2, "superseded");
        assert_eq!(first.try_take(), Some(Some("superseded")));
        assert_eq!(slot.mark(), Some(&2));
        assert_eq!(slot.send("arrived"), Some(2));
        assert_eq!(second.try_take(), Some(Some("arrived")));
        assert_eq!(slot.mark(), None);
    }

    #[test]
    fn a_value_sent_into_a_slot_nobody_holds_is_dropped() {
        let mut slot = Slot::<String, u8>::default();
        assert_eq!(slot.send("arrived".to_string()), None);
        // Nor does one whose waiter is gone mind.
        drop(slot.take(1, "superseded".to_string()));
        assert_eq!(slot.send("arrived".to_string()), Some(1));
    }

    fn sleeper(mailbox: &Mailbox<ForOwner>, length: Duration, name: &'static str) -> Task {
        let cx = mailbox.cx();
        Task::new(async move {
            cx.sleep(length).await;
            cx.with(move |owner| owner.done.push(name.to_string())).await;
        })
    }

    #[test]
    fn a_sleep_ends_when_the_clock_has_reached_its_moment() {
        let mailbox = Mailbox::<ForOwner>::new();
        let mut owner = Owner::default();
        let start = Instant::now();
        mailbox.set_clock(start);
        let mut tasks = vec![sleeper(&mailbox, Duration::from_secs(5), "woke")];
        assert!(!drive(&mailbox, &mut tasks, &mut owner));
        assert_eq!(mailbox.earliest(), Some(start + Duration::from_secs(5)));
        mailbox.set_clock(start + Duration::from_secs(5) - Duration::from_millis(1));
        assert!(!drive(&mailbox, &mut tasks, &mut owner));
        assert!(owner.done.is_empty());
        mailbox.set_clock(start + Duration::from_secs(5));
        assert!(drive(&mailbox, &mut tasks, &mut owner));
        assert_eq!(owner.done, ["woke"]);
        assert_eq!(mailbox.earliest(), None);
    }

    #[test]
    fn the_earliest_moment_is_named_and_dropped_tasks_take_theirs_along() {
        let mailbox = Mailbox::<ForOwner>::new();
        let mut owner = Owner::default();
        let start = Instant::now();
        mailbox.set_clock(start);
        let mut tasks: Vec<Task> = [7, 3, 5]
            .map(|seconds| sleeper(&mailbox, Duration::from_secs(seconds), "woke"))
            .into();
        assert!(!drive(&mailbox, &mut tasks, &mut owner));
        assert_eq!(mailbox.earliest(), Some(start + Duration::from_secs(3)));
        tasks.remove(1);
        assert_eq!(mailbox.earliest(), Some(start + Duration::from_secs(5)));
        tasks.clear();
        assert_eq!(mailbox.earliest(), None);
    }

    #[test]
    fn a_sleep_of_no_time_ends_at_the_first_poll() {
        let mailbox = Mailbox::<ForOwner>::new();
        let mut owner = Owner::default();
        mailbox.set_clock(Instant::now());
        let mut tasks = vec![sleeper(&mailbox, Duration::ZERO, "at once")];
        assert!(drive(&mailbox, &mut tasks, &mut owner));
        assert_eq!(owner.done, ["at once"]);
        assert!(tasks.is_empty());
        assert_eq!(mailbox.earliest(), None);
    }

    #[test]
    fn later_ends_at_the_next_call_of_the_owner() {
        let mailbox = Mailbox::<ForOwner>::new();
        let cx = mailbox.cx();
        let mut owner = Owner::default();
        let mut tasks = vec![Task::new(async move {
            cx.with(|owner| owner.done.push("before".to_string())).await;
            cx.later().await;
            cx.with(|owner| owner.done.push("after".to_string())).await;
        })];
        assert!(drive(&mailbox, &mut tasks, &mut owner));
        assert_eq!(owner.done, ["before"]);
        assert!(drive(&mailbox, &mut tasks, &mut owner));
        assert_eq!(owner.done, ["before", "after"]);
    }
}
