use std::fmt;

const MACHINE_AMD64: u16 = 0x8664;
const OPTIONAL_PE32_PLUS: u16 = 0x20B;
const EXPORT_DIRECTORY_INDEX: usize = 0;
const EXCEPTION_DIRECTORY_INDEX: usize = 3;
const MAX_EXPORT_NAME: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeError {
    Truncated,
    BadDosMagic,
    BadNtSignature,
    UnsupportedMachine(u16),
    UnsupportedOptionalMagic(u16),
    InvalidSizeOfImage,
    BadExportTable,
    InvalidExportName,
    InvalidSectionName,
}

impl fmt::Display for PeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PeError::Truncated => f.write_str("PE data is truncated"),
            PeError::BadDosMagic => f.write_str("missing MZ header"),
            PeError::BadNtSignature => f.write_str("missing PE signature"),
            PeError::UnsupportedMachine(m) => write!(f, "unsupported machine 0x{m:04X}"),
            PeError::UnsupportedOptionalMagic(m) => write!(f, "unsupported optional header magic 0x{m:04X}"),
            PeError::InvalidSizeOfImage => f.write_str("invalid SizeOfImage"),
            PeError::BadExportTable => f.write_str("malformed export directory"),
            PeError::InvalidExportName => f.write_str("invalid export name"),
            PeError::InvalidSectionName => f.write_str("invalid section name"),
        }
    }
}

impl std::error::Error for PeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Section<'a> {
    pub name: &'a str,
    pub virtual_size: u32,
    pub virtual_address: u32,
    pub size_of_raw_data: u32,
    pub pointer_to_raw_data: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Export<'a> {
    pub name: &'a str,
    pub ordinal: u32,
    pub rva: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct PeImage<'a> {
    data: &'a [u8],
    nt_offset: usize,
    size_of_optional_header: usize,
    section_count: u16,
    sections_offset: usize,
    timestamp: u32,
    size_of_image: u32,
    entry_point: u32,
    export_rva: u32,
    export_size: u32,
    exception_rva: u32,
    exception_size: u32,
}

