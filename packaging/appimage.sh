#!/bin/sh
# Uso (na raiz do projeto, depois de cargo build --release): sh packaging/appimage.sh
set -e
D=$PWD/target/AppDir; T=$PWD/target/dl; B=$D/usr/bin
rm -rf "$D"; mkdir -p "$B" "$D/usr/lib" "$T"
get() { [ -s "$T/$1" ] || curl -fsSL -o "$T/$1" "$2"; }
get yt-dlp https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux
get deno.zip https://github.com/denoland/deno/releases/latest/download/deno-x86_64-unknown-linux-gnu.zip
get ffmpeg.tar.xz https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linux64-gpl.tar.xz
get tool https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
cp target/release/baixador "$T/yt-dlp" "$B/"
python3 -m zipfile -e "$T/deno.zip" "$B"
tar -xJf "$T/ffmpeg.tar.xz" -C "$B" --strip-components=2 --wildcards '*/bin/ffmpeg' '*/bin/ffprobe'
chmod +x "$B"/* "$T/tool"
for l in $(ldd "$B/baixador" | awk '/xkbcommon|xcb-xkb/ {print $3}'); do cp -L "$l" "$D/usr/lib/"; done
cat > "$D/AppRun" <<'RUN'
#!/bin/sh
H=$(dirname "$(readlink -f "$0")")
export LD_LIBRARY_PATH="$H/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
exec "$H/usr/bin/baixador" "$@"
RUN
chmod +x "$D/AppRun"
printf '[Desktop Entry]\nType=Application\nName=Baixador\nExec=baixador\nIcon=baixador\nCategories=AudioVideo;\n' > "$D/baixador.desktop"
echo '<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256"><rect width="256" height="256" rx="48" fill="#2563eb"/><path d="M128 48v120m-48-48 48 48 48-48M64 208h128" fill="none" stroke="#fff" stroke-width="22"/></svg>' > "$D/baixador.svg"
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$T/tool" "$D" target/Baixador-x86_64.AppImage
