# pkg/rpm/blik.spec - written by the /rpm skill from skill_rpm's rust.spec.in (T-551, D-449).
# One spec for Fedora and openSUSE (skill_rpm D-010); built by pkg/rpm/build.sh from the
# release tag (D-008) with the crates vendored from the tag's Cargo.lock (D-011).
%global repo blik
%if 0%{?fedora}
# Fedora builds every crate with one codegen unit; keep the project's own [profile.release]
# value (cargo's default: 16) so the build takes the time the project measured (D-014).
%global rustflags_codegen_units 16
%global rustflags_debuginfo 0
%endif
%if 0%{?suse_version}
%global build_rustflags -Clink-arg=-Wl,-z,relro,-z,now -C debuginfo=0 -C strip=none
%endif
# Both compile every crate with full debug information, for a second package that nobody gets: a release is the program alone.
# It cost 81 of 373 s of compiling on Fedora (T-593). Without that package rpm leaves the names in the program: `install -s`.
%global debug_package %{nil}

# What each distribution has the libraries for. Fedora 45 has libjxl 0.11, blik needs 0.12: no
# JPEG XL there. Tumbleweed has no Rust for wasm32: no histogram and no other plugin there.
%global features turbo,avif-out,heif,libwebp,png-squeeze,ipc,http,chrome-icons,video,comics
%if 0%{?fedora}
%global features %{features},wasm
%endif
%if 0%{?suse_version}
%global features %{features},jxl
%endif

# Tests that ask for more than there is: the mount table of a build root has no / (mock works in a chroot), libarchive before
# 3.8.11 lists the first part of a book in several parts, and neither distribution's libheif has an HEVC decoder.
%global skips --skip mountinfo_parses_and_unescapes --skip trash_places_read_the_mount_table --skip damaged_and_multi_volume_books
%global skips %{skips} --skip p3_heif_icc_and_avif_colour_tag --skip grid_heic_tile_by_tile --skip a_workers_context_holds_its_tiles

Name:           blik
Version:        0.8.13
Release:        1%{?dist}
Summary:        Keyboard-driven viewer for pictures and videos that sorts them into folders
# cargo2rpm license-summary of the vendored crates (skill_rpm D-018):
# (MIT OR Apache-2.0) AND NCSA
# (MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0
# (MIT OR Apache-2.0) AND Unicode-3.0
# 0BSD OR MIT OR Apache-2.0
# Apache-2.0
# Apache-2.0 AND ISC
# Apache-2.0 AND MIT
# Apache-2.0 OR GPL-2.0-only
# Apache-2.0 OR ISC OR MIT
# Apache-2.0 OR MIT
# Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT
# BSD-2-Clause
# BSD-2-Clause OR Apache-2.0 OR MIT
# BSD-3-Clause
# BSD-3-Clause OR Apache-2.0
# BSD-3-Clause OR MIT OR Apache-2.0
# BSL-1.0
# CC0-1.0 OR Apache-2.0
# CC0-1.0 OR MIT-0 OR Apache-2.0
# CDLA-Permissive-2.0
# GPL-3.0-or-later
# ISC
# MIT
# MIT OR Apache-2.0
# MIT OR Apache-2.0 OR LGPL-2.1-or-later
# MIT OR Apache-2.0 OR Zlib
# MIT OR Zlib OR Apache-2.0
# MPL-2.0
# Unicode-3.0
# Unlicense OR MIT
# Zlib
# Zlib OR Apache-2.0 OR MIT
License:        (MIT OR Apache-2.0) AND NCSA AND (MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0 AND (MIT OR Apache-2.0) AND Unicode-3.0 AND (0BSD OR MIT OR Apache-2.0) AND Apache-2.0 AND Apache-2.0 AND ISC AND Apache-2.0 AND MIT AND (Apache-2.0 OR GPL-2.0-only) AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR MIT) AND (Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT) AND BSD-2-Clause AND (BSD-2-Clause OR Apache-2.0 OR MIT) AND BSD-3-Clause AND (BSD-3-Clause OR Apache-2.0) AND (BSD-3-Clause OR MIT OR Apache-2.0) AND BSL-1.0 AND (CC0-1.0 OR Apache-2.0) AND (CC0-1.0 OR MIT-0 OR Apache-2.0) AND CDLA-Permissive-2.0 AND GPL-3.0-or-later AND ISC AND MIT AND (MIT OR Apache-2.0) AND (MIT OR Apache-2.0 OR LGPL-2.1-or-later) AND (MIT OR Apache-2.0 OR Zlib) AND (MIT OR Zlib OR Apache-2.0) AND MPL-2.0 AND Unicode-3.0 AND (Unlicense OR MIT) AND Zlib AND (Zlib OR Apache-2.0 OR MIT)
# LICENSE.dependencies contains a full license breakdown
URL:            https://github.com/Pulecz/%{repo}
Source0:        https://github.com/Pulecz/%{repo}/archive/refs/tags/v%{version}.tar.gz#/%{repo}-%{version}.tar.gz
# vendor/ and .cargo/config.toml from `cargo vendor` on the tag's Cargo.lock (build.sh).
Source1:        %{name}-%{version}-vendor.tar.xz

