use crate::codec::{write_f32, write_i16, write_u16, write_u8, Reader};
use crate::error::WireError;

pub const POSE_BYTES: usize = 25;

const TAU: f32 = std::f32::consts::TAU;
const VEL_SCALE: f32 = 64.0;
const ROT_SCALE: f32 = 8192.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub pos: [f32; 3],
    pub heading: f32,
    pub vel: [f32; 3],
    pub flags: u8,
    pub rot: [f32; 2],
}

impl Pose {
    pub fn encode_into(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        for value in self.pos {
            write_f32(out, value)?;
        }
        write_u16(out, quantize_heading(self.heading));
        for value in self.vel {
            write_i16(out, quantize_linear(value, VEL_SCALE));
        }
        write_u8(out, self.flags);
        for value in self.rot {
            if !value.is_finite() {
                return Err(WireError::InvalidValue);
            }
            write_i16(out, quantize_linear(value, ROT_SCALE));
        }
        Ok(())
    }

    pub fn decode_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let pos = [reader.f32()?, reader.f32()?, reader.f32()?];
        let heading = dequantize_heading(reader.u16()?);
        let vel = [
            dequantize_linear(reader.i16()?, VEL_SCALE),
            dequantize_linear(reader.i16()?, VEL_SCALE),
            dequantize_linear(reader.i16()?, VEL_SCALE),
        ];
        let flags = reader.u8()?;
        let rot = [
            dequantize_linear(reader.i16()?, ROT_SCALE),
            dequantize_linear(reader.i16()?, ROT_SCALE),
        ];
        Ok(Pose { pos, heading, vel, flags, rot })
    }

    pub fn write_validated(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        if !self.heading.is_finite() || self.rot.iter().any(|v| !v.is_finite()) {
            return Err(WireError::InvalidValue);
        }
        self.encode_into(out)
    }

    pub fn from_legacy(pose: &vimp_proto::Pose) -> Self {
        Pose {
            pos: pose.pos,
            heading: pose.heading.to_radians(),
            vel: pose.vel,
            flags: pose.flags,
            rot: pose.rot,
        }
    }

    pub fn to_legacy(&self) -> vimp_proto::Pose {
        vimp_proto::Pose {
            pos: self.pos,
            heading: self.heading.to_degrees().rem_euclid(360.0),
            vel: self.vel,
            flags: self.flags,
            rot: self.rot,
            spin: None,
        }
    }
}

fn quantize_heading(radians: f32) -> u16 {
    let turn = radians.rem_euclid(TAU) / TAU;
    let q = (turn * 65536.0).round() as i64;
    q.rem_euclid(65536) as u16
}

fn dequantize_heading(q: u16) -> f32 {
    (q as f32) * TAU / 65536.0
}

fn quantize_linear(value: f32, scale: f32) -> i16 {
    if !value.is_finite() {
        return 0;
    }
    (value * scale).round().clamp(i16::MIN as f32, i16::MAX as f32) as i16
}

fn dequantize_linear(q: i16, scale: f32) -> f32 {
    (q as f32) / scale
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Pose {
        Pose {
            pos: [1234.5, -987.25, 25.8],
            heading: 1.2345,
            vel: [12.5, -3.25, 0.75],
            flags: 0b1010_0101,
            rot: [-0.5, 1.25],
        }
    }

    #[test]
    fn pose_roundtrip_stays_within_quantization_bounds() {
        let pose = sample();
        let mut buf = Vec::new();
        pose.encode_into(&mut buf).unwrap();
        assert_eq!(buf.len(), POSE_BYTES);
        let mut reader = Reader::new(&buf);
        let decoded = Pose::decode_from(&mut reader).unwrap();
        reader.finish().unwrap();
        assert_eq!(decoded.pos, pose.pos);
        assert_eq!(decoded.flags, pose.flags);
        assert!((decoded.heading - pose.heading).abs() <= TAU / 65536.0);
        for i in 0..3 {
            assert!((decoded.vel[i] - pose.vel[i]).abs() <= 1.0 / 128.0);
        }
        for i in 0..2 {
            assert!((decoded.rot[i] - pose.rot[i]).abs() <= 1.0 / 16384.0);
        }
    }

    #[test]
    fn heading_wraps_at_full_turn() {
        let mut pose = sample();
        pose.heading = TAU - 0.0001;
        let mut buf = Vec::new();
        pose.encode_into(&mut buf).unwrap();
        let mut reader = Reader::new(&buf);
        let decoded = Pose::decode_from(&mut reader).unwrap();
        assert!(decoded.heading < 0.01 || (TAU - decoded.heading) < 0.01);
    }

    #[test]
    fn non_finite_values_are_rejected() {
        let mut pose = sample();
        pose.pos[1] = f32::NAN;
        let mut buf = Vec::new();
        assert_eq!(pose.encode_into(&mut buf), Err(WireError::InvalidValue));
        let mut pose = sample();
        pose.rot[0] = f32::INFINITY;
        let mut buf = Vec::new();
        assert_eq!(pose.encode_into(&mut buf), Err(WireError::InvalidValue));
    }

    #[test]
    fn legacy_heading_degrees_convert_to_wire_radians() {
        let legacy = vimp_proto::Pose {
            pos: [10.0, 20.0, 30.0],
            heading: 350.0,
            vel: [1.0, 0.0, 0.0],
            flags: 4,
            rot: [0.1, -0.2],
            spin: None,
        };
        let wire = Pose::from_legacy(&legacy);
        assert!((wire.heading - 350f32.to_radians()).abs() < 1e-5);
        let mut buf = Vec::new();
        wire.encode_into(&mut buf).unwrap();
        let mut reader = Reader::new(&buf);
        let decoded = Pose::decode_from(&mut reader).unwrap();
        let back = decoded.to_legacy();
        let diff = ((back.heading - 350.0 + 540.0).rem_euclid(360.0) - 180.0).abs();
        assert!(diff < 0.02, "heading roundtrip {}", back.heading);
        assert_eq!(back.pos, legacy.pos);
        for i in 0..3 {
            assert!((back.vel[i] - legacy.vel[i]).abs() <= 1.0 / 128.0);
        }
        assert_eq!(back.flags, legacy.flags);
        for i in 0..2 {
            assert!((back.rot[i] - legacy.rot[i]).abs() <= 1.0 / 16384.0);
        }
        assert_eq!(back.spin, None);
    }

    #[test]
    fn velocity_saturates_at_range_limit() {
        let mut pose = sample();
        pose.vel = [10_000.0, -10_000.0, 0.0];
        let mut buf = Vec::new();
        pose.encode_into(&mut buf).unwrap();
        let mut reader = Reader::new(&buf);
        let decoded = Pose::decode_from(&mut reader).unwrap();
        assert!((decoded.vel[0] - (512.0 - 1.0 / 64.0)).abs() < 0.001);
        assert!((decoded.vel[1] + 512.0).abs() < 0.001);
    }
}
