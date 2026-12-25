pub const E_FAIL: i32 = 0x8000_4005u32 as i32;
pub const K_WIC_BITMAP_ENCODER_NO_CACHE: u32 = 4;
pub const K_STREAM_SEEK_SET: u32 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

pub const GUID_WIC_PIXEL_FORMAT_24BPP_BGR: Guid = Guid {
    data1: 0x6fdd_c324,
    data2: 0x4e03,
    data3: 0x4bfe,
    data4: [0xb1, 0x85, 0x3d, 0x77, 0x76, 0x8d, 0xc9, 0x0f],
};

pub trait Host {
    fn co_initialize_ex_mta(&mut self) -> i32;
    fn co_uninitialize(&mut self);
    fn create_wic_factory(&mut self) -> (i32, u32);
    fn create_stream_on_hglobal(&mut self) -> (i32, u32);
    fn factory_create_encoder(&mut self, factory: u32) -> (i32, u32);
    fn encoder_initialize(&mut self, encoder: u32, stream: u32, cache: u32) -> i32;
    fn encoder_create_new_frame(&mut self, encoder: u32) -> (i32, u32, u32);
    fn property_bag_write(&mut self, bag: u32, name: &str, quality: f32) -> i32;
    fn frame_initialize(&mut self, frame: u32, bag: u32) -> i32;
    fn frame_set_size(&mut self, frame: u32, width: u32, height: u32) -> i32;
    fn frame_set_pixel_format(&mut self, frame: u32, pixel_format: &mut Guid) -> i32;
    fn frame_write_pixels(
        &mut self,
        frame: u32,
        height: u32,
        stride: u32,
        data: &[u8],
    ) -> i32;
    fn frame_commit(&mut self, frame: u32) -> i32;
    fn encoder_commit(&mut self, encoder: u32) -> i32;
    fn stream_stat_size(&mut self, stream: u32) -> (i32, i64);
    fn stream_seek(&mut self, stream: u32, offset: i64, origin: u32) -> i32;
    fn stream_read(&mut self, stream: u32, buffer: &mut [u8]) -> (i32, usize);
}

pub fn jpeg<H: Host + ?Sized>(
    host: &mut H,
    bgr: &[u8],
    w: u32,
    h: u32,
    quality: f32,
    out: &mut Vec<u8>,
    why: &mut String,
) -> bool {
    if host.co_initialize_ex_mta() < 0 {
        *why = "cannot initialize COM".to_string();
        return false;
    }
    let ok = jpeg_after_com_init(host, bgr, w, h, quality, out, why);
    host.co_uninitialize();
    ok
}

