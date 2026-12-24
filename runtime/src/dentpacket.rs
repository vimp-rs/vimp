pub const K_BUILD: u32 = 1794606036;
pub const K_INCOMPATIBLE_TOPOLOGY: &str = "incompatible topology";
pub const K_MAX_GROUPS: usize = 256;
pub const K_MAX_POINTS: usize = 2048;
pub const K_MAX_DESCRIPTORS: usize = 4096;
pub const K_MAX_DEFORMATION: usize = 8 + 24 + 256 * 2 + 2048 * 12;
pub const K_DESCRIPTOR_BYTES: usize = 22;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub unused: f32,
}

pub fn valid_point(p: &Point) -> bool {
    p.x.is_finite()
        && p.y.is_finite()
        && p.z.is_finite()
        && p.x.abs() <= 64.0
        && p.y.abs() <= 64.0
        && p.z.abs() <= 64.0
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shape {
    pub groups: Vec<u16>,
    pub points: Vec<Point>,
}

pub fn decode(bytes: &[u8], model: u64, shape: &mut Shape) -> Result<(), &'static str> {
    if bytes.len() < 24 || &bytes[..4] != b"VDF1" {
        return Err("bad format");
    }
    let build = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let key = u64::from_le_bytes([
        bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
    ]);
    let groups = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let count = u32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if build != K_BUILD || key == 0 || key != model {
        return Err("wrong model or build");
    }
    if (groups == 0) != (count == 0)
        || groups as usize > K_MAX_GROUPS
        || count as usize > K_MAX_POINTS
        || bytes.len() != 24 + groups as usize * 2 + count as usize * 12
    {
        return Err("invalid shape size");
    }
    let g = groups as usize;
    let n = count as usize;
    shape.groups = Vec::with_capacity(g);
    for i in 0..g {
        let at = 24 + i * 2;
        shape
            .groups
            .push(u16::from_le_bytes([bytes[at], bytes[at + 1]]));
    }
    for i in 0..g {
        if shape.groups[i] as usize >= K_MAX_DESCRIPTORS
            || (i > 0 && shape.groups[i] <= shape.groups[i - 1])
        {
            return Err("invalid group");
        }
    }
    shape.points = Vec::with_capacity(n);
    let base = 24 + g * 2;
    for i in 0..n {
        let at = base + i * 12;
        let mut p = Point {
            x: f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]),
            y: f32::from_le_bytes([bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]]),
            z: f32::from_le_bytes([bytes[at + 8], bytes[at + 9], bytes[at + 10], bytes[at + 11]]),
            unused: 0.0,
        };
        if !valid_point(&p) {
            return Err("invalid coordinate");
        }
        p.unused = p.x;
        shape.points.push(p);
    }
    Ok(())
}

pub fn compatible(
    shape: &Shape,
    descriptors: &[u8],
    count: usize,
    live_count: u32,
) -> bool {
    if count == 0
        || count > K_MAX_DESCRIPTORS
        || shape.groups.is_empty()
        || shape.points.is_empty()
        || descriptors.len() < count * K_DESCRIPTOR_BYTES
    {
        return false;
    }
    let mut index = 0usize;
    let mut points = 0usize;
    for i in 0..count {
        let row = &descriptors[i * K_DESCRIPTOR_BYTES..(i + 1) * K_DESCRIPTOR_BYTES];
        if row[0] & 4 == 0 {
            continue;
        }
        if index >= shape.groups.len() || shape.groups[index] as usize != i {
            return false;
        }
        index += 1;
        let length = u16::from_le_bytes([row[4], row[5]]);
        let start = u16::from_le_bytes([row[6], row[7]]);
        if start as u32 > live_count || length as u32 > live_count - start as u32 {
            return false;
        }
        if length as usize > shape.points.len() - points {
            return false;
        }
        points += length as usize;
    }
    index == shape.groups.len() && points == shape.points.len()
}

