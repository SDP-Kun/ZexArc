//! 测试用最小 ZIP 构造器。
//!
//! 只写 stored（不压缩）条目，目的是能精确控制文件名的**原始字节**
//! （GBK、`../evil`、`CON` 等），这些是用 `zip` crate 的写入 API 造不出来的。

/// DOS 时间：00:00:00。
const DOS_TIME: u16 = 0;
/// DOS 日期：2024-01-01。
const DOS_DATE: u16 = 0x5821;

fn put_u16(buf: &mut Vec<u8>, value: u16) {
    buf.extend_from_slice(&value.to_le_bytes());
}

fn put_u32(buf: &mut Vec<u8>, value: u32) {
    buf.extend_from_slice(&value.to_le_bytes());
}

/// 构造一个只含 stored 条目的最小 ZIP 文件。
pub fn make_zip(entries: &[(&[u8], &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();

    for &(name, data) in entries {
        let offset = out.len() as u32;
        let crc = crc32fast::hash(data);

        // Local file header：flag 0，不设 UTF-8 位，method 0（stored）。
        out.extend_from_slice(b"PK\x03\x04");
        put_u16(&mut out, 20); // version needed
        put_u16(&mut out, 0); // general purpose flags
        put_u16(&mut out, 0); // compression method
        put_u16(&mut out, DOS_TIME);
        put_u16(&mut out, DOS_DATE);
        put_u32(&mut out, crc);
        put_u32(&mut out, data.len() as u32); // compressed size
        put_u32(&mut out, data.len() as u32); // uncompressed size
        put_u16(&mut out, name.len() as u16);
        put_u16(&mut out, 0); // extra field length
        out.extend_from_slice(name);
        out.extend_from_slice(data);

        // Central directory header。
        central.extend_from_slice(b"PK\x01\x02");
        put_u16(&mut central, 20); // version made by
        put_u16(&mut central, 20); // version needed
        put_u16(&mut central, 0); // general purpose flags
        put_u16(&mut central, 0); // compression method
        put_u16(&mut central, DOS_TIME);
        put_u16(&mut central, DOS_DATE);
        put_u32(&mut central, crc);
        put_u32(&mut central, data.len() as u32); // compressed size
        put_u32(&mut central, data.len() as u32); // uncompressed size
        put_u16(&mut central, name.len() as u16);
        put_u16(&mut central, 0); // extra field length
        put_u16(&mut central, 0); // comment length
        put_u16(&mut central, 0); // disk number start
        put_u16(&mut central, 0); // internal attributes
        put_u32(&mut central, 0); // external attributes
        put_u32(&mut central, offset); // local header offset
        central.extend_from_slice(name);
    }

    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    out.extend_from_slice(&central);

    // End of central directory。
    out.extend_from_slice(b"PK\x05\x06");
    put_u16(&mut out, 0); // disk number
    put_u16(&mut out, 0); // disk with central directory
    put_u16(&mut out, entries.len() as u16);
    put_u16(&mut out, entries.len() as u16);
    put_u32(&mut out, central_size);
    put_u32(&mut out, central_offset);
    put_u16(&mut out, 0); // comment length
    out
}

/// 截断的 ZIP：取一个正常 ZIP 的前 20 字节，连 local header 都不完整。
pub fn make_truncated_zip() -> Vec<u8> {
    let mut bytes = make_zip(&[(b"a.txt", b"x")]);
    bytes.truncate(20);
    bytes
}
