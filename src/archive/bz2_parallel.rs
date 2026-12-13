//! BZ2-V3：tar.bz2 首扫的并行 block 解码（方案 A）。
//!
//! 不修改 fork 解码器：先用 bit 级 magic 扫描定位所有 block 边界，再对每个 block
//! 构造一个独立的 `bzip2_rs::Decoder::new_at`，用 rayon 并发解码，按块序归并为
//! 完整解压字节流与 `BlockSpan`。任何失败（含上游 `huffman bitstream truncated`、
//! 边界不可信、内存超限）都返回 `None`，调用方回退原顺序解压路径。
//!
//! 关键不变量：产出的 `BlockSpan` 必须与 fork 顺序解码在同一套边界上逐字段一致
//! （comp_bit_start/end、uncomp_start/len）——见 `tests/bz2_v3_spans_match_sequential`。

use std::path::Path;
use std::sync::Arc;

use bzip2_rs::decoder::{BlockSpan, Decoder, ReadState, WriteState};
use bzip2_rs::header::Header;
use rayon::prelude::*;

/// 压缩输入上限（避免把超大文件整份读入内存；超限回退流式顺序路径）。
pub(crate) const MAX_COMPRESSED_BYTES: u64 = 512 * 1024 * 1024;
/// 解压输出上限（并行路径必须整份持有输出；超限回退流式顺序路径）。
pub(crate) const MAX_DECOMPRESSED_BYTES: u64 = 512 * 1024 * 1024;

const BLOCK_MAGIC: u64 = 0x3141_5926_5359;
const FINAL_MAGIC: u64 = 0x1772_4538_5090;
const BLOCK_MAGIC_BITS: u64 = 48;
/// EOS = 48-bit FINAL_MAGIC + 32-bit whole-stream CRC。
const EOS_TRAILER_BITS: u64 = 80;

/// bit 级扫描 bzip2 block magic 与流结束 magic。
///
/// 48-bit 模式假阳性概率 = 输入位数 / 2^48（72MB 样本约 2e-6），可忽略；
/// 即便出现假阳性，逐块解码的 CRC 校验也会失败并触发回退，不会产生错误数据。
fn find_boundaries(data: &[u8]) -> Option<(Vec<u64>, u64)> {
    let mut blocks = Vec::new();
    let mut final_bit = None;
    let mut acc: u64 = 0;
    let mut bitpos: u64 = 0;
    for &byte in data {
        for i in (0..8).rev() {
            acc = ((acc << 1) | u64::from((byte >> i) & 1)) & 0xffff_ffff_ffff;
            if acc == BLOCK_MAGIC {
                blocks.push(bitpos.saturating_sub(BLOCK_MAGIC_BITS - 1));
            } else if acc == FINAL_MAGIC {
                final_bit = Some(bitpos.saturating_sub(BLOCK_MAGIC_BITS - 1));
            }
            bitpos += 1;
        }
    }
    let final_bit = final_bit?;
    // 首块必须在 4 字节 BZhN 流头之后；空流/损坏流交给顺序路径报错。
    if blocks.is_empty() || blocks[0] < 32 || blocks[0] >= final_bit {
        return None;
    }
    Some((blocks, final_bit))
}

