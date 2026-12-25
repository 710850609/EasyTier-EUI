//! 最小 ZIP 读写（STORED 写入 / STORED+DEFLATE 解压），兼容 Python `zipfile`。

use std::fs::File;
use std::io::{self, BufWriter, Cursor, Read, Write};
use std::path::{Component, Path, PathBuf};

use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn push_u16(buf: &mut Vec<u8>, v: u16) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn push_u32(buf: &mut Vec<u8>, v: u32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn read_u16(buf: &[u8], offset: usize) -> io::Result<u16> {
    let slice = buf
        .get(offset..offset + 2)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "zip truncated"))?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32(buf: &[u8], offset: usize) -> io::Result<u32> {
    let slice = buf
        .get(offset..offset + 4)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "zip truncated"))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

struct CentralEntry {
    name: Vec<u8>,
    crc: u32,
    comp_size: u32,
    uncomp_size: u32,
    method: u16,
    offset: u32,
}

/// 将 `entries`（zip 内路径 → 磁盘文件）写入 `dest` 的 STORED zip。
pub fn write_zip_stored(dest: &Path, entries: &[(String, PathBuf)]) -> io::Result<()> {
    write_zip(dest, entries, false)
}

/// 写入 DEFLATE 压缩 zip（对齐 `zipfile.ZIP_DEFLATED` 打包结果）。
pub fn write_zip_deflated(dest: &Path, entries: &[(String, PathBuf)]) -> io::Result<()> {
    write_zip(dest, entries, true)
}

fn write_zip(dest: &Path, entries: &[(String, PathBuf)], deflate: bool) -> io::Result<()> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = File::create(dest)?;
    let mut out = BufWriter::new(file);
    let mut offset: u32 = 0;
    let mut central: Vec<CentralEntry> = Vec::with_capacity(entries.len());

    for (name, path) in entries {
        let data = std::fs::read(path)?;
        let crc = crc32(&data);
        let (method, compressed) = if deflate {
            let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
            enc.write_all(&data)?;
            let bytes = enc.finish()?;
            if bytes.len() < data.len() {
                (8u16, bytes)
            } else {
                (0u16, data.clone())
            }
        } else {
            (0u16, data.clone())
        };
        let comp_size = compressed.len() as u32;
        let uncomp_size = data.len() as u32;
        let name_bytes = name.as_bytes().to_vec();

        let mut header = Vec::with_capacity(30 + name_bytes.len());
        push_u32(&mut header, 0x0403_4b50); // local file header signature
        push_u16(&mut header, 20); // version needed
        push_u16(&mut header, 0x0800); // UTF-8 filename flag
        push_u16(&mut header, method);
        push_u16(&mut header, 0); // mod time
        push_u16(&mut header, 0); // mod date
        push_u32(&mut header, crc);
        push_u32(&mut header, comp_size);
        push_u32(&mut header, uncomp_size);
        push_u16(&mut header, name_bytes.len() as u16);
        push_u16(&mut header, 0); // extra len
        header.extend_from_slice(&name_bytes);

        out.write_all(&header)?;
        out.write_all(&compressed)?;
        let entry_offset = offset;
        offset = offset
            .checked_add(header.len() as u32)
            .and_then(|v| v.checked_add(comp_size))
            .ok_or_else(|| io::Error::other("zip too large"))?;
        central.push(CentralEntry {
            name: name_bytes,
            crc,
            comp_size,
            uncomp_size,
            method,
            offset: entry_offset,
        });
    }

    let central_offset = offset;
    let mut central_buf = Vec::new();
    for entry in &central {
        push_u32(&mut central_buf, 0x0201_4b50); // central directory signature
        push_u16(&mut central_buf, 20); // version made by
        push_u16(&mut central_buf, 20); // version needed
        push_u16(&mut central_buf, 0x0800); // flags
        push_u16(&mut central_buf, entry.method); // compression
        push_u16(&mut central_buf, 0); // time
        push_u16(&mut central_buf, 0); // date
        push_u32(&mut central_buf, entry.crc);
        push_u32(&mut central_buf, entry.comp_size);
        push_u32(&mut central_buf, entry.uncomp_size);
        push_u16(&mut central_buf, entry.name.len() as u16);
        push_u16(&mut central_buf, 0); // extra
        push_u16(&mut central_buf, 0); // comment
        push_u16(&mut central_buf, 0); // disk number start
        push_u16(&mut central_buf, 0); // internal attrs
        push_u32(&mut central_buf, 0); // external attrs
        push_u32(&mut central_buf, entry.offset);
        central_buf.extend_from_slice(&entry.name);
    }
    out.write_all(&central_buf)?;

    let mut eocd = Vec::with_capacity(22);
    push_u32(&mut eocd, 0x0605_4b50);
    push_u16(&mut eocd, 0);
    push_u16(&mut eocd, 0);
    push_u16(&mut eocd, central.len() as u16);
    push_u16(&mut eocd, central.len() as u16);
    push_u32(&mut eocd, central_buf.len() as u32);
    push_u32(&mut eocd, central_offset);
    push_u16(&mut eocd, 0);
    out.write_all(&eocd)?;
    out.flush()
}

