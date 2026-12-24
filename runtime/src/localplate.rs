use std::collections::BTreeMap;

pub type Vehicle = u64;

pub const K_NO_GLYPHS: &str = "        ";
pub const K_PLATE_BUILD: u32 = 1794606036;
pub const K_PLATELESS_TYPE: u32 = 3;
pub const K_PLATE_NATIVE: u64 = 0x326D86CE4371B078;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    Memory,
    Game,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signature {
    ObjectFromRef,
    Visual,
    LookComp,
    Data,
    Encode,
    Decode,
    Apply,
}

impl Signature {
    pub const ALL: [Signature; 7] = [
        Signature::ObjectFromRef,
        Signature::Visual,
        Signature::LookComp,
        Signature::Data,
        Signature::Encode,
        Signature::Decode,
        Signature::Apply,
    ];

    pub fn what(self) -> &'static str {
        match self {
            Signature::ObjectFromRef => "object lookup",
            Signature::Visual => "vehicle visual",
            Signature::LookComp => "appearance lookup",
            Signature::Data => "plate data",
            Signature::Encode => "plate encoder",
            Signature::Decode => "plate decoder",
            Signature::Apply => "plate shader",
        }
    }

    pub fn rva(self) -> u32 {
        match self {
            Signature::ObjectFromRef => 0x00C51680,
            Signature::Visual => 0x04EC8C40,
            Signature::LookComp => 0x04E68150,
            Signature::Data => 0x0037D880,
            Signature::Encode => 0x038A34C0,
            Signature::Decode => 0x012941F0,
            Signature::Apply => 0x03D3B2B0,
        }
    }
}

pub trait Host {
    fn game_base(&mut self) -> u64;
    fn game_version(&mut self) -> u32;
    fn native_exists(&mut self, hash: u64) -> bool;
    fn head_matches(&mut self, base: u64, signature: Signature) -> bool;
    fn log(&mut self, line: &str);
    fn vehicle_valid(&mut self, vehicle: Vehicle) -> bool;
    fn does_entity_exist(&mut self, vehicle: Vehicle) -> bool;
    fn is_entity_vehicle(&mut self, vehicle: Vehicle) -> bool;
    fn vehicle_object(&mut self, vehicle: Vehicle) -> Option<(u64, u32)>;
    fn vehicle_plate_type(&mut self, vehicle: Vehicle) -> Result<u32, Fault>;
    fn visual(&mut self, id: u32) -> Result<u64, Fault>;
    fn mods(&mut self, id: u32) -> Result<u64, Fault>;
    fn data(&mut self, owner: u64) -> Result<u64, Fault>;
    fn encode(&mut self, data: u64, text: &str, start: i32, count: i32) -> Result<i32, Fault>;
    fn decode(&mut self, data: u64) -> Result<u64, Fault>;
    fn apply(&mut self, owner: u64, data: u64) -> Result<(), Fault>;
    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> Result<bool, Fault>;
    fn write_bytes(&mut self, addr: u64, data: &[u8]) -> Result<(), Fault>;

    fn read_u64(&mut self, addr: u64, out: &mut u64) -> Result<bool, Fault> {
        let mut bytes = [0u8; 8];
        if !self.read_bytes(addr, &mut bytes)? {
            return Ok(false);
        }
        *out = u64::from_le_bytes(bytes);
        Ok(true)
    }
}

