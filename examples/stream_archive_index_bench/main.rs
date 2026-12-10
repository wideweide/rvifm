//! RESEARCH-STREAM-ARCHIVE：流式压缩归档（tar.gz / tar.xz / tar.bz2 / tar.zst / deb）
//! 「索引 + 检查点」方案的实测 benchmark。
//!
//! 不进默认构建（dev-dep iluvatar，仅 examples 编译）：
//!     cargo run --example stream_archive_index_bench -- [--sizes 100m,1g] [--keep]
//!
//! 测量（每个归档文件）：
//!   first_index_ms   首次索引（全量解压一遍建检查点）
//!   index_bytes     序列化索引大小（占归档比例）
//!   index_load_ms   二次加载索引（读盘 + 反序列化 + from_parts）
//!   list_ms         索引建成后列出成员（应接近免费）
//!   range_read_ms   单文件预览读取（64KB 区间，取中间偏移）
//!   small_read_ms   小文件整读
//! 输出 CSV（stdout），末尾附 raw ar 头扫描耗时（deb 的 ar 层免解压列成员成本）。

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

use iluvatar::sync::Archive;

const SMALL_FILES: usize = 300;
const SMALL_BYTES: usize = 128 * 1024;
const PREVIEW_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Gz,
    Xz,
    #[allow(dead_code)] // IDX-1：bz2 feature 已移除，保留枚举位供参考（数据在调研文档）。
    Bz2,
    Zst,
    DebGz, // deb 容器 + data.tar.gz
    DebXz,
}

impl Format {
    fn label(self) -> &'static str {
        match self {
            Format::Gz => "tar.gz",
            Format::Xz => "tar.xz",
            Format::Bz2 => "tar.bz2",
            Format::Zst => "tar.zst",
            Format::DebGz => "deb(data.tar.gz)",
            Format::DebXz => "deb(data.tar.xz)",
        }
    }
}

fn run(cmd: &str, dir: &Path) -> std::io::Result<()> {
    let status = Command::new("sh")
        .arg("-c")
        .arg(cmd)
        .current_dir(dir)
        .status()?;
    if !status.success() {
        return Err(std::io::Error::other(format!("cmd failed: {cmd}")));
    }
    Ok(())
}

/// 生成合成归档：小文件 300×128KB + 大文件补齐到目标大小。
fn make_fixture(stage: &Path, target_bytes: u64) -> std::io::Result<()> {
    fs::create_dir_all(stage)?;
    if stage.join("payload.bin").exists() {
        return Ok(()); // 已生成
    }
    let small_total = SMALL_FILES as u64 * SMALL_BYTES as u64;
    let big = target_bytes.saturating_sub(small_total + 2 * 1024 * 1024);
    for i in 0..SMALL_FILES {
        let name = format!("small-{i:03}.txt");
        let chunk = vec![b'a'; SMALL_BYTES];
        fs::write(stage.join(&name), chunk)?;
    }
    // 大文件：伪随机但确定性（xorshift），避免压缩到接近 0（失真压缩比）。
    let mut seed: u64 = 0x9E3779B97F4A7C15;
    let mut buf = vec![0u8; 1024 * 1024];
    let f = fs::File::create(stage.join("payload.bin"))?;
    let mut w = std::io::BufWriter::new(f);
    let mut remaining = big;
    while remaining > 0 {
        // PCG 式：只用乘法 LCG 的高比特（低比特周期极短，会被压缩到失真）。
        for b in buf.iter_mut() {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            *b = (seed >> 33) as u8;
        }
        let n = (remaining as usize).min(buf.len());
        w.write_all(&buf[..n])?;
        remaining -= n as u64;
    }
    w.flush()?;
    Ok(())
}

fn build_archive(stage: &Path, out: &Path, fmt: Format) -> std::io::Result<()> {
    if out.exists() {
        return Ok(());
    }
    // 公共：raw data.tar（tar 容器）。
    if !stage.join("data.tar").exists() {
        run("tar -cf data.tar --exclude=./data.tar -C . .", stage)?;
    }
    match fmt {
        Format::DebGz | Format::DebXz => {
            // deb = ar 容器（debian-binary + control.tar.gz + data.tar.*），ar 层无压缩。
            let inner_ext = if fmt == Format::DebGz { "gz" } else { "xz" };
            let data_inner = stage.join(format!("data.tar.{inner_ext}"));
            if !data_inner.exists() {
                let cmd = match fmt {
                    Format::DebGz => "gzip -6 -c data.tar > data.tar.gz",
                    _ => "xz -1 -c data.tar > data.tar.xz",
                };
                run(cmd, stage)?;
            }
            if !stage.join("debian-binary").exists() {
                fs::write(stage.join("debian-binary"), "2.0\n")?;
            }
            if !stage.join("control.tar.gz").exists() {
                fs::write(stage.join("control"), "Package: bench\nVersion: 0\n")?;
                run("tar -czf control.tar.gz control", stage)?;
            }
            let ar_member = format!("data.tar.{inner_ext}");
            run(
                &format!(
                    "ar r archive.deb debian-binary control.tar.gz {ar_member}",
                    ar_member = ar_member
                ),
                stage,
            )?;
            // 输出 = 完整 ar 容器（iluvatar ar 引擎列其成员）。
            fs::copy(stage.join("archive.deb"), out)?;
        }
        _ => {
            let cmd = match fmt {
                Format::Gz => "gzip -6 -c data.tar > data.tar.gz",
                Format::Xz => "xz -1 -c data.tar > data.tar.xz",
                Format::Bz2 => "bzip2 -1 -c data.tar > data.tar.bz2",
                Format::Zst => "zstd -3 -c data.tar > data.tar.zst",
                _ => unreachable!(),
            };
            run(cmd, stage)?;
            let produced = match fmt {
                Format::Gz => stage.join("data.tar.gz"),
                Format::Xz => stage.join("data.tar.xz"),
                Format::Bz2 => stage.join("data.tar.bz2"),
                Format::Zst => stage.join("data.tar.zst"),
                _ => unreachable!(),
            };
            fs::copy(&produced, out)?;
        }
    }
    Ok(())
}