/// 解码单个 block：从 bit 起点 `new_at` 恢复，只喂入本块的压缩字节区间
/// `[start_bit, end_bit)`，读到本块 span 闭合即停。返回本块的完整解压字节。
fn decode_one(data: &[u8], start_bit: u64, end_bit: u64, header: Header) -> Option<Vec<u8>> {
    let start_byte = (start_bit / 8) as usize;
    // 精确块末尾之后留 4KB 前瞻：bzip2-rs 的 Huffman 解码按批量读位，会越过块
    // 逻辑末尾几个 bit；精确截断会误报 "huffman bitstream truncated"。用低层
    // Decoder 而非高层 DecoderReader——后者会在返回前自行推进到下一块，无法在
    // 本块 span 闭合的第一时间停下。
    let exact_end = end_bit.div_ceil(8).min(data.len() as u64) as usize;
    let end_byte = (exact_end + 4096).min(data.len());
    if start_byte >= end_byte {
        return None;
    }

    let mut decoder = Decoder::new_at(header, (start_bit % 8) as usize);
    let mut out = Vec::with_capacity(900_000);
    let mut buf = [0u8; 16_384];
    let mut cur = &data[start_byte..end_byte];
    let mut guard = 0usize;

    loop {
        // 每次读后立即检查 span：块一闭合就返回，绝不让解码器进入下一块。
        match decoder.read(&mut buf) {
            Ok(ReadState::Read(n)) => {
                out.extend_from_slice(&buf[..n]);
                if out.len() as u64 > MAX_DECOMPRESSED_BYTES {
                    return None;
                }
                if !decoder.block_index().is_empty() {
                    return Some(out);
                }
            }
            Ok(ReadState::NeedsWrite(_)) => {
                if !decoder.block_index().is_empty() {
                    return Some(out);
                }
            }
            Ok(ReadState::Eof) => {
                if !decoder.block_index().is_empty() {
                    return Some(out);
                }
                return None;
            }
            // 边界错误/上游 truncated：若本块 span 已闭合，输出仍完整可用。
            Err(_) => {
                if !decoder.block_index().is_empty() {
                    return Some(out);
                }
                return None;
            }
        }
        if cur.is_empty() {
            decoder.write(&[]).ok()?;
        } else {
            match decoder.write(cur) {
                Ok(WriteState::Written(n)) => cur = &cur[n..],
                Ok(WriteState::NeedsRead) => {}
                Err(_) => return None,
            }
        }
        guard += 1;
        if guard > 100_000 {
            return None;
        }
    }
}

