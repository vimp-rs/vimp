#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum For {
    Client,
    List,
}

pub fn kept(capacity: u32, who: For) -> u32 {
    match who {
        For::List => capacity / 2,
        For::Client => capacity / 4,
    }
}

pub fn room(capacity: u32, used: u32, who: For) -> u32 {
    if capacity == 0 || used > capacity {
        return 0;
    }
    let left = capacity - used;
    let keep = kept(capacity, who);
    if left > keep {
        left - keep
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_reserves_the_game_share_for_client_work() {
        assert_eq!(room(0, 0, For::Client), 0);
        assert_eq!(room(1000, 1001, For::Client), 0);
        assert_eq!(room(1000, 0, For::Client), 750);
        assert_eq!(room(1000, 749, For::Client), 1);
        assert_eq!(room(1000, 750, For::Client), 0);
        assert_eq!(room(1000, 1000, For::Client), 0);
        assert_eq!(room(u32::MAX, u32::MAX, For::Client), 0);
    }

    #[test]
    fn list_work_stops_at_half_while_client_work_continues() {
        assert_eq!(room(1000, 499, For::List), 1);
        assert_eq!(room(1000, 500, For::List), 0);
        assert_eq!(room(1000, 500, For::Client), 250);
    }

    #[test]
    fn repeated_asking_never_takes_the_game_share() {
        let mut used = 300u32;
        for _ in 0..5000 {
            if room(1000, used, For::Client) > 0 {
                used += 1;
            }
        }
        assert_eq!(used, 750);
        used -= 10;
        assert_eq!(room(1000, used, For::Client), 10);
        assert_eq!(kept(1000, For::Client), 250);
        assert_eq!(kept(1000, For::List), 500);
    }
}
