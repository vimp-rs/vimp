pub fn valid(factor: f32) -> bool {
    factor.is_finite() && (0.1..=4.0).contains(&factor)
}

pub fn compute(
    width: f32,
    height: f32,
    normalizers: &[f32; 4],
    factor: f32,
) -> Option<[f32; 2]> {
    if !valid(factor)
        || !width.is_finite()
        || !height.is_finite()
        || width <= 0.0
        || height <= 0.0
    {
        return None;
    }
    for &v in normalizers {
        if !v.is_finite() || v <= 0.0 {
            return None;
        }
    }
    let inv = 1.0f32 / width.max(height);
    let normal = (normalizers[0] * inv).min(normalizers[1]) * factor;
    let alternate = (normalizers[2] * inv).min(normalizers[3]) * factor;
    if !normal.is_finite() || !alternate.is_finite() || normal <= 0.0 || alternate <= 0.0 {
        return None;
    }
    Some([normal, alternate])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_bounds_and_values() {
        assert!(valid(0.1) && valid(4.0) && valid(1.0));
        assert!(!valid(0.09) && !valid(4.01) && !valid(f32::NAN) && !valid(f32::INFINITY) && !valid(-1.0));

        let norm = [1.0f32, 2.0, 3.0, 0.5];
        assert_eq!(compute(100.0, 50.0, &norm, 1.0), Some([0.01, 0.03]));
        assert_eq!(compute(100.0, 50.0, &norm, 2.0), Some([0.02, 0.06]));
        assert_eq!(compute(50.0, 200.0, &[100.0, 2.0, 1.0, 0.04], 1.0), Some([0.5, 0.005]));
        assert_eq!(compute(100.0, 50.0, &norm, 0.05), None);
        assert_eq!(compute(0.0, 50.0, &norm, 1.0), None);
        assert_eq!(compute(100.0, -1.0, &norm, 1.0), None);
        assert_eq!(compute(f32::NAN, 50.0, &norm, 1.0), None);
        assert_eq!(compute(100.0, 50.0, &[0.0, 2.0, 3.0, 0.5], 1.0), None);
        assert_eq!(compute(100.0, 50.0, &[1.0, f32::NAN, 3.0, 0.5], 1.0), None);
        assert_eq!(compute(100.0, 50.0, &[1.0, 2.0, 3.0, -0.5], 1.0), None);
        assert_eq!(compute(100.0, 50.0, &norm, f32::NAN), None);
    }
}