/// 解压 zip 到 `dest_dir`（支持 STORED / DEFLATE，防 Zip Slip）。
pub fn extract_zip(zip_path: &Path, dest_dir: &Path) -> io::Result<()> {
    let bytes = std::fs::read(zip_path)?;
    // 从末尾定位 EOCD（兼容注释，注释最长 65535 字节）。
    let min_pos = bytes.len().saturating_sub(65_557);
    let mut eocd_pos = None;
    let mut pos = bytes.len().saturating_sub(22);
    loop {
        if pos + 4 <= bytes.len()
            && u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap()) == 0x0605_4b50
        {
            eocd_pos = Some(pos);
            break;
        }
        if pos <= min_pos {
            break;
        }
        pos -= 1;
    }
    let eocd =
        eocd_pos.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "zip eocd not found"))?;
    let count = read_u16(&bytes, eocd + 10)? as usize;
    let mut cursor = read_u32(&bytes, eocd + 16)? as usize;

    std::fs::create_dir_all(dest_dir)?;
    for _ in 0..count {
        if read_u32(&bytes, cursor)? != 0x0201_4b50 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid central directory entry",
            ));
        }
        let method = read_u16(&bytes, cursor + 10)?;
        let comp_size = read_u32(&bytes, cursor + 20)? as usize;
        let name_len = read_u16(&bytes, cursor + 28)? as usize;
        let extra_len = read_u16(&bytes, cursor + 30)? as usize;
        let comment_len = read_u16(&bytes, cursor + 32)? as usize;
        let local_offset = read_u32(&bytes, cursor + 42)? as usize;
        let name_start = cursor + 46;
        let name_bytes = bytes
            .get(name_start..name_start + name_len)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "bad entry name"))?;
        let name = String::from_utf8_lossy(name_bytes).replace('\\', "/");
        cursor = name_start + name_len + extra_len + comment_len;

        if name.is_empty() {
            continue;
        }
        let safe_rel = safe_relative(&name)?;
        let Some(rel) = safe_rel else { continue };
        let local_name_len = read_u16(&bytes, local_offset + 26)? as usize;
        let local_extra_len = read_u16(&bytes, local_offset + 28)? as usize;
        let data_start = local_offset + 30 + local_name_len + local_extra_len;
        let data_slice = bytes
            .get(data_start..data_start + comp_size)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "bad entry data"))?;
        let target = dest_dir.join(rel);
        let is_dir = name.ends_with('/');
        if is_dir {
            std::fs::create_dir_all(&target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        match method {
            0 => std::fs::write(&target, data_slice)?,
            8 => {
                let mut out = Vec::new();
                DeflateDecoder::new(Cursor::new(data_slice)).read_to_end(&mut out)?;
                std::fs::write(&target, out)?;
            }
            other => {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    format!("unsupported zip compression method {other}"),
                ))
            }
        }
    }
    Ok(())
}

fn safe_relative(name: &str) -> io::Result<Option<PathBuf>> {
    let mut out = PathBuf::new();
    for part in name.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." || part.contains(':') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("unsafe zip entry path: {name}"),
            ));
        }
        out.push(part);
    }
    for comp in out.components() {
        if matches!(
            comp,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        ) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "unsafe zip path",
            ));
        }
    }
    Ok(if out.as_os_str().is_empty() {
        None
    } else {
        Some(out)
    })
}

/// 递归收集目录下所有普通文件（相对路径用 `/` 分隔），按路径排序。
pub fn collect_files(root: &Path) -> Vec<(String, PathBuf)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                walk(root, &path, out);
            } else if meta.is_file() {
                if let Ok(rel) = path.strip_prefix(root) {
                    let name = rel
                        .components()
                        .map(|c| c.as_os_str().to_string_lossy().to_string())
                        .collect::<Vec<_>>()
                        .join("/");
                    out.push((name, path));
                }
            }
        }
    }
    let mut out = Vec::new();
    if root.is_dir() {
        walk(root, root, &mut out);
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_stored_zip() {
        let dir = std::env::temp_dir().join(format!("eui-zip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("a.txt");
        std::fs::write(&src, b"hello").unwrap();
        let dest = dir.join("out.zip");
        write_zip_stored(&dest, &[("sub/a.txt".to_string(), src)]).unwrap();
        let bytes = std::fs::read(&dest).unwrap();
        assert_eq!(&bytes[0..4], &[0x50, 0x4b, 0x03, 0x04]);
        // EOCD 位于末尾 22 字节
        let eocd = &bytes[bytes.len() - 22..];
        assert_eq!(&eocd[0..4], &[0x50, 0x4b, 0x05, 0x06]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn deflate_zip_roundtrip() {
        let dir = std::env::temp_dir().join(format!("eui-zip-deflate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("payload.txt");
        std::fs::write(&src, b"hello world".repeat(50)).unwrap();
        let dest = dir.join("pkg.zip");
        write_zip_deflated(&dest, &[("pkg/hello.txt".to_string(), src)]).unwrap();
        let out_dir = dir.join("unzipped");
        extract_zip(&dest, &out_dir).unwrap();
        assert_eq!(
            std::fs::read_to_string(out_dir.join("pkg/hello.txt")).unwrap(),
            "hello world".repeat(50)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
