use crate::timeline::Project;

/// Snapshot-backed Undo/Redo command history with bounded depth and human-readable labels.
#[derive(Debug, Clone)]
pub struct CommandHistory {
    undo_stack: Vec<(String, Project)>,
    redo_stack: Vec<(String, Project)>,
    max_entries: usize,
    dirty: bool,
}

impl Default for CommandHistory {
    fn default() -> Self {
        Self::new(128)
    }
}

impl CommandHistory {
    pub fn new(max_entries: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_entries: max_entries.max(8),
            dirty: false,
        }
    }

    /// Records the pre-edit state before mutating `project`.
    pub fn record(&mut self, label: impl Into<String>, before: &Project) {
        if self.undo_stack.len() >= self.max_entries {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push((label.into(), before.clone()));
        self.redo_stack.clear();
        self.dirty = true;
    }

    /// Executes a transactional edit closure: snapshots `project`, runs `f`, and commits the
    /// undo entry only if `f` returns `true`.
    pub fn execute<F>(&mut self, label: impl Into<String>, project: &mut Project, f: F) -> bool
    where
        F: FnOnce(&mut Project) -> bool,
    {
        let snapshot = project.clone();
        if f(project) {
            self.record(label, &snapshot);
            true
        } else {
            false
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.undo_stack.last().map(|(l, _)| l.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.redo_stack.last().map(|(l, _)| l.as_str())
    }

    pub fn undo(&mut self, current: &mut Project) -> Option<String> {
        let (label, prev) = self.undo_stack.pop()?;
        let redo_snapshot = std::mem::replace(current, prev);
        self.redo_stack.push((label.clone(), redo_snapshot));
        self.dirty = true;
        Some(label)
    }

    pub fn redo(&mut self, current: &mut Project) -> Option<String> {
        let (label, next) = self.redo_stack.pop()?;
        let undo_snapshot = std::mem::replace(current, next);
        self.undo_stack.push((label.clone(), undo_snapshot));
        self.dirty = true;
        Some(label)
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn mark_saved(&mut self) {
        self.dirty = false;
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.dirty = false;
    }
}
