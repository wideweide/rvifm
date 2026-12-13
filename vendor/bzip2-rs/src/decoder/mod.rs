//! bzip2 decoding APIs

use std::convert::TryInto;

pub use self::error::DecoderError;
pub use self::reader::DecoderReader;
use crate::bitreader::BitReader;
use crate::block::Block;
use crate::header::Header;

mod error;
mod reader;

/// A low-level decoder implementation
///
/// This decoder does no IO by itself, instead enough data
/// has to be written to it in order for it to be able
/// to decode the next block. After that the decompressed content
/// for the block can be read until all of the data from the block
/// has been exhausted.
/// Repeating this process for every block in sequence will result
/// into the entire file being decompressed.
///
/// ```rust
/// use bzip2_rs::decoder::{Decoder, ReadState, WriteState};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let mut compressed_file: &[u8] = include_bytes!("../../tests/samplefiles/sample1.bz2").as_ref();
/// let mut output = Vec::new();
///
/// let mut decoder = Decoder::new();
///
/// assert!(
///     !compressed_file.is_empty(),
///     "empty files will cause the following loop to spin forever"
/// );
///
/// let mut buf = [0; 1024];
/// loop {
///     match decoder.read(&mut buf)? {
///         ReadState::NeedsWrite(space) => {
///             // `Decoder` needs more data to be written to it before it
///             // can decode the next block.
///             // If we reached the end of the file `compressed_file.len()` will be 0,
///             // signaling to the `Decoder` that the last block is smaller and it can
///             // proceed with reading.
///             match decoder.write(&compressed_file)? {
///                 WriteState::NeedsRead => unreachable!(),
///                 WriteState::Written(written) => compressed_file = &compressed_file[written..],
///             };
///         }
///         ReadState::Read(n) => {
///             // `n` uncompressed bytes have been read into `buf`
///             output.extend_from_slice(&buf[..n]);
///         }
///         ReadState::Eof => {
///             // we reached the end of the file
///             break;
///         }
///     }
/// }
///
/// // `output` contains the decompressed file
/// let decompressed_file: &[u8] = include_bytes!("../../tests/samplefiles/sample1.ref").as_ref();
/// assert_eq!(output, decompressed_file);
/// #
/// # Ok(())
/// # }
/// ```
pub struct Decoder {
    header_block: Option<(Header, Block)>,

    skip_bits: usize,
    in_buf: Vec<u8>,

    eof: bool,

    /// rvifm fork: absolute bit offset of the first byte currently in `in_buf`.
    stream_discarded_bits: u64,
    /// rvifm fork: total decompressed bytes emitted so far.
    decompressed_total: u64,
    /// rvifm fork: (compressed bit start, uncompressed start) of the in-flight block.
    pending_block: Option<(u64, u64)>,
    /// rvifm fork: completed block spans.
    blocks: Vec<BlockSpan>,
}

/// rvifm fork: one bzip2 block's compressed/uncompressed span.
#[derive(Debug, Clone, Copy)]
pub struct BlockSpan {
    /// Absolute compressed bit offset of the block magic.
    pub comp_bit_start: u64,
    /// Absolute compressed bit offset just after the block.
    pub comp_bit_end: u64,
    /// Decompressed byte offset where this block starts.
    pub uncomp_start: u64,
    /// Decompressed bytes produced by this block.
    pub uncomp_len: u64,
}

/// State returned by [`Decoder::write`]
pub enum WriteState {
    /// Enough data has already been written to [`Decoder`]
    /// in order for it to be able to decode the next block.
    /// Now call [`Decoder::read`] to read the decompressed data.
    NeedsRead,
    /// N. number of bytes have been written.
    Written(usize),
}

/// State returned by [`Decoder::read`]
pub enum ReadState {
    /// Not enough data has been written to the underlying [`Decoder`]
    /// in order to allow the next block to be decoded. Call
    /// [`Decoder::write`] to write more data. If the end of the file
    /// has been reached, call [`Decoder::write`] with an empty buffer.
    NeedsWrite(usize),
    /// N. number of data has been read
    Read(usize),
    /// The end of the compressed file has been reached and
    /// there is no more data to read
    Eof,
}

impl Decoder {
    /// Construct a new [`Decoder`], ready to decompress a new bzip2 file
    pub fn new() -> Self {
        Self {
            header_block: None,

            skip_bits: 0,
            in_buf: Vec::new(),

            eof: false,

            stream_discarded_bits: 0,
            decompressed_total: 0,
            pending_block: None,
            blocks: Vec::new(),
        }
    }

    /// rvifm fork: resume decoding at a block start. `bit_offset` is relative
    /// to the first byte supplied by the reader (0..8), i.e. `comp_bit_start % 8`.
    pub fn new_at(header: Header, bit_offset: usize) -> Self {
        let block = Block::new(header.clone());
        let mut decoder = Self::new();
        decoder.header_block = Some((header, block));
        decoder.skip_bits = bit_offset;
        decoder
    }

    /// rvifm fork: block spans observed so far.
    pub fn block_index(&self) -> &[BlockSpan] {
        &self.blocks
    }

