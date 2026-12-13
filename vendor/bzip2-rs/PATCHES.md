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
