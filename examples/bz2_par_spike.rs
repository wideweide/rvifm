//! BZ2-PAR-2 spike：bz2 首扫（全量解压）三方案对比，不进默认构建。
//!
//! 方案 C：现有 fork 单线程全量解压（基线）。
//! 方案 A：fork 内并行——bit 级 magic 边界预扫描 + 每 block 一个 `Decoder::new_at`，
//!         rayon 并发解块后按序拼接（不重构 fork 状态机、不改算法）。
//! 方案 B：lbzip2（MIT/Apache + bzip2-1.0.6）——单线程 `stream::decompress` 与
//!         并行 `parallel::decompress_parallel_capped` 两个口径。
//!
//! 同一文件、同一进程、同一缓存条件；每方案 1 次预热 + 3 次采样取中位数。
//! 输出 `key=value` 行，便于直接抄进 docs/RESEARCH-BZ2-BLOCK-INDEX.md。
//!
//! 用法：
//!   cargo run --release --example bz2_par_spike -- all [--file <path>] [--runs 3]
//!   cargo run --release --example bz2_par_spike -- C|A|Bseq|Bpar|scan

use std::error::Error;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::time::Instant;

use bzip2_rs::decoder::BlockSpan;
use bzip2_rs::header::Header;
use rayon::prelude::*;

const DEFAULT_FILE: &str = "/mnt/shared-data/dlt/Downloads/firefox-88.0.1.tar.bz2";
const BLOCK_MAGIC: u64 = 0x3141_5926_5359;

type SpikeRes<T> = Result<T, Box<dyn Error + Send + Sync>>;

/// FNV-1a 64：仅用于验证「并行拼接 == 顺序解压」，非加密用途。
fn fnv64(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn median(mut xs: Vec<u128>) -> u128 {
    xs.sort_unstable();
    xs[xs.len() / 2]
}

/// bit 级扫描 bzip2 block magic，返回每个块起点的绝对 bit 偏移。
/// 48-bit 模式假阳性概率 ~ file_bits / 2^48，72MB 样本下可忽略；spike 不做 CRC 校验。
fn find_block_magics(data: &[u8]) -> Vec<u64> {
    let mut out = Vec::new();
    let mut acc: u64 = 0;
    let mut bitpos: u64 = 0;
    for &byte in data {
        for i in (0..8).rev() {
            acc = ((acc << 1) | u64::from((byte >> i) & 1)) & 0xffff_ffff_ffff;
            if acc == BLOCK_MAGIC {
                out.push(bitpos.saturating_sub(47));
            }
            bitpos += 1;
        }
    }
    out
}

/// 解码单个 block：完全复用主程序 `TarFs::read_block_indexed` 的生产路径——
/// 独立 `File` seek 到 `comp_bit_start / 8`，`DecoderReader::new_at` 从位偏移恢复，
/// `read_exact(uncomp_len)` 读满本块。不触碰 fork 状态机/算法。
fn decode_one_block(path: &PathBuf, span: &BlockSpan, header: Header) -> SpikeRes<Vec<u8>> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(span.comp_bit_start / 8))?;
    let mut reader =
        bzip2_rs::DecoderReader::new_at(file, header, (span.comp_bit_start % 8) as usize);
    let mut buf = vec![0u8; span.uncomp_len as usize];
    reader.read_exact(&mut buf)?;
    Ok(buf)
}

fn scheme_c(path: &PathBuf, runs: usize) -> SpikeRes<(Vec<u8>, u128, Vec<BlockSpan>)> {
    let mut out = Vec::new();
    let mut times = Vec::new();
    let mut spans = Vec::new();
    for i in 0..=runs {
        let mut reader = bzip2_rs::DecoderReader::new(File::open(path)?);
        let mut this = Vec::new();
        let t = Instant::now();
        reader.read_to_end(&mut this)?;
        let ms = t.elapsed().as_millis();
        if i == 0 {
            spans = reader.block_index().to_vec();
        }
        if i > 0 {
            times.push(ms);
        }
        if out.is_empty() {
            out = this;
        }
    }
    Ok((out, median(times), spans))
}

fn scheme_scan(path: &PathBuf, runs: usize) -> SpikeRes<(Vec<u64>, u128)> {
    let data = std::fs::read(path)?;
    let mut magics = Vec::new();
    let mut times = Vec::new();
    for i in 0..=runs {
        let t = Instant::now();
        let this = find_block_magics(&data);
        let ms = t.elapsed().as_millis();
        if i > 0 {
            times.push(ms);
        }
        if magics.is_empty() {
            magics = this;
        }
    }
    Ok((magics, median(times)))
}

fn scheme_a(path: &PathBuf, spans: &[BlockSpan], runs: usize) -> SpikeRes<(Vec<u8>, u128)> {
    let data = std::fs::read(path)?;
    let header = Header::parse([data[0], data[1], data[2], data[3]])?;
    drop(data);
    // 最后一条 span 是 EOS 标记（uncomp_len=0），不是真实 block。
    let real: Vec<BlockSpan> = spans.iter().copied().filter(|s| s.uncomp_len > 0).collect();
    let mut times = Vec::new();
    let mut out = Vec::new();
    for i in 0..=runs {
        let t = Instant::now();
        let blocks: Vec<SpikeRes<Vec<u8>>> = real
            .par_iter()
            .map(|s| decode_one_block(path, s, header.clone()))
            .collect();
        let ms = t.elapsed().as_millis();
        let mut this = Vec::with_capacity(233_000_000);
        for b in blocks {
            this.extend_from_slice(&b?);
        }
        if i > 0 {
            times.push(ms);
        }
        if out.is_empty() {
            out = this;
        }
    }
    Ok((out, median(times)))
}

