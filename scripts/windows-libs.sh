#!/bin/bash
# The libraries blik uses on Windows, each compiled from its pinned source in the container of pkg/windows/Containerfile
# (T-543, T-545): scripts/windows-libs.sh
#   out/lib/libmpv-2.dll, out/lib/libarchive-13.dll   loaded at the first video, the first book
#   prefix/                                           static libraries: linked into blik.exe and blik_jxl.dll
#   out/licenses/, out/licenses/SOURCES.txt           what the zip must carry
# in ~/.cache/blik/windows-libs/<hash of the two files that decide it>, so it is made once (about 10 min) and again only when
# one of them changes. Every download is checked against scripts/windows-libs.tsv. The last line printed is that folder.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
list=$root/scripts/windows-libs.tsv
base=${WINDOWS_LIBS:-${XDG_CACHE_HOME:-$HOME/.cache}/blik/windows-libs}

if [ "${1-}" != inside ]; then
    # shellcheck source=scripts/windows-image.sh
    . "$root/scripts/windows-image.sh"
    dir=$base/$(cat "$list" "$0" "$root/pkg/windows/Containerfile" | sha256sum | cut -c1-12)
    if [ ! -e "$dir/done" ]; then
        mkdir -p "$base/src" "$dir"
        while IFS=$(printf "\t") read -r name version sum url _; do
            [ "${name#\#}" = "$name" ] || continue
            f=$base/src/$name-$version.tar
            [ -e "$f" ] || { curl -sSfL --retry 3 -m 300 -o "$f.part" "$url" && mv "$f.part" "$f"; }
            echo "$sum  $f" | sha256sum -c --quiet || { echo "windows-libs: $url is not the pinned file" >&2; exit 1; }
        done < "$list"
        # shellcheck disable=SC2154 # windows-image.sh sets it
        podman run --rm -v "$root/scripts":/scripts:ro -v "$base/src":/src:ro -v "$dir":/work -e JOBS="${JOBS:-12}" \
            -w /work "$image" nice -n 15 bash /scripts/windows-libs.sh inside >&2
        touch "$dir/done"
    fi
    echo "$dir"
    exit 0
fi

# --- inside the container: /src the archives, /work this build ---------------------------------------------------------
T=x86_64-w64-mingw32
P=/work/prefix
export CC=$T-gcc-posix CXX=$T-g++-posix AR=$T-ar NM=$T-nm RANLIB=$T-ranlib STRIP=$T-strip WINDRES=$T-windres
# checks for a buffer written over its end, as Arch's own packages have them (T-576)
guard="-fstack-protector-strong -D_FORTIFY_SOURCE=3"
export CFLAGS="-O2 -pipe $guard" CXXFLAGS="-O2 -pipe $guard" LDFLAGS="-static -fstack-protector-strong"
export PKG_CONFIG_LIBDIR=$P/lib/pkgconfig PKG_CONFIG_PATH=
mkdir -p "$P/lib/pkgconfig" /work/build /work/made /work/log /work/out/lib /work/out/licenses