impl<'a> PeImage<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, PeError> {
        if data.len() < 0x40 {
            return Err(PeError::Truncated);
        }
        if data[0..2] != *b"MZ" {
            return Err(PeError::BadDosMagic);
        }
        let nt_offset = read_u32(data, 0x3C)? as usize;
        let nt_end = nt_offset.checked_add(24).ok_or(PeError::Truncated)?;
        if nt_end > data.len() {
            return Err(PeError::Truncated);
        }
        if data[nt_offset..nt_offset + 4] != *b"PE\0\0" {
            return Err(PeError::BadNtSignature);
        }
        let machine = read_u16(data, nt_offset + 4)?;
        if machine != MACHINE_AMD64 {
            return Err(PeError::UnsupportedMachine(machine));
        }
        let section_count = read_u16(data, nt_offset + 6)?;
        let timestamp = read_u32(data, nt_offset + 8)?;
        let size_of_optional_header = read_u16(data, nt_offset + 20)? as usize;
        if size_of_optional_header < 112 {
            return Err(PeError::Truncated);
        }
        let optional_offset = nt_offset + 24;
        let optional_end = optional_offset.checked_add(size_of_optional_header).ok_or(PeError::Truncated)?;
        if optional_end > data.len() {
            return Err(PeError::Truncated);
        }
        let sections_end = section_count as usize * 40;
        let sections_end = optional_end.checked_add(sections_end).ok_or(PeError::Truncated)?;
        if sections_end > data.len() {
            return Err(PeError::Truncated);
        }
        let magic = read_u16(data, optional_offset)?;
        if magic != OPTIONAL_PE32_PLUS {
            return Err(PeError::UnsupportedOptionalMagic(magic));
        }
        let entry_point = read_u32(data, optional_offset + 16)?;
        let size_of_image = read_u32(data, optional_offset + 56)?;
        if size_of_image == 0 || size_of_image as usize > data.len() {
            return Err(PeError::InvalidSizeOfImage);
        }
        let number_of_rva_and_sizes = read_u32(data, optional_offset + 108)? as usize;
        let dir_count = if size_of_optional_header >= 112 {
            number_of_rva_and_sizes.min((size_of_optional_header - 112) / 8)
        } else {
            0
        };
        let data_directory = |index: usize| -> Result<(u32, u32), PeError> {
            if index >= dir_count {
                return Ok((0, 0));
            }
            let dir = optional_offset + 112 + index * 8;
            Ok((read_u32(data, dir)?, read_u32(data, dir + 4)?))
        };
        let (export_rva, export_size) = data_directory(EXPORT_DIRECTORY_INDEX)?;
        let (exception_rva, exception_size) = data_directory(EXCEPTION_DIRECTORY_INDEX)?;
        Ok(PeImage {
            data,
            nt_offset,
            size_of_optional_header,
            section_count,
            sections_offset: optional_end,
            timestamp,
            size_of_image,
            entry_point,
            export_rva,
            export_size,
            exception_rva,
            exception_size,
        })
    }

    pub fn data(&self) -> &'a [u8] {
        self.data
    }

    pub fn nt_offset(&self) -> usize {
        self.nt_offset
    }

    pub fn size_of_optional_header(&self) -> usize {
        self.size_of_optional_header
    }

    pub fn section_count(&self) -> u16 {
        self.section_count
    }

    pub fn timestamp(&self) -> u32 {
        self.timestamp
    }

    pub fn size_of_image(&self) -> u32 {
        self.size_of_image
    }

    pub fn entry_point(&self) -> u32 {
        self.entry_point
    }

    pub fn export_directory(&self) -> (u32, u32) {
        (self.export_rva, self.export_size)
    }

    pub fn exception_directory(&self) -> (u32, u32) {
        (self.exception_rva, self.exception_size)
    }

    pub fn sections(&self) -> Result<Vec<Section<'a>>, PeError> {
        let mut out = Vec::with_capacity(self.section_count as usize);
        for index in 0..self.section_count as usize {
            let offset = self.sections_offset + index * 40;
            let raw_name = self.data.get(offset..offset + 8).ok_or(PeError::Truncated)?;
            let end = raw_name.iter().position(|&byte| byte == 0).unwrap_or(raw_name.len());
            let name = std::str::from_utf8(&raw_name[..end]).map_err(|_| PeError::InvalidSectionName)?;
            let virtual_size = read_u32(self.data, offset + 8)?;
            let virtual_address = read_u32(self.data, offset + 12)?;
            let size_of_raw_data = read_u32(self.data, offset + 16)?;
            let pointer_to_raw_data = read_u32(self.data, offset + 20)?;
            out.push(Section { name, virtual_size, virtual_address, size_of_raw_data, pointer_to_raw_data });
        }
        Ok(out)
    }

    pub fn exports(&self) -> Result<Vec<Export<'a>>, PeError> {
        if self.export_rva == 0 || self.export_size == 0 {
            return Ok(Vec::new());
        }
        let dir = self.rva_slice(self.export_rva, 40)?;
        let name_rva = read_u32(dir, 12)?;
        let base = read_u32(dir, 16)?;
        let number_of_functions = read_u32(dir, 20)? as usize;
        let number_of_names = read_u32(dir, 24)? as usize;
        let functions_rva = read_u32(dir, 28)?;
        let names_rva = read_u32(dir, 32)?;
        let ordinals_rva = read_u32(dir, 36)?;
        if number_of_names == 0 {
            return Ok(Vec::new());
        }
        let _ = self.rva_cstr(name_rva, MAX_EXPORT_NAME)?;
        let functions = self.rva_slice(functions_rva, checked_mul(number_of_functions, 4)?)?;
        let names = self.rva_slice(names_rva, checked_mul(number_of_names, 4)?)?;
        let ordinals = self.rva_slice(ordinals_rva, checked_mul(number_of_names, 2)?)?;
        let mut out = Vec::with_capacity(number_of_names.min(4096));
        for index in 0..number_of_names {
            let export_name_rva = read_u32(names, index * 4)?;
            let ordinal_index = read_u16(ordinals, index * 2)? as usize;
            if ordinal_index >= number_of_functions {
                return Err(PeError::BadExportTable);
            }
            let function_rva = read_u32(functions, ordinal_index * 4)?;
            let name = self.rva_cstr(export_name_rva, MAX_EXPORT_NAME)?;
            let name = std::str::from_utf8(name).map_err(|_| PeError::InvalidExportName)?;
            let ordinal = base.checked_add(ordinal_index as u32).ok_or(PeError::BadExportTable)?;
            out.push(Export { name, ordinal, rva: function_rva });
        }
        Ok(out)
    }

    pub fn export_by_name(&self, name: &str) -> Result<Option<u32>, PeError> {
        Ok(self.exports()?.into_iter().find(|entry| entry.name == name).map(|entry| entry.rva))
    }

    pub fn export_by_ordinal(&self, ordinal: u32) -> Result<Option<u32>, PeError> {
        Ok(self.exports()?.into_iter().find(|entry| entry.ordinal == ordinal).map(|entry| entry.rva))
    }

    fn rva_slice(&self, rva: u32, len: usize) -> Result<&'a [u8], PeError> {
        let start = rva as usize;
        let end = start.checked_add(len).ok_or(PeError::Truncated)?;
        self.data.get(start..end).ok_or(PeError::Truncated)
    }

    fn rva_cstr(&self, rva: u32, limit: usize) -> Result<&'a [u8], PeError> {
        let start = rva as usize;
        let tail = self.data.get(start..).ok_or(PeError::Truncated)?;
        let scan = &tail[..tail.len().min(limit)];
        let end = scan.iter().position(|&byte| byte == 0).ok_or(PeError::InvalidExportName)?;
        Ok(&scan[..end])
    }
}