# built and tried on 64-bit x86 only
ExclusiveArch:  x86_64

BuildRequires:  cargo
BuildRequires:  rust
%if 0%{?fedora}
BuildRequires:  cargo-rpm-macros >= 26
BuildRequires:  rust-std-static-wasm32-unknown-unknown
%endif
%if 0%{?suse_version}
BuildRequires:  cargo-packaging
BuildRequires:  pkgconfig(libjxl) >= 0.12
# libheif's decoders are packages of their own there; this one is for AVIF
BuildRequires:  libheif-dav1d
Recommends:     libheif-dav1d
%endif
BuildRequires:  gcc
BuildRequires:  pkgconfig(libturbojpeg) >= 3.0
BuildRequires:  pkgconfig(libheif) >= 1.20
BuildRequires:  pkgconfig(libwebp)
BuildRequires:  pkgconfig(libdeflate)
# the tests pack comic books with it, and open the libarchive it brings
BuildRequires:  bsdtar
BuildRequires:  desktop-file-utils
# with a version: openSUSE's rpmlint takes every name in -theme for a brand and refuses it without one
Requires:       hicolor-icon-theme >= 0.17
# opened while blik runs, so rpm does not find them: videos, comic books, the window
Requires:       libmpv.so.2()(64bit)
Requires:       libarchive.so.13()(64bit)
Requires:       libEGL.so.1()(64bit)
Requires:       libwayland-client.so.0()(64bit)
Requires:       libwayland-egl.so.1()(64bit)
Requires:       libxkbcommon.so.0()(64bit)
# the same for a desktop on X11
Requires:       libX11.so.6()(64bit)
Requires:       libX11-xcb.so.1()(64bit)
Requires:       libXcursor.so.1()(64bit)
Requires:       libXi.so.6()(64bit)
Requires:       libxkbcommon-x11.so.0()(64bit)
# another of the three icons (View, Icon)
Suggests:       desktop-file-utils

%description
blik opens a picture, goes through its folder, shows the folder as a grid
beside a folder tree, and sorts files into target folders by single keys, with
100 steps of undo. It plays videos in the same window, one or many side by
side, compares pictures, and makes smaller, converted or cleaned copies.
It is made for Wayland. The manual is in the documentation folder.

%prep
%autosetup -n %{repo}-%{version} -a1
%if 0%{?fedora}
%cargo_prep -v vendor
%endif

%build
%if 0%{?fedora}
%cargo_build -n -f %{features} -- --package blik
%{cargo_license_summary}
%{cargo_license} > LICENSE.dependencies
%{cargo_vendor_manifest}
%endif
%if 0%{?suse_version}
%{cargo_build} --package blik --no-default-features --features %{features}
%{cargo_build} --package blik-jxl
%endif

