use std::collections::VecDeque;

use xyn_protocol::Command;

use crate::project::Project;

const LIMIT: usize = 16;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Gesture {
    Gain {
        id: String,
        track: String,
    },
    Parameter {
        id: String,
        track: String,
        instance: String,
        parameter: String,
    },
}

impl Gesture {
    pub(crate) fn from_command(command: &Command) -> Option<Self> {
        match command {
            Command::TrackSet(args) => Some(Self::Gain {
                id: args.gesture_id.clone()?,
                track: args.track_id.clone(),
            }),
            Command::FxSetParam(args) => Some(Self::Parameter {
                id: args.gesture_id.clone()?,
                track: args.track_id.clone(),
                instance: args.instance_id.clone(),
                parameter: args.parameter_id.clone(),
            }),
            _ => None,
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct History {
    undo: VecDeque<Project>,
    redo: Vec<Project>,
    gesture: Option<Gesture>,
}

impl History {
    pub(crate) fn depth(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }

    pub(crate) fn target(&self, undo: bool) -> Option<&Project> {
        if undo {
            self.undo.back()
        } else {
            self.redo.last()
        }
    }

    /// O(1) stack operations, plus O(project size) for each evicted or discarded snapshot.
    pub(crate) fn record(&mut self, before: Project, gesture: Option<Gesture>) {
        self.redo.clear();
        if gesture.is_none() || gesture != self.gesture {
            if self.undo.len() == LIMIT {
                self.undo.pop_front();
            }
            self.undo.push_back(before);
        }
        self.gesture = gesture;
    }

    /// O(1) ownership transfers after the adapter accepts the target.
    pub(crate) fn apply(&mut self, undo: bool, current: &mut Project) {
        self.gesture = None;
        if undo {
            let target = self.undo.pop_back().expect("validated undo target");
            self.redo.push(std::mem::replace(current, target));
        } else {
            let target = self.redo.pop().expect("validated redo target");
            self.undo.push_back(std::mem::replace(current, target));
        }
    }
}