fn checked_mul(a: usize, b: usize) -> Result<usize, PeError> {
    a.checked_mul(b).ok_or(PeError::BadExportTable)
}

fn read_u16(data: &[u8], offset: usize) -> Result<u16, PeError> {
    let bytes = data.get(offset..offset.checked_add(2).ok_or(PeError::Truncated)?).ok_or(PeError::Truncated)?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32(data: &[u8], offset: usize) -> Result<u32, PeError> {
    let bytes = data.get(offset..offset.checked_add(4).ok_or(PeError::Truncated)?).ok_or(PeError::Truncated)?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

#[cfg(test)]
fn write_u16(data: &mut [u8], offset: usize, value: u16) {
    data[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

#[cfg(test)]
fn write_u32(data: &mut [u8], offset: usize, value: u32) {
    data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_pe() -> Vec<u8> {
        let mut data = vec![0u8; 0x3000];
        data[0..2].copy_from_slice(b"MZ");
        let nt = 0x80usize;
        write_u32(&mut data, 0x3C, nt as u32);
        data[nt..nt + 4].copy_from_slice(b"PE\0\0");
        write_u16(&mut data, nt + 4, MACHINE_AMD64);
        write_u16(&mut data, nt + 6, 1);
        write_u32(&mut data, nt + 8, 0x1234_5678);
        write_u16(&mut data, nt + 20, 0xF0);
        let opt = nt + 24;
        write_u16(&mut data, opt, OPTIONAL_PE32_PLUS);
        write_u32(&mut data, opt + 16, 0x1000);
        write_u32(&mut data, opt + 56, 0x3000);
        write_u32(&mut data, opt + 60, 0x400);
        write_u32(&mut data, opt + 108, 16);
        write_u32(&mut data, opt + 112, 0x2000);
        write_u32(&mut data, opt + 116, 0x200);
        let section = opt + 0xF0;
        data[section..section + 8].copy_from_slice(b".text\0\0\0");
        write_u32(&mut data, section + 8, 0x1000);
        write_u32(&mut data, section + 12, 0x1000);
        write_u32(&mut data, section + 16, 0x1000);
        write_u32(&mut data, section + 20, 0x1000);

        let export = 0x2000usize;
        write_u32(&mut data, export + 12, 0x2160);
        write_u32(&mut data, export + 16, 1);
        write_u32(&mut data, export + 20, 2);
        write_u32(&mut data, export + 24, 2);
        write_u32(&mut data, export + 28, 0x2100);
        write_u32(&mut data, export + 32, 0x2110);
        write_u32(&mut data, export + 36, 0x2120);
        write_u32(&mut data, 0x2100, 0x1000);
        write_u32(&mut data, 0x2104, 0x1010);
        write_u32(&mut data, 0x2110, 0x2140);
        write_u32(&mut data, 0x2114, 0x2150);
        write_u16(&mut data, 0x2120, 0);
        write_u16(&mut data, 0x2122, 1);
        data[0x2140..0x2146].copy_from_slice(b"Alpha\0");
        data[0x2150..0x2155].copy_from_slice(b"Beta\0");
        let module_name = b"game_scarlett_master.exe\0";
        data[0x2160..0x2160 + module_name.len()].copy_from_slice(module_name);
        data
    }

    #[test]
    fn parses_headers_and_exports() {
        let data = sample_pe();
        let pe = PeImage::parse(&data).unwrap();
        assert_eq!(pe.timestamp(), 0x1234_5678);
        assert_eq!(pe.size_of_image(), 0x3000);
        assert_eq!(pe.entry_point(), 0x1000);
        assert_eq!(pe.section_count(), 1);
        assert_eq!(pe.export_directory(), (0x2000, 0x200));
        assert_eq!(pe.exception_directory(), (0, 0));
        let sections = pe.sections().unwrap();
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].name, ".text");
        assert_eq!(sections[0].virtual_address, 0x1000);
        assert_eq!(sections[0].virtual_size, 0x1000);
        assert_eq!(sections[0].pointer_to_raw_data, 0x1000);
        let exports = pe.exports().unwrap();
        assert_eq!(exports.len(), 2);
        assert_eq!(exports[0], Export { name: "Alpha", ordinal: 1, rva: 0x1000 });
        assert_eq!(exports[1], Export { name: "Beta", ordinal: 2, rva: 0x1010 });
        assert_eq!(pe.export_by_name("Beta").unwrap(), Some(0x1010));
        assert_eq!(pe.export_by_name("Gamma").unwrap(), None);
        assert_eq!(pe.export_by_ordinal(1).unwrap(), Some(0x1000));
    }

    #[test]
    fn rejects_invalid_headers() {
        assert_eq!(PeImage::parse(&[0u8; 16]).unwrap_err(), PeError::Truncated);
        let mut data = sample_pe();
        data[0] = b'X';
        assert_eq!(PeImage::parse(&data).unwrap_err(), PeError::BadDosMagic);
        let mut data = sample_pe();
        data[0x80] = b'X';
        assert_eq!(PeImage::parse(&data).unwrap_err(), PeError::BadNtSignature);
        let mut data = sample_pe();
        write_u16(&mut data, 0x84, 0x14C);
        assert_eq!(PeImage::parse(&data).unwrap_err(), PeError::UnsupportedMachine(0x14C));
        let mut data = sample_pe();
        write_u16(&mut data, 0x98, 0x10B);
        assert_eq!(PeImage::parse(&data).unwrap_err(), PeError::UnsupportedOptionalMagic(0x10B));
        let mut data = sample_pe();
        write_u32(&mut data, 0x98 + 56, 0x4000);
        assert_eq!(PeImage::parse(&data).unwrap_err(), PeError::InvalidSizeOfImage);
    }

    #[test]
    fn rejects_malformed_export_tables_without_panicking() {
        let mut data = sample_pe();
        write_u32(&mut data, 0x2000 + 24, 0xFFFF_FFFF);
        let pe = PeImage::parse(&data).unwrap();
        assert!(pe.exports().is_err());
        let mut data = sample_pe();
        write_u16(&mut data, 0x2122, 5);
        let pe = PeImage::parse(&data).unwrap();
        assert_eq!(pe.exports().unwrap_err(), PeError::BadExportTable);
        let mut data = sample_pe();
        write_u32(&mut data, 0x2110, 0x5000);
        let pe = PeImage::parse(&data).unwrap();
        assert!(pe.exports().is_err());
    }
}