    /// rvifm fork: close a block that was not terminated by a zero-length read
    /// (e.g. tar scanning stops at the end-of-archive marker).
    pub fn close_block(&mut self) {
        if let Some((start_bit, uncomp_start)) = self.pending_block.take() {
            self.blocks.push(BlockSpan {
                comp_bit_start: start_bit,
                comp_bit_end: self.stream_discarded_bits + self.skip_bits as u64,
                uncomp_start,
                uncomp_len: self.decompressed_total.saturating_sub(uncomp_start),
            });
        }
    }

    /// rvifm fork: stream header (`BZhN`), if parsed.
    pub fn header(&self) -> Option<Header> {
        self.header_block.as_ref().map(|(h, _)| h.clone())
    }

    fn space(&self) -> usize {
        match &self.header_block {
            Some((_, block)) if block.is_reading() => 0,
            Some((header, _)) => {
                let max_length = header.max_blocksize() as usize + (self.skip_bits / 8) + 1;
                max_length - self.in_buf.len()
            }
            None => {
                Header::from_raw_blocksize(1)
                    .expect("blocksize is valid")
                    .max_blocksize() as usize
                    + 4
            }
        }
    }

    /// Write more compressed data into this [`Decoder`]
    ///
    /// See the documentation for [`WriteState`] to decide
    /// what to do next.
    pub fn write(&mut self, buf: &[u8]) -> Result<WriteState, DecoderError> {
        let space = self.space();

        match &mut self.header_block {
            Some((_, block)) if block.is_reading() => Ok(WriteState::NeedsRead),
            Some((header, block)) => {
                let written = space.min(buf.len());

                self.in_buf.extend_from_slice(&buf[..written]);

                let minimum = (self.skip_bits / 8) + header.max_blocksize() as usize;
                if buf.is_empty() || self.in_buf.len() >= minimum {
                    block.set_ready_for_read();
                }

                Ok(WriteState::Written(written))
            }
            None => {
                let written = space.min(buf.len());
                self.in_buf.extend_from_slice(&buf[..written]);

                if self.in_buf.len() < 4 {
                    return Ok(WriteState::Written(buf.len()));
                }

                let header = Header::parse(self.in_buf[..4].try_into().unwrap())?;
                let block = Block::new(header.clone());
                self.header_block = Some((header, block));

                self.skip_bits = 4 * 8;

                if written == buf.len() {
                    return Ok(WriteState::Written(written));
                }

                match self.write(&buf[written..])? {
                    WriteState::NeedsRead => unreachable!(),
                    WriteState::Written(n) => Ok(WriteState::Written(n + written)),
                }
            }
        }
    }

    /// Read more decompressed data from this [`Decoder`]
    ///
    /// See the documentation for [`ReadState`] to decide
    /// what to do next.
    pub fn read(&mut self, buf: &mut [u8]) -> Result<ReadState, DecoderError> {
        match &mut self.header_block {
            Some(_) if self.eof => Ok(ReadState::Eof),
            Some((_, block)) if block.is_not_ready() => Ok(ReadState::NeedsWrite(self.space())),
            Some((_, block)) => {
                let mut reader = BitReader::new(&self.in_buf);
                reader.advance_by(self.skip_bits);

                let ready_for_read = block.is_ready_for_read();
                let block_start_rel = ready_for_read.then_some(reader.position());

                let read = block.read(&mut reader, buf)?;
                let finished = block.is_not_ready();

                // rvifm fork: record the block start lazily on its first output
                // byte (the same read may parse the block header and emit data).
                if self.pending_block.is_none()
                    && let Some(start_rel) = block_start_rel
                {
                    self.pending_block = Some((
                        self.stream_discarded_bits + start_rel as u64,
                        self.decompressed_total,
                    ));
                }
                self.decompressed_total = self.decompressed_total.saturating_add(read as u64);
                self.skip_bits = reader.position();

                // A block can finish on a zero-length read; close its span before
                // the NeedsWrite early return below.
                if finished {
                    if let Some((start_bit, uncomp_start)) = self.pending_block.take() {
                        self.blocks.push(BlockSpan {
                            comp_bit_start: start_bit,
                            comp_bit_end: self.stream_discarded_bits + self.skip_bits as u64,
                            uncomp_start,
                            uncomp_len: self.decompressed_total.saturating_sub(uncomp_start),
                        });
                    }
                    let bytes = self.skip_bits / 8;
                    self.in_buf.drain(..bytes);
                    self.stream_discarded_bits = self
                        .stream_discarded_bits
                        .saturating_add((bytes as u64) * 8);
                    self.skip_bits -= bytes * 8;
                }

                if read == 0 {
                    if !buf.is_empty() {
                        self.eof = ready_for_read;
                    }
                    return Ok(ReadState::NeedsWrite(self.space()));
                }

                Ok(ReadState::Read(read))
            }
            None => Ok(ReadState::NeedsWrite(self.space())),
        }
    }
}

impl Default for Decoder {
    fn default() -> Self {
        Self::new()
    }
}
