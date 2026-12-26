use crate::slowmo;

pub fn set_idle_cam_enabled(state: &mut slowmo::State, resource: &str, enabled: bool) {
    state.set_idle_cam_enabled(resource, enabled);
}

pub fn is_idle_cam_enabled(state: &slowmo::State) -> bool {
    state.is_idle_cam_enabled()
}

pub fn idle_cam_resource_stopped(state: &mut slowmo::State, resource: &str) {
    state.resource_stopped(resource);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_cam_off_by_default_and_owner_can_enable() {
        let mut st = slowmo::State::new();
        assert!(!is_idle_cam_enabled(&st));
        set_idle_cam_enabled(&mut st, "res-a", true);
        assert!(is_idle_cam_enabled(&st));
        assert_eq!(st.idle_cam_owner, "res-a");
    }

    #[test]
    fn another_resource_enables_replaces_owner_and_disable_clears_owner() {
        let mut st = slowmo::State::new();
        set_idle_cam_enabled(&mut st, "res-a", true);
        set_idle_cam_enabled(&mut st, "res-b", true);
        assert_eq!(st.idle_cam_owner, "res-b");
        set_idle_cam_enabled(&mut st, "res-a", false);
        assert!(!is_idle_cam_enabled(&st));
        assert_eq!(st.idle_cam_owner, "");
    }

    #[test]
    fn stopping_owner_disables_and_other_resource_leaves_it_alone() {
        let mut st = slowmo::State::new();
        set_idle_cam_enabled(&mut st, "res-a", true);
        idle_cam_resource_stopped(&mut st, "res-b");
        assert!(is_idle_cam_enabled(&st));
        assert_eq!(st.idle_cam_owner, "res-a");
        idle_cam_resource_stopped(&mut st, "res-a");
        assert!(!is_idle_cam_enabled(&st));
        assert_eq!(st.idle_cam_owner, "");
    }

    #[test]
    fn stopping_with_idle_cam_off_changes_nothing() {
        let mut st = slowmo::State::new();
        idle_cam_resource_stopped(&mut st, "res-a");
        assert!(!is_idle_cam_enabled(&st));
        assert_eq!(st.idle_cam_owner, "");
    }
}
