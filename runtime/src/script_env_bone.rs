use crate::bonepreview;
use crate::scripts::env::{Bone, BoneBatch, BoneEdit, BoneScan};

pub trait Host {
    fn scan(&mut self, resource: &str, out: &mut bonepreview::Scan) -> u32;
    fn preview(
        &mut self,
        resource: &str,
        token: u32,
        batch: &bonepreview::Batch,
        passes: &mut u32,
    ) -> bool;
    fn clear(&mut self, resource: &str);
}

pub fn scan_bones<H: Host>(host: &mut H, resource: &str, out: &mut BoneScan) -> u32 {
    let mut rig = bonepreview::Scan {
        tag_count: out.tag_count,
        tags: out.tags.clone(),
        ..bonepreview::Scan::default()
    };
    let token = host.scan(resource, &mut rig);
    out.count = rig.count;
    out.slots = rig.slots;
    out.indices = rig.indices;
    out.bones = rig
        .bones
        .into_iter()
        .map(|b| Bone {
            slot: b.slot,
            parent: b.parent,
            position: b.position,
            rotation: b.rotation,
        })
        .collect();
    token
}

fn edit(e: &BoneEdit) -> bonepreview::Edit {
    bonepreview::Edit {
        bone: e.bone,
        delta: e.delta,
        scale: e.scale,
        rotation: e.rotation,
    }
}

pub fn preview_bones<H: Host>(
    host: &mut H,
    resource: &str,
    token: u32,
    batch: &BoneBatch,
    frames: &mut u32,
) -> bool {
    let next = bonepreview::Batch {
        count: batch.count,
        rows: batch.rows.iter().map(edit).collect(),
    };
    host.preview(resource, token, &next, frames)
}

pub fn clear_bones<H: Host>(host: &mut H, resource: &str) {
    host.clear(resource);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        calls: Vec<String>,
        rig: bonepreview::Scan,
        token: u32,
        preview_ok: bool,
        frames: u32,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                calls: Vec::new(),
                rig: bonepreview::Scan {
                    count: 2,
                    slots: 3,
                    indices: vec![1, -1],
                    bones: vec![
                        bonepreview::Bone {
                            slot: 0,
                            parent: -1,
                            position: [1.0, 2.0, 3.0],
                            rotation: [0.0, 0.0, 0.0, 1.0],
                        },
                        bonepreview::Bone {
                            slot: 2,
                            parent: 0,
                            position: [4.0, 5.0, 6.0],
                            rotation: [0.1, 0.2, 0.3, 0.9],
                        },
                    ],
                    ..bonepreview::Scan::default()
                },
                token: 9,
                preview_ok: true,
                frames: 17,
            }
        }
    }

    impl Host for Mock {
        fn scan(&mut self, resource: &str, out: &mut bonepreview::Scan) -> u32 {
            self.calls.push(format!(
                "scan {} tags {} {:?}",
                resource, out.tag_count, out.tags
            ));
            out.count = self.rig.count;
            out.slots = self.rig.slots;
            out.indices = self.rig.indices.clone();
            out.bones = self.rig.bones.clone();
            self.token
        }
        fn preview(
            &mut self,
            resource: &str,
            token: u32,
            batch: &bonepreview::Batch,
            passes: &mut u32,
        ) -> bool {
            let rows: Vec<String> = batch
                .rows
                .iter()
                .map(|e| format!("{}:{}:{}", e.bone, e.delta[0], e.scale[1]))
                .collect();
            self.calls.push(format!(
                "preview {} {} count {} [{}]",
                resource,
                token,
                batch.count,
                rows.join(",")
            ));
            *passes = self.frames;
            self.preview_ok
        }
        fn clear(&mut self, resource: &str) {
            self.calls.push(format!("clear {}", resource));
        }
    }

    #[test]
    fn scan_bones_seeds_tags_and_copies_rig_back() {
        let mut h = Mock::new();
        let mut out = BoneScan {
            count: 0,
            slots: 0,
            tag_count: 2,
            tags: vec![0xAA, 0xBB],
            indices: vec![],
            bones: vec![],
        };
        assert_eq!(scan_bones(&mut h, "res", &mut out), 9);
        assert_eq!(h.calls, vec!["scan res tags 2 [170, 187]".to_string()]);
        assert_eq!(out.count, 2);
        assert_eq!(out.slots, 3);
        assert_eq!(out.tag_count, 2);
        assert_eq!(out.tags, vec![0xAA, 0xBB]);
        assert_eq!(out.indices, vec![1, -1]);
        assert_eq!(
            out.bones,
            vec![
                Bone {
                    slot: 0,
                    parent: -1,
                    position: [1.0, 2.0, 3.0],
                    rotation: [0.0, 0.0, 0.0, 1.0],
                },
                Bone {
                    slot: 2,
                    parent: 0,
                    position: [4.0, 5.0, 6.0],
                    rotation: [0.1, 0.2, 0.3, 0.9],
                },
            ]
        );
    }

    #[test]
    fn scan_bones_zero_token_still_reports_rig_rows() {
        let mut h = Mock::new();
        h.token = 0;
        let mut out = BoneScan::default();
        assert_eq!(scan_bones(&mut h, "res", &mut out), 0);
        assert_eq!(out.count, 2);
        assert_eq!(out.bones.len(), 2);
        assert_eq!(h.calls, vec!["scan res tags 0 []".to_string()]);
    }

    #[test]
    fn preview_bones_converts_batch_rows_and_forwards_frames() {
        let mut h = Mock::new();
        let batch = BoneBatch {
            count: 2,
            rows: vec![
                BoneEdit {
                    bone: 3,
                    delta: [0.1, 0.0, 0.0],
                    scale: [1.0, 2.0, 1.0],
                    rotation: [0.0, 0.0, 0.0, 1.0],
                },
                BoneEdit {
                    bone: 5,
                    delta: [0.5, 0.5, 0.5],
                    scale: [1.0, 3.0, 1.0],
                    rotation: [0.1, 0.1, 0.1, 0.9],
                },
            ],
        };
        let mut frames = 0;
        assert!(preview_bones(&mut h, "res", 9, &batch, &mut frames));
        assert_eq!(frames, 17);
        assert_eq!(
            h.calls,
            vec!["preview res 9 count 2 [3:0.1:2,5:0.5:3]".to_string()]
        );
    }

    #[test]
    fn preview_bones_passes_failure_and_still_writes_frames() {
        let mut h = Mock::new();
        h.preview_ok = false;
        let mut frames = 0;
        let batch = BoneBatch {
            count: 0,
            rows: vec![],
        };
        assert!(!preview_bones(&mut h, "res", 1, &batch, &mut frames));
        assert_eq!(frames, 17);
        assert_eq!(h.calls, vec!["preview res 1 count 0 []".to_string()]);
    }

    #[test]
    fn clear_bones_forwards_resource() {
        let mut h = Mock::new();
        clear_bones(&mut h, "res");
        assert_eq!(h.calls, vec!["clear res".to_string()]);
    }
}