fn scheme_b_seq(path: &PathBuf, runs: usize) -> SpikeRes<(Vec<u8>, u128)> {
    let data = std::fs::read(path)?;
    let mut times = Vec::new();
    let mut out = Vec::new();
    for i in 0..=runs {
        let t = Instant::now();
        let this = lbzip2::stream::decompress(&data)?;
        let ms = t.elapsed().as_millis();
        if i > 0 {
            times.push(ms);
        }
        if out.is_empty() {
            out = this;
        }
    }
    Ok((out, median(times)))
}

fn scheme_b_par(path: &PathBuf, runs: usize) -> SpikeRes<(Vec<u8>, u128)> {
    let data = std::fs::read(path)?;
    let mut times = Vec::new();
    let mut out = Vec::new();
    for i in 0..=runs {
        let t = Instant::now();
        // firefox 解压后约 233MB；上限 256MB 仅用于防 zip-bomb，正常样本不会触发。
        let this = lbzip2::parallel::decompress_parallel_capped(&data, 256 * 1024 * 1024)?;
        let ms = t.elapsed().as_millis();
        if i > 0 {
            times.push(ms);
        }
        if out.is_empty() {
            out = this;
        }
    }
    Ok((out, median(times)))
}

fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().collect();
    let mut which = "all".to_string();
    let mut path = PathBuf::from(DEFAULT_FILE);
    let mut runs = 3usize;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--file" => {
                i += 1;
                path = PathBuf::from(&args[i]);
            }
            "--runs" => {
                i += 1;
                runs = args[i].parse()?;
            }
            s if !s.starts_with('-') => which = s.to_string(),
            _ => {}
        }
        i += 1;
    }

    let metadata = std::fs::metadata(&path)?;
    println!("# file={} bytes={}", path.display(), metadata.len());
    println!(
        "# threads={} runs={} cache=hot (warmup + median)",
        rayon::current_num_threads(),
        runs
    );

    let mut ref_out: Option<Vec<u8>> = None;
    let mut ref_hash = 0u64;
    let mut oracle_spans: Vec<BlockSpan> = Vec::new();

    if which == "all" || which == "C" {
        let (out, ms, spans) = scheme_c(&path, runs)?;
        ref_hash = fnv64(&out);
        ref_out = Some(out.clone());
        oracle_spans = spans;
        println!(
            "scheme=C ms={} bytes={} fnv64={:016x}",
            ms,
            out.len(),
            ref_hash
        );
    }
    if which == "all" || which == "scan" || which == "A" {
        let (magics, scan_ms) = scheme_scan(&path, runs)?;
        println!(
            "scheme=scan ms={} blocks={} first_bit={}",
            scan_ms,
            magics.len(),
            magics.first().copied().unwrap_or(0)
        );
        let real: Vec<u64> = oracle_spans
            .iter()
            .filter(|s| s.uncomp_len > 0)
            .map(|s| s.comp_bit_start)
            .collect();
        if !real.is_empty() {
            let scan_eq = magics == real;
            let missing = real.iter().filter(|b| !magics.contains(b)).count();
            let extra = magics.iter().filter(|b| !real.contains(b)).count();
            println!(
                "# scan_vs_oracle equal={} real={} scan={} missing={} extra={}",
                scan_eq,
                real.len(),
                magics.len(),
                missing,
                extra
            );
        }
        if which == "all" || which == "A" {
            let spans = if oracle_spans.is_empty() {
                // 单独跑 A 时无法拿到顺序索引；用扫描到的 bit 偏移造单位长度 span 不可行，
                // 提示先跑 all/C。这里直接回退：用 scan 的边界无法得到 uncomp_len，报错。
                return Err("scheme A needs block spans; run with 'all'".into());
            } else {
                &oracle_spans[..]
            };
            let (out, ms) = scheme_a(&path, spans, runs)?;
            let hash = fnv64(&out);
            let same = ref_out.as_ref().is_none_or(|r| *r == out);
            println!(
                "scheme=A decode_ms={} total_ms={} bytes={} fnv64={:016x} matches_C={}",
                ms,
                ms + scan_ms,
                out.len(),
                hash,
                same
            );
        }
    }
    if which == "all" || which == "Bseq" {
        let (out, ms) = scheme_b_seq(&path, runs)?;
        println!(
            "scheme=Bseq ms={} bytes={} fnv64={:016x} matches_C={}",
            ms,
            out.len(),
            fnv64(&out),
            ref_out.as_ref().is_none_or(|r| *r == out)
        );
        if ref_out.is_none() {
            ref_out = Some(out);
            ref_hash = fnv64(ref_out.as_ref().unwrap());
        }
    }
    if which == "all" || which == "Bpar" {
        let (out, ms) = scheme_b_par(&path, runs)?;
        println!(
            "scheme=Bpar ms={} bytes={} fnv64={:016x} matches_C={}",
            ms,
            out.len(),
            fnv64(&out),
            ref_out.as_ref().is_none_or(|r| *r == out)
        );
    }
    println!("# ref_fnv64={:016x}", ref_hash);
    Ok(())
}
