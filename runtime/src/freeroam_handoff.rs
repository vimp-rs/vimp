#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StoryHandoff {
    done: bool,
}

impl StoryHandoff {
    pub fn after_scan(&mut self, total_ended: i32, restore: impl FnOnce()) -> bool {
        if self.done || total_ended == 0 {
            return false;
        }
        self.done = true;
        restore();
        true
    }

    pub fn done(&self) -> bool {
        self.done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_once_on_first_ended_story_thread() {
        let mut handoff = StoryHandoff::default();
        let mut restores = 0;
        let mut script_cam_rendering = true;
        for _ in 0..60 {
            handoff.after_scan(0, || {
                restores += 1;
                script_cam_rendering = false;
            });
        }
        assert!(script_cam_rendering && restores == 0);
        handoff.after_scan(2, || {
            restores += 1;
            script_cam_rendering = false;
        });
        assert!(!script_cam_rendering && restores == 1);
        script_cam_rendering = true;
        for frame in 0..600 {
            handoff.after_scan(2 + frame / 60, || {
                restores += 1;
                script_cam_rendering = false;
            });
            assert!(script_cam_rendering && restores == 1);
        }
        let mut next_session = StoryHandoff::default();
        next_session.after_scan(1, || {
            restores += 1;
            script_cam_rendering = false;
        });
        assert!(!script_cam_rendering && restores == 2);
    }
}
