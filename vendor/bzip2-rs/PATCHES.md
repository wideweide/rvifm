# rvifm bzip2-rs fork patches

Base: bzip2-rs 0.1.2 (MIT/Apache-2.0), copied verbatim into this vendor directory.

## Patch set

1. `decoder/mod.rs` / `decoder/reader.rs`: track block boundaries and expose
   `BlockSpan` + `block_index()`; add `DecoderReader::new_at` for resuming at a
   block bit offset.
2. No changes to Huffman/BWT/MTF/RLE algorithms.

Upstream PR is preferred if maintainers accept; otherwise this vendor tree stays
pinned and patches are reapplied on upstream upgrades. Run the full-decode vs
per-block-resume parity test after any upstream update.

Known upstream limitation (reproduced with unpatched 0.1.2): a bzip2 stream whose
compressed block is slightly larger than `max_blocksize` (incompressible data) fails with
`huffman bitstream truncated`. rvifm falls back to sequential decompression for such streams.

## BZ2-V3 parallel first scan (no fork change)

The v3 parallel first-scan implementation (`src/archive/bz2_parallel.rs`) composes the
existing public API — one `Decoder::new_at` per block plus rayon, with `block_index()` spans
recorded in block order. It does **not** modify this fork's decoder state machine, Huffman/BWT/MTF
algorithms, `new_at`, or `close_block`; no new patch entries are required. Any decode failure
(including the upstream `huffman bitstream truncated` case) falls back to the sequential path
in the main program.
