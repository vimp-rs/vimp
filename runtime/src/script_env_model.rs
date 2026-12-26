use crate::player_model::{self, PlayerModel};

pub fn ask_player_model(state: &mut PlayerModel, model: u64) -> i32 {
    player_model::ask_player_model(state, model)
}

pub fn player_model_state(state: &PlayerModel) -> i32 {
    player_model::player_model_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ask_player_model_accepts_only_once_until_request_clears() {
        let mut st = PlayerModel::new();
        assert_eq!(ask_player_model(&mut st, 0), 0);
        assert_eq!(ask_player_model(&mut st, 0x1234), 1);
        assert_eq!(ask_player_model(&mut st, 0x5678), 0);
        assert_eq!(st.ask.model, 0x1234);
        assert_eq!(st.ask.state, 1);
    }

    #[test]
    fn player_model_state_reports_in_progress_over_last_result() {
        let mut st = PlayerModel::new();
        assert_eq!(player_model_state(&st), 0);
        st.last = 2;
        assert_eq!(player_model_state(&st), 2);
        st.ask.state = 1;
        assert_eq!(player_model_state(&st), 1);
        st.ask.state = 0;
        st.last = -1;
        assert_eq!(player_model_state(&st), -1);
    }
}
