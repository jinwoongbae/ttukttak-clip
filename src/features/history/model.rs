//! 되돌리기·다시 하기: whole copies of the project, taken when an edit is
//! finished (the mouse let go, the text box left).

use crate::entities::project::model::Project;

const LIMIT: usize = 200;

pub struct History {
    undo: Vec<Project>,
    redo: Vec<Project>,
    /// The project as of the last finished edit.
    last: Project,
}

impl History {
    pub fn new(p: &Project) -> Self {
        History { undo: Vec::new(), redo: Vec::new(), last: p.clone() }
    }

    /// Records the edit if the project changed. Returns whether it did.
    pub fn commit(&mut self, p: &Project) -> bool {
        if *p == self.last {
            return false;
        }
        self.undo.push(std::mem::replace(&mut self.last, p.clone()));
        if self.undo.len() > LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
        true
    }

    pub fn undo(&mut self, p: &mut Project) -> bool {
        self.commit(p);
        let Some(prev) = self.undo.pop() else { return false };
        self.redo.push(std::mem::replace(&mut self.last, prev.clone()));
        *p = prev;
        true
    }

    pub fn redo(&mut self, p: &mut Project) -> bool {
        let Some(next) = self.redo.pop() else { return false };
        self.undo.push(std::mem::replace(&mut self.last, next.clone()));
        *p = next;
        true
    }

    pub fn can_undo(&self, p: &Project) -> bool {
        !self.undo.is_empty() || *p != self.last
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo_walk_the_edits() {
        let mut p = Project::new();
        let mut h = History::new(&p);
        p.width = 100;
        h.commit(&p);
        p.width = 200;
        // Not yet committed: undo takes it in first.
        assert!(h.undo(&mut p));
        assert_eq!(p.width, 100);
        assert!(h.undo(&mut p));
        assert_eq!(p.width, 1920);
        assert!(!h.undo(&mut p));
        assert!(h.redo(&mut p));
        assert!(h.redo(&mut p));
        assert_eq!(p.width, 200);
    }
}
