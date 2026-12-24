pub const MAX_BONES: usize = 4096;
pub const MAX_SLOTS: usize = 2048;
pub const MAX_EDITS: usize = 64;
pub const MAX_TAGS: usize = 128;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Bone {
    pub slot: i32,
    pub parent: i32,
    pub position: [f32; 3],
    pub rotation: [f32; 4],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scan {
    pub count: i32,
    pub slots: i32,
    pub tag_count: i32,
    pub tags: Vec<u32>,
    pub indices: Vec<i32>,
    pub bones: Vec<Bone>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Edit {
    pub bone: i32,
    pub delta: [f32; 3],
    pub scale: [f32; 3],
    pub rotation: [f32; 4],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Batch {
    pub count: i32,
    pub rows: Vec<Edit>,
}

pub fn unit(q: &[f32; 4]) -> bool {
    let mut n = 0.0f32;
    for v in q {
        n += v * v;
    }
    (n - 1.0).abs() < 0.02
}

pub fn valid(rig: &Scan, edits: &Batch) -> bool {
    if rig.count < 1
        || rig.count as usize > MAX_BONES
        || rig.slots < 1
        || rig.slots as usize > MAX_SLOTS
        || edits.count < 1
        || edits.count as usize > MAX_EDITS
        || rig.bones.len() < rig.count as usize
        || edits.rows.len() < edits.count as usize
    {
        return false;
    }
    for i in 0..edits.count as usize {
        let e = &edits.rows[i];
        if e.bone <= 0 || e.bone >= rig.count || !unit(&e.rotation) {
            return false;
        }
        let b = rig.bones[e.bone as usize];
        if b.slot <= 0 || b.slot >= rig.slots || b.parent < 0 || b.parent >= rig.count || b.parent == e.bone {
            return false;
        }
        for j in 0..i {
            if rig.bones[edits.rows[j].bone as usize].slot == b.slot {
                return false;
            }
        }
        for j in 0..3 {
            if !(e.delta[j].abs() <= 0.12 && e.scale[j] >= 0.2 && e.scale[j] <= 3.2) {
                return false;
            }
        }
    }
    true
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Change {
    pub before: [f32; 11],
    pub after: [f32; 11],
}

impl Default for Change {
    fn default() -> Self {
        Change { before: [0.0; 11], after: [0.0; 11] }
    }
}

pub fn stage(c: &mut Change, dest: &[f32], e: &Edit) -> bool {
    if dest.len() < 11 {
        return false;
    }
    for j in 0..11 {
        c.before[j] = dest[j];
        c.after[j] = dest[j];
    }
    let a = c.before;
    let b = e.rotation;
    let qa = [a[0], a[1], a[2], a[3]];
    if !unit(&qa) {
        return false;
    }
    for j in 0..3 {
        let k = (j + 1) % 3;
        let l = (j + 2) % 3;
        c.after[j] = a[3] * b[j] + b[3] * a[j] + a[k] * b[l] - a[l] * b[k];
        if !(a[j + 4].abs() <= 1.0 && a[j + 8] >= 0.4 && a[j + 8] <= 1.6) {
            return false;
        }
        c.after[j + 4] += e.delta[j];
        c.after[j + 8] *= e.scale[j];
    }
    c.after[3] = a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2];
    let q = [c.after[0], c.after[1], c.after[2], c.after[3]];
    unit(&q)
}

pub fn write_one(dest: &mut [f32], c: &Change, restore: bool) {
    for j in 0..11 {
        if j != 7 && j < dest.len() {
            dest[j] = if restore { c.before[j] } else { c.after[j] };
        }
    }
}

pub fn write(changes: &[Change], dests: &mut [&mut [f32]], restore: bool) {
    let n = changes.len().min(dests.len());
    for i in 0..n {
        write_one(dests[i], &changes[i], restore);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rig_with(bone_slot: i32, parent: i32) -> Scan {
        let mut rig = Scan::default();
        rig.count = 12;
        rig.slots = 12;
        rig.bones = vec![Bone::default(); MAX_BONES];
        rig.bones[2].slot = bone_slot;
        rig.bones[2].parent = parent;
        rig
    }

    fn edit_for(bone: i32) -> Edit {
        let mut e = Edit::default();
        e.bone = bone;
        e.rotation[3] = 1.0;
        e.scale = [1.0, 1.0, 1.0];
        e
    }

    fn batch(rows: Vec<Edit>) -> Batch {
        Batch { count: rows.len() as i32, rows }
    }

    #[test]
    fn validates_limits_slots_and_values() {
        let rig = rig_with(3, 1);
        let mut e = edit_for(2);
        let b = batch(vec![e]);
        assert!(valid(&rig, &b));
        let b2 = batch(vec![e, e]);
        assert!(!valid(&rig, &b2));
        e.delta[0] = f32::NAN;
        assert!(!valid(&rig, &batch(vec![e])));
        e.delta[0] = 0.11;
        e.scale[2] = 4.0;
        assert!(!valid(&rig, &batch(vec![e])));
        e.scale[2] = 3.2;
        e.rotation[3] = 0.0;
        assert!(!valid(&rig, &batch(vec![e])));
        e.rotation[1] = 1.0;
        assert!(valid(&rig, &batch(vec![e])));
        e.bone = 12;
        assert!(!valid(&rig, &batch(vec![e])));
        e.bone = 0;
        assert!(!valid(&rig, &batch(vec![e])));
        let bad_rig = rig_with(0, 1);
        let ok = edit_for(2);
        assert!(!valid(&bad_rig, &batch(vec![ok])));
        let self_parent = rig_with(3, 2);
        assert!(!valid(&self_parent, &batch(vec![ok])));
    }

    #[test]
    fn stage_and_restore_channels() {
        let rig = rig_with(3, 1);
        let mut e = edit_for(2);
        e.delta[0] = 0.11;
        e.scale[2] = 3.2;
        e.rotation = [0.0, 1.0, 0.0, 0.0];
        assert!(valid(&rig, &batch(vec![e])));
        let mut pose = [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0];
        let saved = pose;
        let mut c = Change::default();
        assert!(stage(&mut c, &pose, &e));
        write_one(&mut pose, &c, false);
        assert!(pose[1] == 1.0 && pose[3] == 0.0 && pose[4] == 0.11 && pose[10] == 3.2 && pose[7] == 1.0);
        write_one(&mut pose, &c, true);
        assert_eq!(pose, saved);
    }
}