pub fn next_version(version: u32) -> u32 {
    if version == u32::MAX {
        1
    } else {
        version + 1
    }
}

pub fn deformation(net: u16, epoch: u16, revision: u32, shape: &[u8]) -> Vec<u8> {
    let mut data = Vec::with_capacity(8 + shape.len());
    data.extend_from_slice(&net.to_le_bytes());
    data.extend_from_slice(&epoch.to_le_bytes());
    data.extend_from_slice(&revision.to_le_bytes());
    data.extend_from_slice(shape);
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    const K_MODEL: u64 = 0x1234567887654321;

    fn make_shape(x: f32, model: u64) -> Vec<u8> {
        let count: u32 = if x != 0.0 { 1 } else { 0 };
        let mut s = vec![0u8; 24];
        s[0..4].copy_from_slice(b"VDF1");
        s[4..8].copy_from_slice(&K_BUILD.to_le_bytes());
        s[8..16].copy_from_slice(&model.to_le_bytes());
        s[16..20].copy_from_slice(&count.to_le_bytes());
        s[20..24].copy_from_slice(&count.to_le_bytes());
        if count != 0 {
            s.resize(38, 0);
            s[26..30].copy_from_slice(&x.to_le_bytes());
        }
        s
    }

    #[test]
    fn decode_checks_header_groups_and_points() {
        let mut shape = Shape::default();
        assert_eq!(decode(&make_shape(0.0, K_MODEL), K_MODEL, &mut shape), Ok(()));
        assert!(shape.groups.is_empty() && shape.points.is_empty());

        let a = make_shape(1.5, K_MODEL);
        assert_eq!(decode(&a, K_MODEL, &mut shape), Ok(()));
        assert!(shape.groups == vec![0] && shape.points.len() == 1);
        assert!(shape.points[0].x == 1.5 && shape.points[0].unused == 1.5);

        let mut bad = make_shape(1.0, K_MODEL);
        bad[0] = b'X';
        assert_eq!(decode(&bad, K_MODEL, &mut shape), Err("bad format"));
        assert_eq!(decode(&a[..23], K_MODEL, &mut shape), Err("bad format"));
        assert_eq!(decode(&a, K_MODEL + 1, &mut shape), Err("wrong model or build"));
        let mut wrong_build = a.clone();
        wrong_build[4] ^= 1;
        assert_eq!(decode(&wrong_build, K_MODEL, &mut shape), Err("wrong model or build"));
        let mut zero_key = a.clone();
        zero_key[8..16].copy_from_slice(&0u64.to_le_bytes());
        assert_eq!(decode(&zero_key, 0, &mut shape), Err("wrong model or build"));
        let mut cut = a.clone();
        cut.pop();
        assert_eq!(decode(&cut, K_MODEL, &mut shape), Err("invalid shape size"));
        assert_eq!(
            decode(&make_shape(f32::INFINITY, K_MODEL), K_MODEL, &mut shape),
            Err("invalid coordinate")
        );
        let mut over = a.clone();
        over[26..30].copy_from_slice(&65.0f32.to_le_bytes());
        assert_eq!(decode(&over, K_MODEL, &mut shape), Err("invalid coordinate"));
        let mut nan = a.clone();
        nan[26..30].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(decode(&nan, K_MODEL, &mut shape), Err("invalid coordinate"));
        assert_eq!(
            decode(&make_shape(1.0, K_MODEL + 1), K_MODEL, &mut shape),
            Err("wrong model or build")
        );
        assert!(valid_point(&Point { x: 64.0, y: -64.0, z: 0.0, unused: 0.0 }));
        assert!(!valid_point(&Point { x: 64.1, y: 0.0, z: 0.0, unused: 0.0 }));
    }

    #[test]
    fn decode_group_ordering_and_limits() {
        let mut shape = Shape::default();
        let mut two = vec![0u8; 24];
        two[0..4].copy_from_slice(b"VDF1");
        two[4..8].copy_from_slice(&K_BUILD.to_le_bytes());
        two[8..16].copy_from_slice(&K_MODEL.to_le_bytes());
        two[16..20].copy_from_slice(&2u32.to_le_bytes());
        two[20..24].copy_from_slice(&2u32.to_le_bytes());
        two.extend_from_slice(&0u16.to_le_bytes());
        two.extend_from_slice(&2u16.to_le_bytes());
        for _ in 0..2 {
            two.extend_from_slice(&[0u8; 12]);
        }
        assert_eq!(decode(&two, K_MODEL, &mut shape), Ok(()));
        assert!(shape.groups == vec![0, 2]);
        let mut descending = two.clone();
        descending[24..26].copy_from_slice(&2u16.to_le_bytes());
        descending[26..28].copy_from_slice(&1u16.to_le_bytes());
        assert_eq!(decode(&descending, K_MODEL, &mut shape), Err("invalid group"));
        let mut equal = two.clone();
        equal[26..28].copy_from_slice(&0u16.to_le_bytes());
        assert_eq!(decode(&equal, K_MODEL, &mut shape), Err("invalid group"));
        let mut huge = two.clone();
        huge[24..26].copy_from_slice(&4096u16.to_le_bytes());
        assert_eq!(decode(&huge, K_MODEL, &mut shape), Err("invalid group"));
        let mut mismatch = vec![0u8; 24];
        mismatch[0..4].copy_from_slice(b"VDF1");
        mismatch[4..8].copy_from_slice(&K_BUILD.to_le_bytes());
        mismatch[8..16].copy_from_slice(&K_MODEL.to_le_bytes());
        mismatch[16..20].copy_from_slice(&1u32.to_le_bytes());
        mismatch[20..24].copy_from_slice(&0u32.to_le_bytes());
        assert_eq!(decode(&mismatch, K_MODEL, &mut shape), Err("invalid shape size"));
        mismatch[16..20].copy_from_slice(&257u32.to_le_bytes());
        mismatch[20..24].copy_from_slice(&257u32.to_le_bytes());
        assert_eq!(decode(&mismatch, K_MODEL, &mut shape), Err("invalid shape size"));
        assert_eq!(compatible(&shape, &[0u8; 22], 0, 0), false);
    }

    #[test]
    fn compatible_descriptor_subset_and_packet() {
        let mut rows = [0u8; 3 * K_DESCRIPTOR_BYTES];
        rows[0] = 4;
        rows[44] = 4;
        rows[4] = 2;
        rows[48] = 1;
        rows[50] = 2;
        let mut shape = Shape {
            groups: vec![0, 2],
            points: vec![Point::default(); 3],
        };
        assert!(compatible(&shape, &rows, 3, 3));
        assert!(!compatible(&shape, &rows, 3, 2));
        shape.groups[1] = 1;
        assert!(!compatible(&shape, &rows, 3, 3));
        shape.groups[1] = 2;
        shape.points.truncate(2);
        assert!(!compatible(&shape, &rows, 3, 3));
        assert!(!compatible(&shape, &rows[..K_DESCRIPTOR_BYTES * 2], 3, 3));
        assert!(!compatible(&Shape::default(), &rows, 3, 3));

        assert_eq!(next_version(u32::MAX), 1);
        assert_eq!(next_version(0), 1);
        assert_eq!(next_version(4), 5);
        let a = make_shape(1.0, K_MODEL);
        let packet = deformation(9, 0, 1, &a);
        assert!(packet.len() == 46 && packet[0] == 9 && packet[4] == 1 && packet[8] == b'V');
        assert_eq!(&packet[8..], &a[..]);
        let b = deformation(9, 1, 2, &make_shape(2.0, K_MODEL));
        assert!(b[2] == 1 && b[4] == 2);
        assert_eq!(packet.len() - 8, 38);
        assert_eq!(K_MAX_DEFORMATION, 25120);
    }
}
