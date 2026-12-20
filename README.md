# sd-storage

SD card and FAT32 code for bare-metal Rust, `no_std` and chip-neutral, shared by Zomp's board support crates ([rockchip-hal](https://github.com/zompinc/rockchip-hal), [rpi-hal](https://github.com/zompinc/rpi-hal), [sunxi-hal](https://github.com/zompinc/sunxi-hal)) so that each one only drives its own controller.

- `sd-card` (`crates/sd-card`): the SD memory card protocol. Identification, a 4-bit bus at high speed when the card has it, 512-byte block reads and writes, and `begin_write`/`poll_write` for a program that must write between other work (moving audio). A HAL implements the `Bus` trait for its host controller; nothing here knows a chip.
- `fat32-volume` (`crates/fat32-volume`): a FAT32 volume for files that only grow, such as recordings. It finds or writes an MBR partition after a boot area, formats it, and creates, writes and deletes files in the root directory, without allocating. The free space is counted a step at a time (`count_free`), so a program can do it between other work. The device is behind its `Disk` trait; the `sd-card` feature implements it for `sd_card::Card`.

Neither crate uses `unsafe`, and both are tested on the host: the FAT32 tests run on an in-memory disk and read the result back with the `fatfs` crate, as a PC would.

## Where the code came from

The code was moved here, with its history, from rockchip-hal's `src/sd.rs` and `src/fat32.rs` at commit [`d3ddbed`](https://github.com/zompinc/rockchip-hal/commit/d3ddbed) (`master`, 2026-12-19), using `git filter-repo`. The commits before this repository's own keep their original authors and messages; paths were rewritten to `crates/sd-card/src/lib.rs` and `crates/fat32-volume/src/`, and pull request numbers to `zompinc/rockchip-hal#<n>`.

## Build and test

The toolchain is pinned in `rust-toolchain.toml`; rustup installs it on first use.

```sh
cargo test --workspace --all-features
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo build --workspace --all-features --target aarch64-unknown-none-softfloat
```

`pnpm install` sets up the pre-commit hook (Prettier, final newlines, `cargo fmt --check`).

## Using it

The crates are not on crates.io (`publish = false`). Depend on them by git revision:

```toml
sd-card = { git = "https://github.com/zompinc/sd-storage", rev = "<commit>" }
fat32-volume = { git = "https://github.com/zompinc/sd-storage", rev = "<commit>", features = ["sd-card"] }
```

Use the same revision for both, so that `fat32-volume` implements `Disk` for the same `sd_card::Card` the HAL builds.

With `sd-card`'s `ab-boot` feature, which implements ab-boot's `BlockDevice` for `Card`, pin ab-boot to the revision this repository's `crates/sd-card/Cargo.toml` uses. Cargo treats two revisions of one git crate as two crates, so with another revision the build fails with "`BlockDevice` is not implemented for `Card`".

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
