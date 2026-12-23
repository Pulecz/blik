#!/bin/sh
# pkg/smoke.sh - an installed blik in a fresh container: does it show a picture and play a clip? (T-549 to T-551)
# As root there: a small Wayland compositor with a screen nobody sees, then blik on it; the answer is the colour in the middle
# of that screen. The picture is red. The clip is blue, then green, so green means that it plays; it is VP9, which every
# distribution's mpv has. Used by pkg/rpm/build.sh (RPM_SMOKE), pkg/deb/build.sh and pkg/nix/check.sh.
set -eu
say() { echo "smoke: $*"; }

if command -v dnf > /dev/null; then
    dnf -y -q install sway grim mesa-dri-drivers mesa-libEGL
elif command -v zypper > /dev/null; then
    zypper --non-interactive -q install --no-recommends sway grim Mesa-dri Mesa-libEGL1
elif command -v apt-get > /dev/null; then
    DEBIAN_FRONTEND=noninteractive apt-get -qq -y install --no-install-recommends sway grim libgl1-mesa-dri libegl-mesa0
elif command -v pacman > /dev/null; then
    pacman -S --noconfirm --needed sway grim mesa
fi > /tmp/smoke-install.log 2>&1 || { cat /tmp/smoke-install.log; exit 1; }

dir=$(mktemp -d)
export XDG_RUNTIME_DIR="$dir/run" HOME="$dir/home" LIBGL_ALWAYS_SOFTWARE=1
# Debian 13's llvmpipe (Mesa 25.0) leaves a clip this small black, in mpv's own window as well; Mesa's other software renderer shows it
grep -qs '^PRETTY_NAME="Debian GNU/Linux 13' /etc/os-release && export GALLIUM_DRIVER=softpipe
export WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1
mkdir -m 700 "$XDG_RUNTIME_DIR"
mkdir "$HOME"
cd "$dir"
base64 -d > red.png << 'END'
iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAIAAAAlC+aJAAAACXBIWXMAAAABAAAAAQBPJcTWAAAAZElEQVR4nO3PQQ3AIADAQEjQAv5NoGsieFyW9BS08549
/mzpgFcNaA1oDWgNaA1oDWgNaA1oDWgNaA1oDWgNaA1oDWgNaA1oDWgNaA1oDWgNaA1oDWgNaA1oDWgNaA1oDWgNaB/3nwIRgzwjqwAAAABJRU5ErkJggg==
END
base64 -d > two.webm << 'END'
GkXfo59ChoEBQveBAULygQRC84EIQoKEd2VibUKHgQJChYECGFOAZwEAAAAAAASXEU2bdLpNu4tTq4QVSalmU6yBoU27i1OrhBZUrmtTrIHGTbuMU6uEElTD
Z1OsggEjTbuMU6uEHFO7a1OsggSB7AEAAAAAAABZAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA
AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAVSalmoCrXsYMPQkBNgIRMYXZmV0GETGF2ZkSJiECncAAAAAAAFlSua9iuAQAAAAAAAE/XgQFzxYgAAAAA
AAAAAZyBACK1nIN1bmSIgQCGhVZfVlA5g4EBI+ODhAX14QDgkbCCAUC6gfCagQJVsIRVuYEBVe6BAOwBAAAAAAAAAgAAElTDZ9Rzc9FjwItjxYgAAAAAAAAA
AWfInEWjh0VOQ09ERVJEh49MYXZjIGxpYnZweC12cDlnyKFFo4hEVVJBVElPTkSHkzAwOjAwOjAzLjAwMDAwMDAwMAAfQ7Z1Qv/ngQCjs4EAAICCSYNCABPw
DvYAOCQcGIwAAFBh9jAAAGbd1L/////Q8n///mpOoqUZuqIwEE/QAKOXgQBkAIYAQJKcAFQAAAQmrAAAXpHF4ACjloEAyACGAECSnABS4AADIAAAXpHF4ACj
loEBLACGAECSnABUAAADIAAAXpHF4ACjloEBkACGAECSnABRgAADIAAAXpHF4ACjloEB9ACGAECSnABUAAADIAAAXpHF4ACjloECWACGAECSnABS4AADIAAA
XpHF4ACjloECvACGAECSnABUAAADIAAAXpHF4ACjloEDIACGAECSnABPIAADIAAAXpHF4ACjloEDhACGAECSnABUAAADIAAAXpHF4ACjloED6ACGAMCSnABP
IAADIAAAXpHF4ACjloEETACGAECSnABUAAADIAAAXpHF4ACjloEEsACGAECSnABRgAADIAAAXpHF4ACjloEFFACGAECSnABUAAADIAAAXpHF4ACjloEFeACG
AECSnABS4AADIAAAXpHF4ACjpIEF3ACGAECSnABUAAAHYQYhV7QAAABUEAAEVoUjcwZsPfLwgKOWgQZAAIYAQJKcAE8gAAMgAABekcXgAKOWgQakAIYAQJKc
AFQAAAMgAABekcXgAKOWgQcIAIYAQJKcAFLgAAMgAABekcXgAKOWgQdsAIYAQJKcAFQAAAMgAABekcXgAKOWgQfQAIYAwJKcAE8gAAMgAABekcXgAKOWgQg0
AIYAQJKcAFQAAAMgAABekcXgAKOWgQiYAIYAQJKcAFLgAAMgAABekcXgAKOWgQj8AIYAQJKcAFQAAAMgAABekcXgAKOWgQlgAIYAQJKcAE8gAAMgAABekcXg
AKOWgQnEAIYAQJKcAFQAAAMgAABekcXgAKOWgQooAIYAQJKcAFLgAAMgAABekcXgAKOWgQqMAIYAQJKcAFQAAAMgAABekcXgAKOWgQrwAIYAQJKcAFGAAAMg
AABekcXgAKOWgQtUAIYAQJKcAFQAAAMgAABekcXgABxTu2uRu4+zgQC3iveBAfGCAXzwgQM=
END
printf 'output * resolution 800x600\ndefault_border none\n' > sway.conf
printf '[ui]\nchrome = "minimal"\n[video]\nat_end = "stay"\n' > blik.toml

