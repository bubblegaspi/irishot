#!/bin/sh
# Compila irishot y lo instala en ~/.local. Si ya estaba, lo actualiza.
# Uso: recursos/instalar.sh [--quitar]
# Aquí se borra y se sobrescribe: sin HOME no se sigue, para que ninguna ruta acabe apuntando a otro sitio.
set -eu
casa="${HOME:?no hay HOME}"
bin="$casa/.local/bin/irishot"
icono="$casa/.local/share/icons/hicolor/scalable/apps/irishot.svg"
entrada="$casa/.local/share/applications/irishot.desktop"
if [ "${1:-}" = --quitar ]; then
    rm -f "$bin" "$entrada" "$icono"
    echo "Quitado."
    exit
fi
cd "$(dirname "$0")/.."
cargo build --release
install -Dm755 target/release/irishot "$bin"
install -Dm644 recursos/irishot.svg "$icono"
install -Dm644 recursos/irishot.desktop "$entrada"
sed -i "s|^Exec=irishot$|Exec=$bin|" "$entrada"
echo "Instalado en $bin"