%install
# the crates are a workspace: its one program and its one module are copied, for `cargo install` takes one crate
%if 0%{?fedora}
install -s -Dm0755 target/rpm/blik %{buildroot}%{_bindir}/blik
%endif
%if 0%{?suse_version}
install -s -Dm0755 target/release/blik %{buildroot}%{_bindir}/blik
# blik looks for its JPEG XL module in /usr/lib/blik, on every distribution
install -s -Dm0755 target/release/libblik_jxl.so %{buildroot}%{_prefix}/lib/blik/libblik_jxl.so
%endif
install -Dm0644 crates/blik-core/default-config.toml config.toml.example
install -m0644 crates/blik/assets/LICENSE-* .
install -Dm0644 -t %{buildroot}%{_datadir}/applications pkg/blik.desktop pkg/blik-link.desktop
install -Dm0644 -t %{buildroot}%{_datadir}/icons/hicolor/scalable/apps pkg/icons/*.svg
install -Dm0644 -t %{buildroot}%{_mandir}/man1 pkg/blik.1

%check
desktop-file-validate %{buildroot}%{_datadir}/applications/blik.desktop %{buildroot}%{_datadir}/applications/blik-link.desktop
%if 0%{?fedora}
# not cargo_test, which compiles the tests with the release's flags, link-time optimisation for each of 19 programs among them
CARGO_HOME=.cargo CARGO_INCREMENTAL=0 RUSTFLAGS= cargo test -j${RPM_BUILD_NCPUS} --no-fail-fast --config 'profile.dev.package."*".opt-level=0' --package blik --package blik-core --no-default-features --features %{features} -- %{skips}
%endif
%if 0%{?suse_version}
# the test programs look for the JPEG XL module beside themselves
install -Dm0755 target/release/libblik_jxl.so target/debug/libblik_jxl.so
# the libraries without optimisation, as in dist/PKGBUILD: compiled for the tests alone, they took longer than the program
%{cargo_test} --config 'profile.dev.package."*".opt-level=0' --package blik --package blik-core --no-default-features --features %{features} -- %{skips}
%endif

%files
%license LICENSE LICENSE-*
%if 0%{?fedora}
%license LICENSE.dependencies
%license cargo-vendor.txt
%endif
%doc README.md MANUAL.md config.toml.example
%{_datadir}/applications/blik.desktop
%{_datadir}/applications/blik-link.desktop
%{_datadir}/icons/hicolor/scalable/apps/blik*.svg
%{_mandir}/man1/blik.1*
%{_bindir}/blik
%if 0%{?suse_version}
%dir %{_prefix}/lib/blik
%{_prefix}/lib/blik/libblik_jxl.so
%endif

%changelog
* Fri Jan 01 2027 pulec - 0.8.13-1
- Release 0.8.13

* Fri Jan 01 2027 pulec - 0.8.12-1
- Release 0.8.12

* Fri Jan 01 2027 pulec - 0.8.11-1
- Release 0.8.11

* Fri Jan 01 2027 pulec - 0.8.10-1
- Release 0.8.10

* Thu Dec 31 2026 pulec - 0.8.9-1
- Release 0.8.9

* Thu Dec 31 2026 pulec - 0.8.8-1
- Release 0.8.8

* Wed Dec 30 2026 pulec - 0.8.7-1
- Release 0.8.7

* Wed Dec 30 2026 pulec - 0.8.6-1
- Release 0.8.6

* Tue Dec 29 2026 pulec - 0.8.5-1
- Release 0.8.5

* Tue Dec 29 2026 pulec - 0.8.4-1
- Release 0.8.4

* Sun Dec 27 2026 pulec - 0.8.3-1
- Release 0.8.3

* Thu Dec 24 2026 pulec - 0.7.0-1
- Release 0.7.0