fn jpeg_after_com_init<H: Host + ?Sized>(
    host: &mut H,
    bgr: &[u8],
    w: u32,
    h: u32,
    quality: f32,
    out: &mut Vec<u8>,
    why: &mut String,
) -> bool {
    let mut step = "CoCreateInstance (WIC)";
    let (mut hr, factory) = host.create_wic_factory();
    let mut stream = 0u32;
    let mut encoder = 0u32;
    let mut frame = 0u32;
    let mut bag = 0u32;
    if hr >= 0 {
        step = "CreateStreamOnHGlobal";
        let result = host.create_stream_on_hglobal();
        hr = result.0;
        stream = result.1;
    }
    if hr >= 0 {
        step = "CreateEncoder (JPEG)";
        let result = host.factory_create_encoder(factory);
        hr = result.0;
        encoder = result.1;
    }
    if hr >= 0 {
        step = "IWICBitmapEncoder::Initialize";
        hr = host.encoder_initialize(encoder, stream, K_WIC_BITMAP_ENCODER_NO_CACHE);
    }
    if hr >= 0 {
        step = "CreateNewFrame";
        let result = host.encoder_create_new_frame(encoder);
        hr = result.0;
        frame = result.1;
        bag = result.2;
    }
    if hr >= 0 {
        host.property_bag_write(bag, "ImageQuality", quality);
        step = "IWICBitmapFrameEncode::Initialize";
        hr = host.frame_initialize(frame, bag);
    }
    if hr >= 0 {
        step = "SetSize";
        hr = host.frame_set_size(frame, w, h);
    }
    let mut pixel_format = GUID_WIC_PIXEL_FORMAT_24BPP_BGR;
    if hr >= 0 {
        step = "SetPixelFormat";
        hr = host.frame_set_pixel_format(frame, &mut pixel_format);
    }
    if hr >= 0 && pixel_format != GUID_WIC_PIXEL_FORMAT_24BPP_BGR {
        step = "SetPixelFormat (not 24-bit BGR)";
        hr = E_FAIL;
    }
    if hr >= 0 {
        step = "WritePixels";
        hr = host.frame_write_pixels(frame, h, w.wrapping_mul(3), bgr);
    }
    if hr >= 0 {
        step = "IWICBitmapFrameEncode::Commit";
        hr = host.frame_commit(frame);
    }
    if hr >= 0 {
        step = "IWICBitmapEncoder::Commit";
        hr = host.encoder_commit(encoder);
    }
    let mut stat_size = 0i64;
    if hr >= 0 {
        step = "IStream::Stat";
        let result = host.stream_stat_size(stream);
        hr = result.0;
        stat_size = result.1;
    }
    if hr >= 0 {
        step = "IStream::Seek";
        hr = host.stream_seek(stream, 0, K_STREAM_SEEK_SET);
    }
    if hr >= 0 {
        step = "IStream::Read";
        out.resize(stat_size as usize, 0);
        let result = host.stream_read(stream, out.as_mut_slice());
        hr = result.0;
        let got = result.1;
        if hr >= 0 && (got == 0 || got != out.len()) {
            hr = E_FAIL;
        }
    }
    if hr < 0 {
        *why = format!("{} failed ({})", step, hr);
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL_CALLS: [&str; 17] = [
        "co_initialize_ex_mta",
        "create_wic_factory",
        "create_stream_on_hglobal",
        "factory_create_encoder",
        "encoder_initialize",
        "encoder_create_new_frame",
        "property_bag_write",
        "frame_initialize",
        "frame_set_size",
        "frame_set_pixel_format",
        "frame_write_pixels",
        "frame_commit",
        "encoder_commit",
        "stream_stat_size",
        "stream_seek",
        "stream_read",
        "co_uninitialize",
    ];

    struct Mock {
        calls: Vec<&'static str>,
        fail_at: Option<&'static str>,
        fail_hr: i32,
        factory: u32,
        stream: u32,
        encoder: u32,
        frame: u32,
        bag: u32,
        pf_override: Option<Guid>,
        factory_create_encoder_args: Vec<u32>,
        encoder_init_args: Vec<(u32, u32, u32)>,
        new_frame_args: Vec<u32>,
        bag_writes: Vec<(u32, String, f32)>,
        frame_init_args: Vec<(u32, u32)>,
        set_size_args: Vec<(u32, u32, u32)>,
        set_pf_args: Vec<(u32, Guid)>,
        write_pixels_args: Vec<(u32, u32, u32, Vec<u8>)>,
        frame_commit_args: Vec<u32>,
        encoder_commit_args: Vec<u32>,
        stat_args: Vec<u32>,
        seek_args: Vec<(u32, i64, u32)>,
        read_args: Vec<(u32, usize)>,
        data: Vec<u8>,
        stat_size: i64,
        read_got: Option<usize>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                calls: Vec::new(),
                fail_at: None,
                fail_hr: 0,
                factory: 0x11,
                stream: 0x22,
                encoder: 0x33,
                frame: 0x44,
                bag: 0x55,
                pf_override: None,
                factory_create_encoder_args: Vec::new(),
                encoder_init_args: Vec::new(),
                new_frame_args: Vec::new(),
                bag_writes: Vec::new(),
                frame_init_args: Vec::new(),
                set_size_args: Vec::new(),
                set_pf_args: Vec::new(),
                write_pixels_args: Vec::new(),
                frame_commit_args: Vec::new(),
                encoder_commit_args: Vec::new(),
                stat_args: Vec::new(),
                seek_args: Vec::new(),
                read_args: Vec::new(),
                data: vec![0xDE, 0xAD, 0xBE, 0xEF],
                stat_size: 4,
                read_got: None,
            }
        }

        fn fail_at(&mut self, name: &'static str, hr: i32) {
            self.fail_at = Some(name);
            self.fail_hr = hr;
        }
    }

    impl Host for Mock {
        fn co_initialize_ex_mta(&mut self) -> i32 {
            self.calls.push("co_initialize_ex_mta");
            if self.fail_at == Some("co_initialize_ex_mta") {
                return self.fail_hr;
            }
            0
        }

        fn co_uninitialize(&mut self) {
            self.calls.push("co_uninitialize");
        }

        fn create_wic_factory(&mut self) -> (i32, u32) {
            self.calls.push("create_wic_factory");
            if self.fail_at == Some("create_wic_factory") {
                return (self.fail_hr, 0);
            }
            (0, self.factory)
        }

        fn create_stream_on_hglobal(&mut self) -> (i32, u32) {
            self.calls.push("create_stream_on_hglobal");
            if self.fail_at == Some("create_stream_on_hglobal") {
                return (self.fail_hr, 0);
            }
            (0, self.stream)
        }

        fn factory_create_encoder(&mut self, factory: u32) -> (i32, u32) {
            self.calls.push("factory_create_encoder");
            self.factory_create_encoder_args.push(factory);
            if self.fail_at == Some("factory_create_encoder") {
                return (self.fail_hr, 0);
            }
            (0, self.encoder)
        }

        fn encoder_initialize(&mut self, encoder: u32, stream: u32, cache: u32) -> i32 {
            self.calls.push("encoder_initialize");
            self.encoder_init_args.push((encoder, stream, cache));
            if self.fail_at == Some("encoder_initialize") {
                return self.fail_hr;
            }
            0
        }

        fn encoder_create_new_frame(&mut self, encoder: u32) -> (i32, u32, u32) {
            self.calls.push("encoder_create_new_frame");
            self.new_frame_args.push(encoder);
            if self.fail_at == Some("encoder_create_new_frame") {
                return (self.fail_hr, 0, 0);
            }
            (0, self.frame, self.bag)
        }

        fn property_bag_write(&mut self, bag: u32, name: &str, quality: f32) -> i32 {
            self.calls.push("property_bag_write");
            self.bag_writes.push((bag, name.to_string(), quality));
            if self.fail_at == Some("property_bag_write") {
                return self.fail_hr;
            }
            0
        }

        fn frame_initialize(&mut self, frame: u32, bag: u32) -> i32 {
            self.calls.push("frame_initialize");
            self.frame_init_args.push((frame, bag));
            if self.fail_at == Some("frame_initialize") {
                return self.fail_hr;
            }
            0
        }

        fn frame_set_size(&mut self, frame: u32, width: u32, height: u32) -> i32 {
            self.calls.push("frame_set_size");
            self.set_size_args.push((frame, width, height));
            if self.fail_at == Some("frame_set_size") {
                return self.fail_hr;
            }
            0
        }

        fn frame_set_pixel_format(&mut self, frame: u32, pixel_format: &mut Guid) -> i32 {
            self.calls.push("frame_set_pixel_format");
            self.set_pf_args.push((frame, *pixel_format));
            if let Some(pf) = self.pf_override {
                *pixel_format = pf;
            }
            if self.fail_at == Some("frame_set_pixel_format") {
                return self.fail_hr;
            }
            0
        }

        fn frame_write_pixels(
            &mut self,
            frame: u32,
            height: u32,
            stride: u32,
            data: &[u8],
        ) -> i32 {
            self.calls.push("frame_write_pixels");
            self.write_pixels_args
                .push((frame, height, stride, data.to_vec()));
            if self.fail_at == Some("frame_write_pixels") {
                return self.fail_hr;
            }
            0
        }

        fn frame_commit(&mut self, frame: u32) -> i32 {
            self.calls.push("frame_commit");
            self.frame_commit_args.push(frame);
            if self.fail_at == Some("frame_commit") {
                return self.fail_hr;
            }
            0
        }

        fn encoder_commit(&mut self, encoder: u32) -> i32 {
            self.calls.push("encoder_commit");
            self.encoder_commit_args.push(encoder);
            if self.fail_at == Some("encoder_commit") {
                return self.fail_hr;
            }
            0
        }

        fn stream_stat_size(&mut self, stream: u32) -> (i32, i64) {
            self.calls.push("stream_stat_size");
            self.stat_args.push(stream);
            if self.fail_at == Some("stream_stat_size") {
                return (self.fail_hr, 0);
            }
            (0, self.stat_size)
        }

        fn stream_seek(&mut self, stream: u32, offset: i64, origin: u32) -> i32 {
            self.calls.push("stream_seek");
            self.seek_args.push((stream, offset, origin));
            if self.fail_at == Some("stream_seek") {
                return self.fail_hr;
            }
            0
        }

        fn stream_read(&mut self, stream: u32, buffer: &mut [u8]) -> (i32, usize) {
            self.calls.push("stream_read");
            self.read_args.push((stream, buffer.len()));
            if self.fail_at == Some("stream_read") {
                return (self.fail_hr, 0);
            }
            let got = self
                .read_got
                .unwrap_or_else(|| self.data.len().min(buffer.len()));
            let copy = got.min(buffer.len()).min(self.data.len());
            buffer[..copy].copy_from_slice(&self.data[..copy]);
            (0, got)
        }
    }

    #[test]
    fn constants_and_bgr_guid_values() {
        assert_eq!(E_FAIL, -2147467259);
        assert_eq!(K_WIC_BITMAP_ENCODER_NO_CACHE, 4);
        assert_eq!(K_STREAM_SEEK_SET, 0);
        let g = GUID_WIC_PIXEL_FORMAT_24BPP_BGR;
        assert_eq!(g.data1, 0x6fdd_c324);
        assert_eq!(g.data2, 0x4e03);
        assert_eq!(g.data3, 0x4bfe);
        assert_eq!(g.data4, [0xb1, 0x85, 0x3d, 0x77, 0x76, 0x8d, 0xc9, 0x0f]);
    }

    #[test]
    fn success_pipeline_calls_args_and_output() {
        let mut m = Mock::new();
        m.data = vec![9, 8, 7, 6];
        let bgr = vec![1, 2, 3, 4, 5, 6];
        let mut out = vec![0xAA, 0xBB];
        let mut why = "old".to_string();
        assert!(jpeg(&mut m, &bgr, 2, 1, 0.75, &mut out, &mut why));
        assert_eq!(m.calls, FULL_CALLS.to_vec());
        assert_eq!(m.factory_create_encoder_args, vec![0x11]);
        assert_eq!(m.encoder_init_args, vec![(0x33, 0x22, 4)]);
        assert_eq!(m.new_frame_args, vec![0x33]);
        assert_eq!(
            m.bag_writes,
            vec![(0x55, "ImageQuality".to_string(), 0.75f32)]
        );
        assert_eq!(m.frame_init_args, vec![(0x44, 0x55)]);
        assert_eq!(m.set_size_args, vec![(0x44, 2, 1)]);
        assert_eq!(
            m.set_pf_args,
            vec![(0x44, GUID_WIC_PIXEL_FORMAT_24BPP_BGR)]
        );
        assert_eq!(
            m.write_pixels_args,
            vec![(0x44, 1, 6, vec![1, 2, 3, 4, 5, 6])]
        );
        assert_eq!(m.frame_commit_args, vec![0x44]);
        assert_eq!(m.encoder_commit_args, vec![0x33]);
        assert_eq!(m.stat_args, vec![0x22]);
        assert_eq!(m.seek_args, vec![(0x22, 0, 0)]);
        assert_eq!(m.read_args, vec![(0x22, 4)]);
        assert_eq!(out, vec![9, 8, 7, 6]);
        assert_eq!(why, "old");
    }

    #[test]
    fn coinit_failure_and_positive_success() {
        let mut m = Mock::new();
        m.fail_at("co_initialize_ex_mta", -2147467259);
        let mut out = vec![7];
        let mut why = "old".to_string();
        assert!(!jpeg(&mut m, &[1, 2, 3], 1, 1, 0.5, &mut out, &mut why));
        assert_eq!(why, "cannot initialize COM");
        assert_eq!(m.calls, vec!["co_initialize_ex_mta"]);
        assert_eq!(out, vec![7]);
        assert!(m.factory_create_encoder_args.is_empty());
        assert!(m.stat_args.is_empty());

        let mut m = Mock::new();
        m.fail_at("co_initialize_ex_mta", 1);
        let bgr = vec![1, 2, 3, 4, 5, 6];
        let mut out = Vec::new();
        let mut why = "old".to_string();
        assert!(jpeg(&mut m, &bgr, 2, 1, 0.5, &mut out, &mut why));
        assert_eq!(m.calls, FULL_CALLS.to_vec());
        assert_eq!(out, vec![0xDE, 0xAD, 0xBE, 0xEF]);
        assert_eq!(why, "old");
        assert_eq!(m.calls.last(), Some(&"co_uninitialize"));
    }

    #[test]
    fn every_pipeline_stage_failure_reports_step_and_hr() {
        let failures = [
            ("create_wic_factory", "CoCreateInstance (WIC)"),
            ("create_stream_on_hglobal", "CreateStreamOnHGlobal"),
            ("factory_create_encoder", "CreateEncoder (JPEG)"),
            ("encoder_initialize", "IWICBitmapEncoder::Initialize"),
            ("encoder_create_new_frame", "CreateNewFrame"),
            ("frame_initialize", "IWICBitmapFrameEncode::Initialize"),
            ("frame_set_size", "SetSize"),
            ("frame_set_pixel_format", "SetPixelFormat"),
            ("frame_write_pixels", "WritePixels"),
            ("frame_commit", "IWICBitmapFrameEncode::Commit"),
            ("encoder_commit", "IWICBitmapEncoder::Commit"),
            ("stream_stat_size", "IStream::Stat"),
            ("stream_seek", "IStream::Seek"),
            ("stream_read", "IStream::Read"),
        ];
        let bgr = vec![1, 2, 3, 4, 5, 6];
        for (call_name, step) in failures {
            let idx = FULL_CALLS
                .iter()
                .position(|name| *name == call_name)
                .unwrap();
            let hr = if idx % 2 == 0 {
                E_FAIL
            } else {
                -2147024891
            };
            let mut m = Mock::new();
            m.fail_at(call_name, hr);
            let mut out = vec![7, 8, 9];
            let mut why = "old".to_string();
            assert!(
                !jpeg(&mut m, &bgr, 2, 1, 0.75, &mut out, &mut why),
                "{}",
                call_name
            );
            assert_eq!(
                why,
                format!("{} failed ({})", step, hr),
                "{}",
                call_name
            );
            let mut expected: Vec<&str> = FULL_CALLS[..=idx].to_vec();
            expected.push("co_uninitialize");
            assert_eq!(m.calls, expected, "{}", call_name);
            if call_name != "stream_read" {
                assert_eq!(out, vec![7, 8, 9], "{}", call_name);
            }
            assert_eq!(m.calls.last(), Some(&"co_uninitialize"));
        }
    }

    #[test]
    fn bag_write_failure_is_ignored_and_positive_hr_continues() {
        let mut m = Mock::new();
        m.fail_at("property_bag_write", E_FAIL);
        let bgr = vec![1, 2, 3, 4, 5, 6];
        let mut out = Vec::new();
        let mut why = "old".to_string();
        assert!(jpeg(&mut m, &bgr, 2, 1, 0.4, &mut out, &mut why));
        assert_eq!(m.calls, FULL_CALLS.to_vec());
        assert_eq!(why, "old");
        assert_eq!(out, vec![0xDE, 0xAD, 0xBE, 0xEF]);
        assert_eq!(
            m.bag_writes,
            vec![(0x55, "ImageQuality".to_string(), 0.4f32)]
        );

        let mut m = Mock::new();
        m.fail_at("frame_set_size", 1);
        let mut out = Vec::new();
        let mut why = "old".to_string();
        assert!(jpeg(&mut m, &bgr, 2, 1, 0.4, &mut out, &mut why));
        assert_eq!(m.calls, FULL_CALLS.to_vec());
        assert_eq!(m.set_size_args, vec![(0x44, 2, 1)]);
        assert_eq!(out, vec![0xDE, 0xAD, 0xBE, 0xEF]);
        assert_eq!(why, "old");
    }

    #[test]
    fn pixel_format_mismatch_and_failing_set_pixel_format() {
        let other = Guid {
            data1: 1,
            data2: 2,
            data3: 3,
            data4: [4; 8],
        };
        let idx = FULL_CALLS
            .iter()
            .position(|name| *name == "frame_set_pixel_format")
            .unwrap();
        let mut expected: Vec<&str> = FULL_CALLS[..=idx].to_vec();
        expected.push("co_uninitialize");
        let bgr = vec![1, 2, 3, 4, 5, 6];

        let mut m = Mock::new();
        m.pf_override = Some(other);
        let mut out = vec![7];
        let mut why = "old".to_string();
        assert!(!jpeg(&mut m, &bgr, 2, 1, 0.5, &mut out, &mut why));
        assert_eq!(
            why,
            "SetPixelFormat (not 24-bit BGR) failed (-2147467259)"
        );
        assert_eq!(m.calls, expected);
        assert_eq!(out, vec![7]);
        assert!(m.write_pixels_args.is_empty());
        assert!(m.frame_commit_args.is_empty());
        assert!(m.encoder_commit_args.is_empty());
        assert!(m.stat_args.is_empty());
        assert_eq!(
            m.set_pf_args,
            vec![(0x44, GUID_WIC_PIXEL_FORMAT_24BPP_BGR)]
        );

        let mut m = Mock::new();
        m.pf_override = Some(other);
        m.fail_at("frame_set_pixel_format", -2147024891);
        let mut out = vec![7];
        let mut why = "old".to_string();
        assert!(!jpeg(&mut m, &bgr, 2, 1, 0.5, &mut out, &mut why));
        assert_eq!(why, "SetPixelFormat failed (-2147024891)");
        assert_eq!(m.calls, expected);
        assert_eq!(out, vec![7]);
        assert!(m.write_pixels_args.is_empty());
    }

    #[test]
    fn read_shortfall_zero_read_and_resize_rules() {
        let bgr = vec![1, 2, 3, 4, 5, 6];

        let mut m = Mock::new();
        m.stat_size = 5;
        m.data = vec![1, 2, 3, 4];
        let mut out = Vec::new();
        let mut why = "old".to_string();
        assert!(!jpeg(&mut m, &bgr, 2, 1, 0.5, &mut out, &mut why));
        assert_eq!(why, "IStream::Read failed (-2147467259)");
        assert_eq!(m.calls, FULL_CALLS.to_vec());
        assert_eq!(m.read_args, vec![(0x22, 5)]);
        assert_eq!(out, vec![1, 2, 3, 4, 0]);

        let mut m = Mock::new();
        m.stat_size = 4;
        m.read_got = Some(0);
        let mut out = vec![7, 7];
        let mut why = "old".to_string();
        assert!(!jpeg(&mut m, &bgr, 2, 1, 0.5, &mut out, &mut why));
        assert_eq!(why, "IStream::Read failed (-2147467259)");
        assert_eq!(m.calls, FULL_CALLS.to_vec());
        assert_eq!(out, vec![7, 7, 0, 0]);

        let mut m = Mock::new();
        m.stat_size = 2;
        m.data = vec![1, 2, 3];
        m.read_got = Some(3);
        let mut out = Vec::new();
        let mut why = "old".to_string();
        assert!(!jpeg(&mut m, &bgr, 2, 1, 0.5, &mut out, &mut why));
        assert_eq!(why, "IStream::Read failed (-2147467259)");
        assert_eq!(out, vec![1, 2]);

        let mut m = Mock::new();
        m.stat_size = 0;
        m.data = Vec::new();
        let mut out = vec![5, 6];
        let mut why = "old".to_string();
        assert!(!jpeg(&mut m, &bgr, 2, 1, 0.5, &mut out, &mut why));
        assert_eq!(why, "IStream::Read failed (-2147467259)");
        assert_eq!(m.calls, FULL_CALLS.to_vec());
        assert_eq!(m.read_args, vec![(0x22, 0)]);
        assert!(out.is_empty());

        let mut m = Mock::new();
        m.fail_at("stream_read", -2147024882);
        m.stat_size = 3;
        let mut out = Vec::new();
        let mut why = "old".to_string();
        assert!(!jpeg(&mut m, &bgr, 2, 1, 0.5, &mut out, &mut why));
        assert_eq!(why, "IStream::Read failed (-2147024882)");
        assert_eq!(m.calls, FULL_CALLS.to_vec());
        assert_eq!(out, vec![0, 0, 0]);
    }
}
