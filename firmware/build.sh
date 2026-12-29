#!/bin/zsh
set -e
cd ${0:a:h}
build=$PWD/.build
export PATH=$build/venv/bin:$build/arm/bin:$PATH
keymap=$build/qmk/keyboards/sofle/rev1/keymaps/monokeys
rm -rf $keymap
cp -R keymap $keymap
make -C $build/qmk -j6 SKIP_GIT=yes sofle/rev1:monokeys
cp $build/qmk/sofle_rev1_monokeys.uf2 $build/monokeys-sofle.uf2
mkdir -p ../crates/monokeys-app/assets/firmware
cp $build/monokeys-sofle.uf2 ../crates/monokeys-app/assets/firmware/monokeys-sofle.uf2
shasum -a 256 $build/monokeys-sofle.uf2
