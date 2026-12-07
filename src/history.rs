//! Undo and redo of diagram edits, as snapshots.
//!
//! The app never records commands: once per frame, when nothing is being dragged or typed,
//! it hands the current diagram to [`History::commit`], which keeps the previous one if
//! they differ. So a drag is one step, a value typed in the properties panel is one
//! step, and every way of editing (canvas, menus, shortcuts) is covered without extra code.
//! Pings, ARP caches and MAC tables are simulation state, not doclogy: they are not undone.

use crate::model::Diagram;

/// Steps kept; older ones are dropped.
const LIMIT: usize = 100;

pub struct History {
    undo: Vec<Diagram>,
    redo: Vec<Diagram>,
    /// The doclogy as of the last committed step.
    committed: Diagram,
}

impl History {
    pub fn new(doc: &Diagram) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            committed: doc.clone(),
        }
    }

    /// Forget everything: a file was opened or a new one started.
    pub fn reset(&mut self, doc: &Diagram) {
        *self = Self::new(doc);
    }

    /// Records `doc` as a new step if it differs from the last one. Returns true when it did.
    pub fn commit(&mut self, doc: &Diagram) -> bool {
        if *doc == self.committed {
            return false;
        }
        let previous = std::mem::replace(&mut self.committed, doc.clone());
        self.undo.push(previous);
        if self.undo.len() > LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
        true
    }

    pub fn can_undo(&self, current: &Diagram) -> bool {
        !self.undo.is_empty() || *current != self.committed
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// The doclogy before the last step (an edit still in progress counts as a step).
    pub fn undo(&mut self, current: &Diagram) -> Option<Diagram> {
        self.commit(current);
        let previous = self.undo.pop()?;
        let now = std::mem::replace(&mut self.committed, previous.clone());
        self.redo.push(now);
        Some(previous)
    }

    /// The doclogy the last undo went back from.
    pub fn redo(&mut self, current: &Diagram) -> Option<Diagram> {
        if *current != self.committed {
            // Edited since the undo: that edit is the newest step, nothing to redo.
            self.commit(current);
            return None;
        }
        let next = self.redo.pop()?;
        let now = std::mem::replace(&mut self.committed, next.clone());
        self.undo.push(now);
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Kind;

    #[test]
    fn undo_then_redo_gives_back_the_same_diagram() {
        let mut d = Diagram::default();
        let mut h = History::new(&d);
        d.add_node(Kind::Server, [0, 0]);
        h.commit(&d);
        let one = d.clone();
        let back = h.undo(&d).unwrap();
        assert_eq!(back, Diagram::default());
        assert_eq!(h.redo(&back).unwrap(), one);
    }
}
