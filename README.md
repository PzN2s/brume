![brume](assets/brume-v5.png)

## about

brume is a braille tui
realtime fft music viz
live sys stats
palette sync

## requirements

to run the installer

    python3 3.8 or newer
    linux or unix shell

to build brume-glyph

    one of these
    gcc or clang with pkg-config or pkgconf and cairo pango dev libs
    nix-shell with cairo pango pkg-config

if build deps are missing installer needs

    network access
    supported package manager
    root or sudo or doas

installer does not install python3
installer does not download source code

## install

run from repo root

    nix build
    cp result/bin/brume ~/.local/bin/brume

install glyph tool

    python3 tools/install.py

uninstall glyph tool

    python3 tools/uninstall.py

manual build

    cd tools
    make install

## run

    brume

## glyph tool

brume-glyph renders utf8 lyrics like arabic and japanese
it outputs raw rgba frames for kitty graphics
args w h c1 c2 c3 s1 s2 s3
legacy mode reads text from stdin

## keys

1 to 0 scene switch
m auto scene
t sys stats
c clock
f focus
n notes and todo
p palette lab
h hud
q quit