pub fn plausible_ptr(ptr: u64) -> bool {
    ptr > 0x10000 && (ptr & 7) == 0
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Text {
    pub bytes: [u8; 9],
}

impl Text {
    pub fn trimmed(&self) -> String {
        let s = &self.bytes[..8];
        let end = s.iter().position(|&b| b == 0).unwrap_or(8);
        let slice = &s[..end];
        let Some(start) = slice.iter().position(|&b| b != b' ') else {
            return String::new();
        };
        let Some(last) = slice.iter().rposition(|&b| b != b' ') else {
            return String::new();
        };
        String::from_utf8_lossy(&slice[start..=last]).into_owned()
    }

    pub fn matches(&self, wanted: &str) -> bool {
        let mut first = 0usize;
        let mut end = 8usize;
        while first < end && self.bytes[first] == b' ' {
            first += 1;
        }
        while end > first && self.bytes[end - 1] == b' ' {
            end -= 1;
        }
        let wanted = wanted.as_bytes();
        wanted.len() == end - first && self.bytes[first..end] == *wanted
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Edit {
    pub id: u32,
    pub object: u64,
    pub owner: u64,
    pub data: u64,
    pub mods: u64,
    pub glyphs: u64,
    pub cache: [u8; 9],
    pub encoding: bool,
    pub applying: bool,
}

#[derive(Debug, Default)]
pub struct LocalPlate {
    blanked: BTreeMap<u32, u64>,
    disabled: bool,
}

impl LocalPlate {
    pub fn new() -> Self {
        LocalPlate::default()
    }

    pub fn blanked(&self, edit: &Edit) -> bool {
        self.blanked.get(&edit.id).copied() == Some(edit.object)
    }

    pub fn remember(&mut self, edit: &Edit, blank: bool) {
        if blank {
            self.blanked.insert(edit.id, edit.object);
        } else {
            self.blanked.remove(&edit.id);
        }
    }

    pub fn change<H: Host>(
        &mut self,
        host: &mut H,
        vehicle: Vehicle,
        wanted: &str,
        before: &mut Text,
        after: &mut Text,
        blank: &mut bool,
        edit: &mut Edit,
        fault: &mut bool,
        pending: &mut bool,
    ) -> Option<&'static str> {
        match self.change_inner(
            host, vehicle, wanted, before, after, blank, edit, pending,
        ) {
            Ok(problem) => problem,
            Err(_) => {
                *fault = true;
                Some("Game plate call failed.")
            }
        }
    }

    fn change_inner<H: Host>(
        &mut self,
        host: &mut H,
        vehicle: Vehicle,
        wanted: &str,
        before: &mut Text,
        after: &mut Text,
        blank: &mut bool,
        edit: &mut Edit,
        pending: &mut bool,
    ) -> Result<Option<&'static str>, Fault> {
        if !host.vehicle_valid(vehicle)
            || !host.does_entity_exist(vehicle)
            || !host.is_entity_vehicle(vehicle)
        {
            return Ok(Some("The requested vehicle is unavailable."));
        }
        let Some((object, id)) = host.vehicle_object(vehicle) else {
            *pending = true;
            return Ok(Some("The requested vehicle is not ready."));
        };
        edit.object = object;
        edit.id = id;
        if host.vehicle_plate_type(vehicle)? == K_PLATELESS_TYPE {
            return Ok(Some("This vehicle has no plate."));
        }

        let visual = host.visual(edit.id)?;
        let mut owner = 0u64;
        if !plausible_ptr(visual)
            || !host.read_u64(visual + 8, &mut owner)?
            || owner < 0x10000
        {
            *pending = true;
            return Ok(Some("Vehicle appearance is not ready."));
        }
        edit.owner = owner;
        edit.data = host.data(owner)?;
        let mut font = 0u64;
        let mut meta = 0u64;
        if !plausible_ptr(edit.data)
            || !host.read_u64(edit.data + 0x88, &mut font)?
            || !plausible_ptr(font)
            || !host.read_u64(font + 0x10, &mut meta)?
            || meta == 0
        {
            *pending = true;
            return Ok(Some("No plate data or font on this vehicle."));
        }
        if !read_text(host, edit.data, before)? {
            return Ok(Some("Could not read the vehicle's plate."));
        }
        if wanted.is_empty() {
            *blank = before.matches("") && self.blanked(edit);
            return Ok(None);
        }
        *blank = crate::plate::BLANK == wanted;

        edit.mods = host.mods(edit.id)?;
        let mut mods_ready = plausible_ptr(edit.mods);
        if mods_ready {
            let mut cache = [0u8; 9];
            if !host.read_bytes(edit.mods + 0x508, &mut cache)? {
                mods_ready = false;
            }
            edit.cache = cache;
            let mut glyphs = 0u64;
            if !host.read_u64(edit.data + 0x80, &mut glyphs)? {
                mods_ready = false;
            }
            edit.glyphs = glyphs;
        }
        if !mods_ready {
            *pending = true;
            return Ok(Some("Vehicle mod data is not ready."));
        }

        edit.encoding = true;
        let target = if *blank { K_NO_GLYPHS } else { wanted };
        host.encode(edit.data, target, 0, 8)?;
        let mut encoded = Text::default();
        if !read_text(host, edit.data, &mut encoded)?
            || !encoded.matches(if *blank { "" } else { wanted })
        {
            return Ok(Some("The game could not encode this plate."));
        }
        edit.applying = true;
        host.apply(edit.owner, edit.data)?;
        if !current(host, vehicle, edit)? {
            return Ok(Some("Vehicle appearance changed during the plate update."));
        }
        host.write_bytes(edit.mods + 0x508, &encoded.bytes[..8])?;
        host.write_bytes(edit.mods + 0x510, &[edit.cache[8] | 1])?;
        let mut after_text = Text::default();
        let mut cache = [0u8; 9];
        if !read_text(host, edit.data, &mut after_text)? {
            return Ok(Some("Plate verification failed."));
        }
        *after = after_text;
        if after.bytes[..8] != encoded.bytes[..8]
            || !host.read_bytes(edit.mods + 0x508, &mut cache)?
            || cache[..8] != encoded.bytes[..8]
            || cache[8] != (edit.cache[8] | 1)
        {
            return Ok(Some("Plate verification failed."));
        }
        Ok(None)
    }

    pub fn run<H: Host>(
        &mut self,
        host: &mut H,
        vehicle: Vehicle,
        text: &str,
        message: &mut String,
        actual: &mut String,
        pending: &mut bool,
        disabled: &mut bool,
    ) -> bool {
        let mut before = Text::default();
        let mut after = Text::default();
        let mut edit = Edit::default();
        let mut blank = false;
        let problem = self.change(
            host,
            vehicle,
            text,
            &mut before,
            &mut after,
            &mut blank,
            &mut edit,
            disabled,
            pending,
        );
        if let Some(problem) = problem {
            *message = problem.to_string();
            if edit.encoding && !restore(host, vehicle, &edit, *disabled) {
                *disabled = true;
                message.push_str(" Could not restore the previous plate.");
            }
            if *disabled {
                host.log(&format!("plate: disabled, {}", message));
            }
            return false;
        }
        if !text.is_empty() {
            self.remember(&edit, blank);
        }
        *actual = if blank {
            crate::plate::BLANK.to_string()
        } else if text.is_empty() {
            before.trimmed()
        } else {
            after.trimmed()
        };
        message.clear();
        true
    }

    pub fn supported<H: Host>(&mut self, host: &mut H, base: &mut u64) -> bool {
        match supported_inner(host, base) {
            Ok(true) => true,
            Ok(false) => false,
            Err(_) => {
                host.log("plate: disabled, could not check the game build");
                false
            }
        }
    }

    pub fn set<H: Host>(
        &mut self,
        host: &mut H,
        vehicle: Vehicle,
        text: &str,
        message: &mut String,
        actual: &mut String,
        pending: &mut bool,
    ) -> bool {
        actual.clear();
        *pending = false;
        let mut base = 0u64;
        if self.disabled || !self.supported(host, &mut base) {
            self.disabled = true;
            *message = "Vehicle plates disabled for this session.".to_string();
            return false;
        }
        let mut disabled = false;
        self.run(
            host, vehicle, text, message, actual, pending, &mut disabled,
        )
    }
}

fn supported_inner<H: Host>(host: &mut H, base: &mut u64) -> Result<bool, Fault> {
    *base = host.game_base();
    if host.game_version() != K_PLATE_BUILD || *base == 0 || !host.native_exists(K_PLATE_NATIVE) {
        host.log("plate: disabled, need build 1.0.2.1 and GET_VEHICLE_PLATE_TYPE");
        return Ok(false);
    }
    for signature in Signature::ALL {
        if !host.head_matches(*base, signature) {
            host.log(&format!(
                "plate: disabled, {} at +0x{:X} differs from build 1.0.2.1",
                signature.what(),
                signature.rva()
            ));
            return Ok(false);
        }
    }
    Ok(true)
}

fn read_text<H: Host>(host: &mut H, data: u64, out: &mut Text) -> Result<bool, Fault> {
    let ascii = host.decode(data)?;
    if ascii == 0 {
        return Ok(false);
    }
    let mut bytes = [0u8; 8];
    if !host.read_bytes(ascii, &mut bytes)? {
        return Ok(false);
    }
    out.bytes[..8].copy_from_slice(&bytes);
    out.bytes[8] = 0;
    Ok(true)
}

fn current<H: Host>(host: &mut H, vehicle: Vehicle, edit: &Edit) -> Result<bool, Fault> {
    let Some((object, id)) = host.vehicle_object(vehicle) else {
        return Ok(false);
    };
    if object != edit.object || id != edit.id {
        return Ok(false);
    }
    let visual = host.visual(id)?;
    let mut owner = 0u64;
    if !plausible_ptr(visual) || !host.read_u64(visual + 8, &mut owner)? || owner != edit.owner {
        return Ok(false);
    }
    Ok(host.data(owner)? == edit.data && host.mods(id)? == edit.mods)
}

pub fn restore<H: Host>(host: &mut H, vehicle: Vehicle, edit: &Edit, fault: bool) -> bool {
    match restore_inner(host, vehicle, edit, fault) {
        Ok(result) => result,
        Err(_) => false,
    }
}

fn restore_inner<H: Host>(
    host: &mut H,
    vehicle: Vehicle,
    edit: &Edit,
    fault: bool,
) -> Result<bool, Fault> {
    if !current(host, vehicle, edit)? {
        return Ok(false);
    }
    host.write_bytes(edit.data + 0x80, &edit.glyphs.to_le_bytes())?;
    if edit.applying {
        host.write_bytes(edit.mods + 0x508, &edit.cache)?;
        if !fault {
            if host.apply(edit.owner, edit.data).is_err() {
                return Ok(false);
            }
        }
    }
    let mut glyphs = 0u64;
    if !host.read_u64(edit.data + 0x80, &mut glyphs)? || glyphs != edit.glyphs {
        return Ok(false);
    }
    let mut cache = [0u8; 9];
    if !host.read_bytes(edit.mods + 0x508, &mut cache)? || cache != edit.cache {
        return Ok(false);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STORAGE_ADDR: u64 = 0x10_0000;
    const PLATE_ADDR: u64 = 0x20_0000;
    const VISUAL_ADDR: u64 = 0x30_0000;
    const FONT_ADDR: u64 = 0x40_0000;
    const SCRATCH_ADDR: u64 = 0x50_0000;
    const OWNER_TAG: u64 = 0x12003;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Fail {
        None,
        MissingData,
        MissingMods,
        Encode,
        Shader,
        Cache,
        Fault,
        Replace,
    }

    struct Mock {
        storage: Vec<u8>,
        plate: Vec<u8>,
        visual: Vec<u8>,
        font: Vec<u8>,
        scratch: [u8; 8],
        fail: Fail,
        damage_cache: bool,
        applies: u32,
        visuals: u32,
        last_text: String,
        replaced: bool,
        version: u32,
        have_native: bool,
        signatures: u32,
        mismatch: Option<Signature>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                storage: vec![0u8; 0x520],
                plate: vec![0u8; 0x90],
                visual: vec![0u8; 0x10],
                font: vec![0u8; 0x18],
                scratch: [0u8; 8],
                fail: Fail::None,
                damage_cache: false,
                applies: 0,
                visuals: 0,
                last_text: String::new(),
                replaced: false,
                version: K_PLATE_BUILD,
                have_native: true,
                signatures: 0,
                mismatch: None,
                logs: Vec::new(),
            }
        }

        fn region(&self, addr: u64, len: usize) -> Option<&[u8]> {
            let end = addr.checked_add(len as u64)?;
            if addr >= STORAGE_ADDR && end <= STORAGE_ADDR + self.storage.len() as u64 {
                let off = (addr - STORAGE_ADDR) as usize;
                return Some(&self.storage[off..off + len]);
            }
            if addr >= PLATE_ADDR && end <= PLATE_ADDR + self.plate.len() as u64 {
                let off = (addr - PLATE_ADDR) as usize;
                return Some(&self.plate[off..off + len]);
            }
            if addr >= VISUAL_ADDR && end <= VISUAL_ADDR + self.visual.len() as u64 {
                let off = (addr - VISUAL_ADDR) as usize;
                return Some(&self.visual[off..off + len]);
            }
            if addr >= FONT_ADDR && end <= FONT_ADDR + self.font.len() as u64 {
                let off = (addr - FONT_ADDR) as usize;
                return Some(&self.font[off..off + len]);
            }
            if addr >= SCRATCH_ADDR && end <= SCRATCH_ADDR + self.scratch.len() as u64 {
                let off = (addr - SCRATCH_ADDR) as usize;
                return Some(&self.scratch[off..off + len]);
            }
            None
        }

        fn region_mut(&mut self, addr: u64, len: usize) -> Option<&mut [u8]> {
            let end = addr.checked_add(len as u64)?;
            if addr >= STORAGE_ADDR && end <= STORAGE_ADDR + self.storage.len() as u64 {
                let off = (addr - STORAGE_ADDR) as usize;
                return Some(&mut self.storage[off..off + len]);
            }
            if addr >= PLATE_ADDR && end <= PLATE_ADDR + self.plate.len() as u64 {
                let off = (addr - PLATE_ADDR) as usize;
                return Some(&mut self.plate[off..off + len]);
            }
            if addr >= VISUAL_ADDR && end <= VISUAL_ADDR + self.visual.len() as u64 {
                let off = (addr - VISUAL_ADDR) as usize;
                return Some(&mut self.visual[off..off + len]);
            }
            if addr >= FONT_ADDR && end <= FONT_ADDR + self.font.len() as u64 {
                let off = (addr - FONT_ADDR) as usize;
                return Some(&mut self.font[off..off + len]);
            }
            if addr >= SCRATCH_ADDR && end <= SCRATCH_ADDR + self.scratch.len() as u64 {
                let off = (addr - SCRATCH_ADDR) as usize;
                return Some(&mut self.scratch[off..off + len]);
            }
            None
        }

        fn write_u64(&mut self, addr: u64, value: u64) {
            self.write_bytes(addr, &value.to_le_bytes()).unwrap();
        }

        fn set_glyphs(&mut self, text: &str) {
            let bytes = text.as_bytes();
            for i in 0..8 {
                self.plate[0x80 + i] = bytes.get(i).copied().unwrap_or(b' ') ^ 0x80;
            }
        }

        fn set_glyphs_bytes(&mut self, bytes: &[u8; 8]) {
            for i in 0..8 {
                self.plate[0x80 + i] = bytes[i] ^ 0x80;
            }
        }
    }

    impl Host for Mock {
        fn game_base(&mut self) -> u64 {
            STORAGE_ADDR
        }

        fn game_version(&mut self) -> u32 {
            self.version
        }

        fn native_exists(&mut self, hash: u64) -> bool {
            self.have_native && hash == K_PLATE_NATIVE
        }

        fn head_matches(&mut self, base: u64, signature: Signature) -> bool {
            self.signatures += 1;
            base == STORAGE_ADDR && self.mismatch != Some(signature)
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }

        fn vehicle_valid(&mut self, vehicle: Vehicle) -> bool {
            vehicle != 0
        }

        fn does_entity_exist(&mut self, vehicle: Vehicle) -> bool {
            vehicle != 2
        }

        fn is_entity_vehicle(&mut self, vehicle: Vehicle) -> bool {
            vehicle != 3
        }

        fn vehicle_object(&mut self, vehicle: Vehicle) -> Option<(u64, u32)> {
            if vehicle == 4 {
                return None;
            }
            let object = if self.replaced { VISUAL_ADDR } else { STORAGE_ADDR };
            Some((object, 42))
        }

        fn vehicle_plate_type(&mut self, vehicle: Vehicle) -> Result<u32, Fault> {
            if vehicle == 6 {
                return Err(Fault::Game);
            }
            Ok(if vehicle == 5 { 3 } else { 2 })
        }

        fn visual(&mut self, id: u32) -> Result<u64, Fault> {
            assert_eq!(id, 42);
            self.visuals += 1;
            Ok(VISUAL_ADDR)
        }

        fn mods(&mut self, id: u32) -> Result<u64, Fault> {
            assert_eq!(id, 42);
            if self.fail == Fail::MissingMods {
                Ok(0)
            } else {
                Ok(STORAGE_ADDR)
            }
        }

        fn data(&mut self, owner: u64) -> Result<u64, Fault> {
            assert_eq!(owner, OWNER_TAG);
            if self.fail == Fail::MissingData {
                Ok(0)
            } else {
                Ok(PLATE_ADDR)
            }
        }

        fn encode(&mut self, data: u64, text: &str, start: i32, count: i32) -> Result<i32, Fault> {
            assert_eq!(data, PLATE_ADDR);
            assert_eq!(start, 0);
            assert_eq!(count, 8);
            self.last_text = text.to_string();
            let bytes = text.as_bytes();
            let len = bytes.len();
            let mut centred = [b' '; 8];
            let at = (8 - len) / 2;
            centred[at..at + len].copy_from_slice(bytes);
            if self.fail == Fail::Encode {
                self.set_glyphs("INVALID ");
            } else {
                self.set_glyphs_bytes(&centred);
            }
            Ok(0)
        }

        fn decode(&mut self, data: u64) -> Result<u64, Fault> {
            assert_eq!(data, PLATE_ADDR);
            if self.damage_cache {
                self.storage[0x508] ^= 1;
            }
            self.damage_cache = false;
            for i in 0..8 {
                self.scratch[i] = self.plate[0x80 + i] ^ 0x80;
            }
            Ok(SCRATCH_ADDR)
        }

        fn apply(&mut self, owner: u64, data: u64) -> Result<(), Fault> {
            assert_eq!(owner, OWNER_TAG);
            assert_eq!(data, PLATE_ADDR);
            self.applies += 1;
            if self.fail == Fail::Fault {
                return Err(Fault::Game);
            }
            if self.fail == Fail::Shader || self.fail == Fail::Replace {
                self.set_glyphs("CORRUPT ");
            }
            if self.fail == Fail::Replace {
                self.replaced = true;
            }
            self.damage_cache = self.fail == Fail::Cache;
            self.fail = Fail::None;
            Ok(())
        }

        fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> Result<bool, Fault> {
            match self.region(addr, out.len()) {
                Some(src) => {
                    out.copy_from_slice(src);
                    Ok(true)
                }
                None => Ok(false),
            }
        }

        fn write_bytes(&mut self, addr: u64, data: &[u8]) -> Result<(), Fault> {
            match self.region_mut(addr, data.len()) {
                Some(dest) => {
                    dest.copy_from_slice(data);
                    Ok(())
                }
                None => Err(Fault::Memory),
            }
        }
    }

    struct Harness {
        plates: LocalPlate,
        host: Mock,
        message: String,
        actual: String,
        pending: bool,
        disabled: bool,
    }

    impl Harness {
        fn new() -> Self {
            Harness {
                plates: LocalPlate::new(),
                host: Mock::new(),
                message: String::new(),
                actual: String::new(),
                pending: false,
                disabled: false,
            }
        }

        fn apply(&mut self, text: &str, error: Fail, handle: Vehicle) -> bool {
            self.host.fail = error;
            self.disabled = false;
            self.pending = false;
            self.actual.clear();
            self.plates.run(
                &mut self.host,
                handle,
                text,
                &mut self.message,
                &mut self.actual,
                &mut self.pending,
                &mut self.disabled,
            )
        }
    }

    #[test]
    fn text_trims_and_matches_spaces() {
        let mut text = Text::default();
        text.bytes[..8].copy_from_slice(b" AB 123 ");
        assert_eq!(text.trimmed(), "AB 123");
        assert!(text.matches("AB 123"));
        assert!(!text.matches("AB 12"));
        let blank = Text::default();
        assert_eq!(blank.trimmed(), "");
        assert!(!blank.matches(""));
        let spaces = Text {
            bytes: *b"        \0",
        };
        assert_eq!(spaces.trimmed(), "");
        assert!(spaces.matches(""));
        assert_eq!(K_NO_GLYPHS.len(), 8);
    }

    #[test]
    fn plate_read_write_restore_and_blank_tracking() {
        let mut h = Harness::new();
        let mut base = 0u64;
        h.host.version = 0;
        assert!(!h.plates.supported(&mut h.host, &mut base) && h.host.signatures == 0);
        h.host.version = K_PLATE_BUILD;
        h.host.have_native = false;
        assert!(!h.plates.supported(&mut h.host, &mut base) && h.host.signatures == 0);
        h.host.have_native = true;
        assert!(h.plates.supported(&mut h.host, &mut base) && h.host.signatures == 7);

        h.host.write_u64(VISUAL_ADDR + 8, OWNER_TAG);
        h.host.write_u64(PLATE_ADDR + 0x88, FONT_ADDR);
        h.host.write_u64(FONT_ADDR + 0x10, STORAGE_ADDR);
        h.host.storage[0x510] = 0x88;
        h.host.set_glyphs(" AB 123 ");

        for handle in [0u64, 2, 3, 5] {
            assert!(!h.apply("SN", Fail::None, handle) && !h.pending && !h.disabled);
        }
        assert!(!h.apply("SN", Fail::None, 4) && h.pending);
        assert!(!h.apply("SN", Fail::None, 6) && h.disabled && h.host.visuals == 0);
        assert!(h.apply("", Fail::MissingMods, 1) && h.actual == "AB 123" && h.host.applies == 0);
        for error in [Fail::MissingData, Fail::MissingMods] {
            assert!(
                !h.apply("SN", error, 1)
                    && h.pending
                    && !h.disabled
                    && h.host.applies == 0
            );
        }
        h.host.write_u64(FONT_ADDR + 0x10, 0);
        assert!(!h.apply("SN", Fail::None, 1) && h.pending && h.host.applies == 0);
        h.host.write_u64(FONT_ADDR + 0x10, STORAGE_ADDR);
        assert!(
            !h.apply("SN", Fail::Encode, 1)
                && !h.pending
                && !h.disabled
                && h.host.applies == 0
                && h.apply("", Fail::None, 1)
                && h.actual == "AB 123"
        );
        assert!(h.apply("SN1234", Fail::None, 1) && h.host.applies == 1 && h.actual == "SN1234");
        assert_eq!(&h.host.storage[0x508..0x510], b" SN1234 ");
        assert_eq!(h.host.storage[0x510], 0x89);
        for error in [Fail::Shader, Fail::Cache, Fail::Fault] {
            let before = h.host.applies;
            assert!(
                !h.apply("AB 12", error, 1)
                    && h.disabled == (error == Fail::Fault)
                    && !h.pending
            );
            assert_eq!(
                h.host.applies,
                before + if h.disabled { 1 } else { 2 }
            );
            assert!(
                h.apply("", Fail::None, 1)
                    && h.actual == "SN1234"
                    && &h.host.storage[0x508..0x510] == b" SN1234 "
                    && h.host.storage[0x510] == 0x89
            );
        }
        assert!(h.apply("SN 12345", Fail::None, 1) && h.actual == "SN 12345");
        assert!(
            h.apply(" ", Fail::None, 1)
                && h.actual == " "
                && h.host.last_text == K_NO_GLYPHS
        );
        assert_eq!(&h.host.storage[0x508..0x510], b"        ");
        assert_eq!(h.host.storage[0x510], 0x89);
        assert!(h.apply("", Fail::None, 1) && h.actual == " ");
        h.host.storage[0x510] = 0x88;
        assert!(h.apply("", Fail::None, 1) && h.actual == " ");
        h.host.replaced = true;
        assert!(h.apply("", Fail::None, 1) && h.actual.is_empty());
        h.host.replaced = false;
        h.host.set_glyphs(" DA1 75D");
        assert!(h.apply("", Fail::None, 1) && h.actual == "DA1 75D");
        h.host.set_glyphs("        ");
        assert!(
            !h.apply(" ", Fail::Encode, 1)
                && !h.disabled
                && h.apply("", Fail::None, 1)
                && h.actual == " "
        );
        assert!(h.apply("A", Fail::None, 1) && h.actual == "A");
        h.host.set_glyphs("        ");
        assert!(h.apply("", Fail::None, 1) && h.actual.is_empty());
        assert!(h.apply("A", Fail::None, 1));
        assert!(
            !h.apply("SN", Fail::Replace, 1)
                && h.disabled
                && &h.host.storage[0x508..0x510] == b"   A    "
        );
        assert!(h.apply("", Fail::None, 1) && h.actual == "CORRUPT");

        h.host.mismatch = Some(Signature::Apply);
        h.pending = true;
        assert!(
            !h.plates.set(
                &mut h.host,
                1,
                "",
                &mut h.message,
                &mut h.actual,
                &mut h.pending,
            ) && !h.pending
                && h.actual.is_empty()
        );
        h.host.mismatch = None;
        let checked = h.host.signatures;
        assert!(
            !h.plates.set(
                &mut h.host,
                1,
                "",
                &mut h.message,
                &mut h.actual,
                &mut h.pending,
            ) && h.host.signatures == checked
        );
    }
}

