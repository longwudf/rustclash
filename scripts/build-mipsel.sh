#!/bin/sh
# Linux x86_64 CI runner. Rust does not distribute std for this tier-3 target.
set -eu
target=mipsel-unknown-linux-musl
toolchain=1.96.0
name=openwrt-toolchain-25.12.6-ramips-mt7621_gcc-14.3.0_musl.Linux-x86_64
sha=0521891369a3f9f8d85b35ef99e84fd533f7e6f1835a96b0f09d2b98d9d08946
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fetch_toolchain() {
    for base in https://downloads.openwrt.org https://mirrors.tuna.tsinghua.edu.cn/openwrt; do
        echo "获取 MT7621 工具链 $base"
        if curl -fLsS --connect-timeout 15 --max-time 90 --retry 1 --retry-max-time 95 \
            "$base/releases/25.12.6/targets/ramips/mt7621/$name.tar.zst" -o "$tmp/toolchain.tar.zst" &&
            echo "$sha  $tmp/toolchain.tar.zst" | sha256sum -c -; then
            return 0
        fi
    done
    echo "MT7621 工具链下载或校验失败" >&2
    return 1
}
fetch_toolchain
tar --zstd -xf "$tmp/toolchain.tar.zst" -C "$tmp"
lib="$tmp/$name/toolchain-mipsel_24kc_gcc-14.3.0_musl/lib"
gcc="$lib/gcc/mipsel-openwrt-linux-musl/14.3.0"
export RUSTUP_HOME="$tmp/rustup"
rustup toolchain install "$toolchain" --profile minimal --component rust-src
export RUSTUP_TOOLCHAIN="$toolchain"
# Keep linker inputs in a private sysroot; do not modify a shared rustup toolchain.
dest="$(rustc --print sysroot)/lib/rustlib/$target/lib/self-contained"
mkdir -p "$dest"
cp "$lib"/crt1.o "$lib"/crti.o "$lib"/crtn.o "$lib"/libc.a "$gcc"/crtbegin.o "$gcc"/crtend.o "$gcc"/libgcc.a "$gcc"/libgcc_eh.a "$dest/"
echo 'GROUP ( libgcc_eh.a libgcc.a )' > "$dest/libunwind.a"
unset RUSTFLAGS
export RUSTC_BOOTSTRAP=1 CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=8
export CARGO_TARGET_MIPSEL_UNKNOWN_LINUX_MUSL_RUSTFLAGS="-Zunstable-options -Clinker=rust-lld -Clinker-flavor=gnu-lld -Ctarget-feature=+crt-static -Clink-self-contained=yes -Crelocation-model=static -Cpanic=abort"
cargo build --locked -Zbuild-std=std,panic_abort --release --target "$target"
bin="${CARGO_TARGET_DIR:-target}/$target/release/rustclash"
readelf -h "$bin" | grep -i 'little endian'
readelf -h "$bin" | grep -i 'mips32r2'
if readelf -l -d "$bin" | grep -E 'INTERP|NEEDED'; then exit 1; fi
qemu-mipsel "$bin" --version
