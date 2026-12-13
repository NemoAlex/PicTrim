# PicTrim development guide

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="readme/assets/nsh-logo-solid-white.svg">
    <img src="readme/assets/nsh-logo-solid-black.svg" alt="" width="20" height="20" align="absmiddle">
  </picture>
  The UI is built with <a href="https://nsh.dev/">NSH</a>.
</p>

[PicTrim](../README.md) · [Chinese README](readme/README.zh-CN.md) · [Release workflow (Chinese)](release.md)

## Prerequisites

- [Rust 1.97.0](../rust-toolchain.toml) · [NSH CLI v0.9.0](https://nsh.dev/) · Node.js 22
- libvips · [Installation guide](https://www.libvips.org/install.html)

Run commands from the repository root. Follow the setup for your platform, then use the same terminal for testing and packaging. PicTrim builds [QPDF, zlib and libjpeg](../vendor/README.md) statically from bundled sources. You can skip installing QPDF, CMake and libclang.

### macOS · Apple Silicon

```bash
brew install vips libarchive
export PKG_CONFIG_PATH="$(brew --prefix libarchive)/lib/pkgconfig:${PKG_CONFIG_PATH:-}"
pkg-config --modversion vips libarchive
```

### macOS · Intel

The [release workflow](../.github/workflows/release.yml) uses conda-forge binaries on Intel Macs. With Conda installed, run the following commands.

```bash
conda create -n pictrim --override-channels -c conda-forge libvips=8.19.0 pkg-config zlib expat libxml2-devel libintl-devel
conda activate pictrim
export PKG_CONFIG="$CONDA_PREFIX/bin/pkg-config"
export PKG_CONFIG_LIBDIR="$CONDA_PREFIX/lib/pkgconfig:$CONDA_PREFIX/share/pkgconfig"
export RUSTFLAGS="-C link-arg=-Wl,-rpath,$CONDA_PREFIX/lib"
export PICTRIM_BUILD_RPATH="$CONDA_PREFIX/lib"
```

### Windows x64

Download the [libvips development ZIP](https://github.com/libvips/build-win64-mxe/releases) (`vips-dev-x64-all-*.zip`). Replace the example path with the extracted directory containing `bin` and `lib`.

```powershell
$env:VIPS_DIR = "C:\path\to\vips-dev-8.x"
$env:Path = "$env:VIPS_DIR\bin;$env:Path"
node scripts/stage-vips-dlls.mjs
```

## Run and test

```bash
nsh check
nsh test
nsh run
```

## Local packaging

The post-build script recreates `release/PicTrim/` and bundles the required libraries. Back up any files you want to keep before running it.

### macOS

```bash
nsh package --target macos
node scripts/post-build.mjs
```

### Windows

```powershell
nsh package --target windows
node scripts/post-build.mjs
```