/// 并行解压整个 bz2 流，产出解压字节、与顺序解码一致的 block 跨度表与 BZhN 等级。
///
/// 返回 `None` 表示不适合/失败，调用方必须回退顺序路径；本函数不写任何缓存。
pub(crate) fn decode_all(host: &Path) -> Option<(Vec<u8>, Vec<BlockSpan>, u8)> {
    let meta = std::fs::metadata(host).ok()?;
    if meta.len() < 4 || meta.len() > MAX_COMPRESSED_BYTES {
        return None;
    }
    let data = std::fs::read(host).ok()?;
    if &data[..2] != b"BZ" {
        return None;
    }
    let header = Header::parse([data[0], data[1], data[2], data[3]]).ok()?;
    let (magics, final_bit) = find_boundaries(&data)?;
    let n = magics.len();
    if n == 0 || final_bit <= magics[n - 1] {
        return None;
    }

    let data = Arc::new(data);
    let results: Vec<Option<Vec<u8>>> = magics
        .par_iter()
        .enumerate()
        .map(|(i, &bit)| {
            let end = if i + 1 < n { magics[i + 1] } else { final_bit };
            decode_one(&data, bit, end, header.clone())
        })
        .collect();

    let mut out = Vec::new();
    let mut spans = Vec::with_capacity(n + 1);
    let mut uncomp_start = 0u64;
    for (i, res) in results.into_iter().enumerate() {
        let block = res?;
        let comp_bit_end = if i + 1 < n { magics[i + 1] } else { final_bit };
        spans.push(BlockSpan {
            comp_bit_start: magics[i],
            comp_bit_end,
            uncomp_start,
            uncomp_len: block.len() as u64,
        });
        uncomp_start += block.len() as u64;
        if uncomp_start > MAX_DECOMPRESSED_BYTES {
            return None;
        }
        out.extend_from_slice(&block);
    }
    // 与 fork 顺序索引一致：末尾记录 EOS 标记 span（uncomp_len=0）。
    spans.push(BlockSpan {
        comp_bit_start: final_bit,
        comp_bit_end: final_bit + EOS_TRAILER_BITS,
        uncomp_start,
        uncomp_len: 0,
    });

    Some((out, spans, header.raw_blocksize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    // 仅 cfg(unix) 的多 block 测试用到 ArchiveFs；Windows 下不导入以免 unused import。
    #[cfg(unix)]
    use crate::archive::ArchiveFs;
    use std::io::Read;
    use tempfile::TempDir;

    fn spans_equal(a: &[BlockSpan], b: &[BlockSpan]) -> bool {
        a.len() == b.len()
            && a.iter().zip(b).all(|(x, y)| {
                x.comp_bit_start == y.comp_bit_start
                    && x.comp_bit_end == y.comp_bit_end
                    && x.uncomp_start == y.uncomp_start
                    && x.uncomp_len == y.uncomp_len
            })
    }

    /// BZ2-V3：单块 fixture 的并行解压字节与 block 跨度必须与顺序解码一致。
    #[test]
    fn v3_single_block_spans_and_data_match_sequential() {
        let host = Path::new("tests/fixtures/t.tar.bz2");
        let (data, spans, blocksize) = decode_all(host).expect("fixture 应可并行解码");
        assert!(!spans.is_empty());
        assert!((1..=9).contains(&blocksize));

        let mut seq = bzip2_rs::DecoderReader::new(std::fs::File::open(host).unwrap());
        let mut all = Vec::new();
        seq.read_to_end(&mut all).unwrap();
        assert_eq!(data, all, "并行解压字节必须与顺序解压逐字节相等");
        assert!(
            spans_equal(&spans, seq.block_index()),
            "并行 block 跨度必须与顺序解码逐字段一致"
        );
    }

    /// BZ2-V3：多 block 归档（bzip2 CLI 生成）的并行/顺序一致性与成员读取回归。
    #[cfg(unix)]
    #[test]
    fn v3_multi_block_spans_and_reads_match_sequential() {
        let dir = TempDir::new().unwrap();
        let tar_path = dir.path().join("big.tar");
        let mut payload = vec![0u8; 3 * 1024 * 1024];
        for (i, b) in payload.iter_mut().enumerate() {
            *b = (i % 251) as u8;
        }
        {
            let mut builder = tar::Builder::new(std::fs::File::create(&tar_path).unwrap());
            let mut hdr = tar::Header::new_gnu();
            hdr.set_path("payload.bin").unwrap();
            hdr.set_size(payload.len() as u64);
            hdr.set_cksum();
            builder.append(&hdr, payload.as_slice()).unwrap();
            builder.finish().unwrap();
        }
        let host = dir.path().join("big.tar.bz2");
        let status = std::process::Command::new("bzip2")
            .arg("-9")
            .arg("-c")
            .arg(&tar_path)
            .stdout(std::fs::File::create(&host).unwrap())
            .status();
        if !status.map(|s| s.success()).unwrap_or(false) {
            return; // 环境无 bzip2 CLI → 跳过（单块 fixture 测试仍覆盖）
        }

        let (data, spans, _) = decode_all(&host).expect("多 block 归档应可并行解码");
        let mut seq = bzip2_rs::DecoderReader::new(std::fs::File::open(&host).unwrap());
        let mut all = Vec::new();
        seq.read_to_end(&mut all).unwrap();
        assert_eq!(data, all, "多 block 并行解压字节必须等于顺序解压");
        assert!(
            spans.len() > 1,
            "3MB 测试数据应产生多个 block: {}",
            spans.len()
        );
        assert!(
            spans_equal(&spans, seq.block_index()),
            "多 block 跨度必须与顺序解码逐字段一致"
        );

        // 走 VFS 首扫路径（并行）的成员读取 == 顺序解压路径的成员读取。
        let mut parallel_fs = crate::archive::TarFs::scan_bz2_with_progress(&host, &mut |_| true)
            .unwrap()
            .unwrap();
        let mut sequential_fs = crate::archive::TarFs::open(&host).unwrap();
        sequential_fs.blocks.clear(); // 强制走顺序解压回退路径
        assert_eq!(
            parallel_fs.read("payload.bin").unwrap(),
            sequential_fs.read("payload.bin").unwrap(),
            "并行 span 下按块恢复读取 == 顺序解压"
        );
    }

    /// BZ2-V3：非 bz2 / 损坏输入不进入并行路径（返回 None → 调用方回退顺序并报错）。
    #[test]
    fn v3_rejects_non_bz2_and_truncated() {
        let dir = TempDir::new().unwrap();
        let plain = dir.path().join("plain.bin");
        std::fs::write(&plain, b"this is not a bzip2 stream").unwrap();
        assert!(decode_all(&plain).is_none(), "非 bz2 流不应进入并行路径");

        let src = std::fs::read("tests/fixtures/t.tar.bz2").unwrap();
        let truncated = dir.path().join("truncated.tar.bz2");
        std::fs::write(&truncated, &src[..src.len() / 2]).unwrap();
        assert!(
            decode_all(&truncated).is_none(),
            "截断流不应产出半份并行结果"
        );
    }
}