/// raw ar 头扫描（免解压列成员）——deb 的 ar 层成本。
fn ar_scan_cost(path: &Path) -> Option<(usize, f64)> {
    let data = fs::read(path).ok()?;
    // ar 头：!<arch>\n 后每成员 60 字节头（name[16] mtime[12] uid[6] gid[6] mode[8] size[10] fmag[2]）。
    if data.len() < 8 || &data[..8] != b"!<arch>\n" {
        return None;
    }
    let mut count = 0usize;
    let mut off = 8usize;
    while off + 60 <= data.len() {
        let hdr = &data[off..off + 60];
        if hdr.len() < 60 || &hdr[58..60] != b"`\n" {
            break;
        }
        let size_str = std::str::from_utf8(&hdr[48..58]).ok()?.trim();
        let size: u64 = size_str.parse().ok()?;
        count += 1;
        off += 60 + ((size as usize) + 1).div_ceil(2) * 2; // 2 字节对齐
    }
    Some((count, data.len() as f64))
}

struct Row {
    fmt: &'static str,
    archive_bytes: u64,
    first_index_ms: f64,
    index_bytes: u64,
    index_load_ms: f64,
    list_ms: f64,
    members: usize,
    range_read_ms: f64,
    small_read_ms: f64,
    member_extract_ms: f64,
}

fn bench_archive(path: &Path, fmt: Format) -> Option<Row> {
    let meta = fs::metadata(path).ok()?;
    let archive_bytes = meta.len();

    // 1) 首次索引（全量解压一遍）。
    let t = Instant::now();
    let file = fs::File::open(path).ok()?;
    let archive = Archive::new(file).ok()?;
    let first_index_ms = t.elapsed().as_secs_f64() * 1000.0;

    // 2) 列成员（索引内，免费）与成员数。
    let t = Instant::now();
    let entries = archive.list();
    let list_ms = t.elapsed().as_secs_f64() * 1000.0;
    let members = entries.len();

    // 3) 索引大小与二次加载。
    let idx_bytes = archive.index().to_bytes().ok()?.len() as u64;
    let idx_path = path.with_extension("idx");
    let idx_bytes_vec = archive.index().to_bytes().ok()?;
    fs::write(&idx_path, idx_bytes_vec).ok()?;
    let t = Instant::now();
    let idx_disk = fs::read(&idx_path).ok()?;
    let index = iluvatar::ArchiveIndex::from_bytes(&idx_disk).ok()?;
    let file2 = fs::File::open(path).ok()?;
    let mut archive2 = Archive::from_parts(file2, index);
    let index_load_ms = t.elapsed().as_secs_f64() * 1000.0;

    // 4) 单文件预览：中间偏移 64KB（big payload）+ 小文件整读 + 成员落盘。
    // deb：两级路径——先 ar 层取 data.tar.* 成员字节（免解压），再对成员建索引
    // （冷路径；成员索引缓存后此步消失——调研结论用）。
    let (range_read_ms, small_read_ms, member_extract_ms) =
        if fmt == Format::DebGz || fmt == Format::DebXz {
            let inner_ext = if fmt == Format::DebGz { "gz" } else { "xz" };
            let member = format!("data.tar.{inner_ext}");
            if !entries.iter().any(|e| e.path == member) {
                return None;
            }
            let pdir = path.parent()?;
            let archive_name = path.file_name()?.to_string_lossy().into_owned();
            if run(
                &format!(
                    "ar p '{archive_name}' {member} > /tmp/rvifm-bench-member",
                    archive_name = archive_name,
                    member = member
                ),
                pdir,
            )
            .is_err()
            {
                eprintln!("deb step1 fail: ar p {archive_name} {member}");
                return None;
            }
            let tmp_member = Path::new("/tmp/rvifm-bench-member");
            let t = Instant::now();
            let mut member_archive = Archive::new(fs::File::open(tmp_member).ok()?).ok()?;
            let member_index_ms = t.elapsed().as_secs_f64() * 1000.0;
            // 先取路径/偏移（ment_entries 借用 member_archive，读取前释放）。
            let (big_path, mid, small_path) = {
                let ment_entries = member_archive.list();
                let big = ment_entries
                    .iter()
                    .find(|e| e.path.ends_with("payload.bin"))
                    .or_else(|| ment_entries.last())?;
                let mid = big
                    .size
                    .saturating_div(2)
                    .min(big.size.saturating_sub(PREVIEW_BYTES as u64));
                let small_e = ment_entries
                    .iter()
                    .find(|e| e.path.starts_with("small-"))
                    .or_else(|| ment_entries.first())?;
                (big.path.clone(), mid, small_e.path.clone())
            };
            let t = Instant::now();
            let chunk = member_archive
                .read_file_range(&big_path, mid, PREVIEW_BYTES as u64)
                .ok()?;
            let range_ms = t.elapsed().as_secs_f64() * 1000.0;
            let _ = chunk.len();
            // 5) 小文件整读 + 落盘（yyp/:extract 路径：read_file → fs::write）。
            let t = Instant::now();
            let small = member_archive.read_file(&small_path).ok()?;
            fs::write("/tmp/rvifm-bench-member-out", &small).ok()?;
            let small_ms = t.elapsed().as_secs_f64() * 1000.0;
            (range_ms + member_index_ms, small_ms, small_ms)
        } else {
            let big_entry = entries
                .iter()
                .find(|e| e.path.ends_with("payload.bin"))
                .or_else(|| entries.last())?;
            let mid = big_entry
                .size
                .saturating_div(2)
                .min(big_entry.size.saturating_sub(PREVIEW_BYTES as u64));
            let t = Instant::now();
            let chunk = archive2
                .read_file_range(&big_entry.path, mid, PREVIEW_BYTES as u64)
                .ok()?;
            let range_read_ms = t.elapsed().as_secs_f64() * 1000.0;
            let _ = chunk.len();

            // 5) 小文件整读 + 落盘（yyp/:extract 路径：read_file → fs::write）。
            let small_entry = entries
                .iter()
                .find(|e| e.path.starts_with("small-"))
                .or_else(|| entries.first())?;
            let t = Instant::now();
            let small = archive2.read_file(&small_entry.path).ok()?;
            fs::write("/tmp/rvifm-bench-member-out", &small).ok()?;
            let small_read_ms = t.elapsed().as_secs_f64() * 1000.0;
            (range_read_ms, small_read_ms, small_read_ms)
        };

    Some(Row {
        fmt: fmt.label(),
        archive_bytes,
        first_index_ms,
        index_bytes: idx_bytes,
        index_load_ms,
        list_ms,
        members,
        range_read_ms,
        small_read_ms,
        member_extract_ms,
    })
}