# until SECONDS COMMAND...: true once COMMAND is; looks ten times a second
until_true() {
    tries=$(($1 * 10)); shift
    while ! "$@"; do
        tries=$((tries - 1))
        [ "$tries" -gt 0 ] || return 1
        sleep 0.1
    done
}
display() {
    for s in "$XDG_RUNTIME_DIR"/wayland-*[0-9]; do
        [ -S "$s" ] && WAYLAND_DISPLAY=${s##*/} && return 0
    done
    return 1
}
# middle R G B: is the pixel in the middle of the screen of this colour, give or take 16?
middle() {
    grim -t ppm shot.ppm 2> /dev/null || return 1
    # the file begins with P6, 800 600 and 255 in 15 bytes
    # shellcheck disable=SC2046 # three numbers
    set -- "$@" $(od -An -tu1 -j $((15 + (300 * 800 + 400) * 3)) -N 3 shot.ppm)
    seen="$4 $5 $6"
    for d in $(($1 - $4)) $(($2 - $5)) $(($3 - $6)); do
        [ "$d" -ge -16 ] && [ "$d" -le 16 ] || return 1
    done
}

# some distributions give sway a capability that a container refuses to start; a copy has none
cp "$(command -v sway)" sway
./sway -c sway.conf > sway.log 2>&1 &
sway=$!
until_true 20 display || { cat sway.log; say "no screen"; exit 1; }
export WAYLAND_DISPLAY
seen=nothing
look() { # look WHAT R G B: waits for that colour
    until_true 20 middle "$2" "$3" "$4" || { cat blik.log; say "$1: wanted $2 $3 $4, saw $seen"; exit 1; }
    say "$1: $seen"
}
blik --version
blik -v --config blik.toml red.png > blik.log 2>&1 &
b=$!
look "the picture" 200 40 40
kill "$b"
wait "$b" || true
blik -v --config blik.toml two.webm > blik.log 2>&1 &
b=$!
look "the clip starts" 40 40 200
look "the clip plays on" 40 160 40
kill "$b" "$sway"
say "PASS, $(blik --version | head -n 1 | cut -d " " -f 1-2): a picture shown, a clip played"