cat > /work/cross.ini <<<"[binaries]
c = \"$CC\"
cpp = \"$CXX\"
ar = \"$AR\"
strip = \"$STRIP\"
windres = \"$WINDRES\"
dlltool = \"$T-dlltool\"
nasm = \"nasm\"
pkg-config = \"pkg-config\"
[built-in options]
c_args = [\"-I$P/include\", \"-fstack-protector-strong\", \"-D_FORTIFY_SOURCE=3\"]
cpp_args = [\"-I$P/include\", \"-fstack-protector-strong\", \"-D_FORTIFY_SOURCE=3\"]
c_link_args = [\"-static\", \"-L$P/lib\", \"-fstack-protector-strong\"]
cpp_link_args = [\"-static\", \"-L$P/lib\", \"-fstack-protector-strong\"]
[properties]
needs_exe_wrapper = true
[host_machine]
system = \"windows\"
cpu_family = \"x86_64\"
cpu = \"x86_64\"
endian = \"little\"
"
sed -i "s/\"/\x27/g" /work/cross.ini

cat > /work/cross.cmake <<<"set(CMAKE_SYSTEM_NAME Windows)
set(CMAKE_SYSTEM_PROCESSOR x86_64)
set(CMAKE_C_COMPILER $CC)
set(CMAKE_CXX_COMPILER $CXX)
set(CMAKE_RC_COMPILER $WINDRES)
set(CMAKE_FIND_ROOT_PATH $P)
set(CMAKE_FIND_ROOT_PATH_MODE_PROGRAM NEVER)
set(CMAKE_FIND_ROOT_PATH_MODE_LIBRARY ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_INCLUDE ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_PACKAGE ONLY)
"

meson_() { # the options after the source folder
    meson setup b --cross-file /work/cross.ini --prefix "$P" --libdir lib --buildtype release --default-library static \
        --wrap-mode nofallback -Dprefer_static=true "$@"
    ninja -C b -j "$JOBS" install
}
cmake_() {
    cmake -S . -B b -G Ninja -DCMAKE_TOOLCHAIN_FILE=/work/cross.cmake -DCMAKE_INSTALL_PREFIX="$P" -DCMAKE_INSTALL_LIBDIR=lib \
        -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF -DCMAKE_POLICY_VERSION_MINIMUM=3.5 "$@"
    ninja -C b -j "$JOBS" install
}

do_zlib() { cmake_ -DZLIB_BUILD_TESTING=OFF -DZLIB_BUILD_SHARED=OFF -DZLIB_BUILD_EXAMPLES=OFF; [ -e "$P/lib/libz.a" ] || cp "$P"/lib/libz*.a "$P/lib/libz.a"; }
do_libiconv() { ./configure --host=$T --prefix="$P" --enable-static --disable-shared --disable-nls; make -j "$JOBS" install; }
do_uchardet() { cmake_ -DBUILD_BINARY=OFF -DBUILD_STATIC=ON; }
do_lcms2() { meson_ -Dtests=disabled -Dutils=false; }
do_dav1d() { meson_ -Denable_tools=false -Denable_tests=false; }
do_freetype() { meson_ -Dharfbuzz=disabled -Dpng=disabled -Dbrotli=disabled -Dbzip2=disabled -Dzlib=system; }
do_fribidi() { meson_ -Dtests=false -Ddocs=false -Dbin=false; }
do_harfbuzz() { meson_ -Dtests=disabled -Ddocs=disabled -Dutilities=disabled -Dglib=disabled -Dgobject=disabled -Dcairo=disabled -Dfreetype=enabled; }
do_libass() { meson_ -Dfontconfig=disabled -Dlibunibreak=disabled -Drequire-system-font-provider=true; }
do_luajit() {
    env -u CFLAGS -u CXXFLAGS -u LDFLAGS -u CC -u AR -u STRIP make -j "$JOBS" amalg TARGET_SYS=Windows HOST_CC=cc CROSS=$T- STATIC_CC=$T-gcc-posix \
        DYNAMIC_CC=$T-gcc-posix TARGET_LD=$T-gcc-posix BUILDMODE=static
    make install PREFIX="$P" TARGET_SYS=Windows INSTALL_DEP= FILE_T=luajit.exe LDCONFIG=true
    sed -i "s/^Libs.private:.*/Libs.private: -lm/" "$P/lib/pkgconfig/luajit.pc" # it names Linux libraries
}
do_ffmpeg() {
    ./configure --prefix="$P" --enable-cross-compile --cross-prefix=$T- --cc="$CC" --cxx="$CXX" --arch=x86_64 --target-os=mingw32 \
        --pkg-config=pkg-config --pkg-config-flags=--static --extra-cflags="-I$P/include $guard" --extra-ldflags="-L$P/lib -static -fstack-protector-strong" \
        --enable-static --disable-shared --disable-programs --disable-doc --disable-debug --disable-avdevice \
        --disable-encoders --enable-encoder=mjpeg,png --disable-muxers --enable-muxer=spdif \
        --enable-libdav1d --enable-schannel --enable-zlib --enable-iconv
    make -j "$JOBS" install
}
do_vulkan-headers() { cp -R include/vulkan include/vk_video "$P/include/"; } # libplacebo reads them with Vulkan off, too
do_libplacebo() { meson_ -Dvulkan=disabled -Dopengl=disabled -Dd3d11=disabled -Dglslang=disabled -Dshaderc=disabled -Dlcms=enabled -Ddovi=disabled -Dlibdovi=disabled -Ddemos=false -Dtests=false; }
do_mpv() {
    ln -sf "$P/lib/libiconv.a" "/usr/$T/lib/" # meson looks for it only in the folders of the compiler
    # 0.42.0 forgets a file that hardware decoding calls when mpv has no Direct3D 11 output of its own
    sed -i "s|^    sources += files('video/d3d.c',$|    sources += files('video/d3d.c', 'video/out/gpu/d3d11_helpers.c',|" meson.build
    grep -q "video/d3d.c', 'video/out/gpu/d3d11_helpers.c" meson.build
    # one DLL with everything in it: the static libraries above, and gcc's own (-static)
    meson setup b --cross-file /work/cross.ini --prefix "$P" --libdir lib --buildtype release --default-library shared \
        --wrap-mode nofallback -Dprefer_static=true -Dcplayer=false -Dlibmpv=true -Dtests=false -Dbuild-date=false \
        -Dlua=luajit -Djavascript=disabled -Dlcms2=enabled -Duchardet=enabled -Diconv=enabled -Dzlib=enabled -Dwasapi=enabled \
        -Dplain-gl=enabled -Dgl-win32=enabled -Dd3d-hwaccel=enabled -Dd3d9-hwaccel=enabled -Dgl-dxinterop-d3d9=enabled \
        -Dvulkan=disabled -Dd3d11=disabled -Ddirect3d=disabled -Dshaderc=disabled -Dspirv-cross=disabled -Dwin32-smtc=disabled \
        -Dmanpage-build=disabled -Dlibarchive=disabled -Djpeg=disabled \
        -Dc_args="-I$P/include $guard -DHAVE_DXGI_DEBUG_D3D11=1" # mpv looks whether mingw has it only with d3d11 on
    ninja -C b -j "$JOBS" install
    cp "$P/bin/libmpv-2.dll" /work/out/lib/ && $STRIP /work/out/lib/libmpv-2.dll
}
do_libjpeg-turbo() { cmake_ -DENABLE_SHARED=OFF -DENABLE_STATIC=ON -DWITH_TURBOJPEG=ON -DREQUIRE_SIMD=ON -DWITH_TOOLS=OFF -DWITH_TESTS=OFF; }
do_libwebp() { cmake_ -DWEBP_BUILD_{ANIM_UTILS,CWEBP,DWEBP,GIF2WEBP,IMG2WEBP,VWEBP,WEBPINFO,WEBPMUX,EXTRAS}=OFF; }
do_libde265() { cmake_ -DENABLE_SDL=OFF -DENABLE_DECODER=OFF -DENABLE_ENCODER=OFF; }
do_libheif() {
    CXXFLAGS="$CXXFLAGS -DLIBDE265_STATIC_BUILD" cmake_ -DENABLE_PLUGIN_LOADING=OFF -DWITH_LIBDE265=ON -DWITH_DAV1D=ON -DWITH_LIBDE265_PLUGIN=OFF -DWITH_DAV1D_PLUGIN=OFF \
        -DWITH_{X265,AOM_DECODER,AOM_ENCODER,SvtEnc,RAV1E,JPEG_DECODER,JPEG_ENCODER,OpenJPEG_DECODER,OpenJPEG_ENCODER,KVAZAAR,X264}=OFF \
        -DWITH_{OpenH264_DECODER,FFMPEG_DECODER,OPENJPH_ENCODER,UNCOMPRESSED_CODEC,LIBSHARPYUV,EXAMPLES,GDK_PIXBUF}=OFF -DBUILD_TESTING=OFF -DBUILD_DOCUMENTATION=OFF
}
do_brotli() { cmake_ -DBROTLI_DISABLE_TESTS=ON -DBROTLI_BUILD_TOOLS=OFF; }
do_highway() { cmake_ -DBUILD_TESTING=OFF -DHWY_ENABLE_{TESTS,EXAMPLES,CONTRIB}=OFF; }
do_libjxl() {
    cmake_ -DBUILD_TESTING=OFF -DJPEGXL_FORCE_SYSTEM_{BROTLI,HWY,LCMS2}=ON -DJPEGXL_ENABLE_{TOOLS,DOXYGEN,MANPAGES,BENCHMARK,EXAMPLES,JNI,SJPEG,OPENEXR,SKCMS,FUZZERS,DEVTOOLS,JPEGLI}=OFF \
        -DJPEGXL_BUNDLE_LIBPNG=OFF -DJPEGXL_STATIC=OFF
}
do_xz() { cmake_ -DXZ_TOOL_{XZ,XZDEC,LZMADEC,LZMAINFO,SCRIPTS}=OFF -DXZ_NLS=OFF -DXZ_DOC=OFF -DBUILD_TESTING=OFF; }
do_zstd() { cd build/cmake; cmake_ -DZSTD_BUILD_PROGRAMS=OFF -DZSTD_BUILD_SHARED=OFF -DZSTD_BUILD_STATIC=ON -DZSTD_BUILD_TESTS=OFF; }
do_libarchive() {
    ./configure --host=$T --prefix="$P" --enable-static --disable-shared --disable-bsdtar --disable-bsdcat --disable-bsdcpio --disable-bsdunzip \
        --without-bz2lib --without-libb2 --without-lz4 --without-lzo2 --without-cng --without-openssl --without-xml2 --without-expat \
        CPPFLAGS="-I$P/include" LDFLAGS="-L$P/lib -static"
    make -j "$JOBS" install
    # libtool put whole libraries into it as members, which no linker reads
    $AR t "$P/lib/libarchive.a" | grep "[.]a$" | xargs -r $AR d "$P/lib/libarchive.a"
    # its calls in one DLL, with zlib, xz and zstd inside
    $CC -shared -static -s -o /work/out/lib/libarchive-13.dll -Wl,--whole-archive "$P/lib/libarchive.a" -Wl,--no-whole-archive \
        -Wl,--export-all-symbols -L"$P/lib" -lz -llzma -lzstd -liconv -lbcrypt -lws2_32 -lxmllite -lole32
}

while IFS=$(printf "\t") read -r name version sum url licence text; do
    [ "${name#\#}" = "$name" ] || continue
    mark=/work/made/$name
    [ -e "$mark" ] && continue
    start=$SECONDS
    mkdir -p "/work/build/$name.new"
    tar -xf "/src/$name-$version.tar" -C "/work/build/$name.new" --strip-components=1
    dir=/work/build/$name-$(date +%s)
    mv -T "/work/build/$name.new" "$dir"
    cd "$dir"
    set +e # not in the if: there bash ignores the inner set -e
    (set -e; "do_$name") > "/work/log/$name.log" 2>&1
    rc=$?
    set -e
    if [ $rc != 0 ]; then
        echo "windows-libs: $name $version failed" >&2; tail -40 "/work/log/$name.log" >&2; exit 1
    fi
    cd "$dir"
    cp "$text" "/work/out/licenses/$name.txt"
    printf "%s %s, %s\n  %s\n" "$name" "$version" "$licence" "$url" >> /work/out/licenses/SOURCES.txt
    touch "$mark"
    echo "windows-libs: $name $version, $((SECONDS - start)) s"
done < /scripts/windows-libs.tsv
# gcc's own, beside ours: where only these are, the linker of blik.exe cannot take the ones that need a DLL
for l in libstdc++.a libpthread.a libwinpthread.a; do cp "$($CXX -print-file-name=$l)" "$P/lib/"; done
# a build system that drops the flags is a fault here, not a surprise later; LuaJIT is left out, it builds without them on purpose
for l in libavcodec libavformat libavutil libswscale libswresample libass libfreetype libfribidi libharfbuzz libdav1d libplacebo \
    liblcms2 libuchardet libturbojpeg libwebp libwebpdemux libheif libde265 libjxl libbrotlidec liblzma libzstd libarchive; do
    $NM "$P/lib/$l.a" 2>/dev/null | grep "__stack_chk_fail" > /dev/null || { echo "windows-libs: $l was built without the stack guard" >&2; exit 1; }
done
rm -rf /work/build # 1 GB that nobody reads again