fn parse_size(s: &str) -> Option<u64> {
    match s.to_ascii_lowercase().trim() {
        "100m" => Some(100 * 1024 * 1024),
        "1g" => Some(1024 * 1024 * 1024),
        _ => None,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let sizes: Vec<u64> = args
        .windows(2)
        .find(|w| w[0] == "--sizes")
        .and_then(|w| w[1].split(',').map(parse_size).collect())
        .unwrap_or_else(|| vec![100 * 1024 * 1024]);
    let keep = args.iter().any(|a| a == "--keep");

    let root = std::env::temp_dir().join("rvifm-stream-archive-bench");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();

    println!(
        "format,archive_bytes,first_index_ms,index_bytes,index_pct,index_load_ms,list_ms,members,range_read_ms,small_read_ms,member_extract_ms"
    );
    for &target in &sizes {
        let stage = root.join(format!("stage-{target}"));
        make_fixture(&stage, target).unwrap();
        for fmt in [
            Format::Gz,
            Format::Xz,
            Format::Zst,
            Format::DebGz,
            Format::DebXz,
        ] {
            let out = root.join(format!("archive-{}-{}", fmt.label(), target));
            if let Err(e) = build_archive(&stage, &out, fmt) {
                eprintln!("skip {}: {e}", fmt.label());
                continue;
            }
            eprintln!("== {} ({}) ==", fmt.label(), out.display());
            match bench_archive(&out, fmt) {
                Some(row) => {
                    let index_pct = (row.index_bytes as f64 / row.archive_bytes as f64) * 100.0;
                    println!(
                        "{},{},{:.1},{},{:.2},{:.2},{:.3},{},{:.2},{:.2},{:.2}",
                        row.fmt,
                        row.archive_bytes,
                        row.first_index_ms,
                        row.index_bytes,
                        index_pct,
                        row.index_load_ms,
                        row.list_ms,
                        row.members,
                        row.range_read_ms,
                        row.small_read_ms,
                        row.member_extract_ms,
                    );
                }
                None => eprintln!("bench failed: {}", out.display()),
            }
            // raw ar 头扫描（仅 deb）。
            if matches!(fmt, Format::DebGz | Format::DebXz)
                && let Some((n, bytes)) = ar_scan_cost(&out)
            {
                println!("ar_scan,{},{},N/A,N/A,N/A,N/A,N/A,N/A,N/A", bytes, n);
            }
        }
    }
    if !keep {
        let _ = fs::remove_dir_all(&root);
    }
}
