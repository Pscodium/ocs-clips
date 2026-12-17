#!/bin/sh
# Baixa as dependências nativas não versionadas para native/vendor/ (RNNoise e Opus), com versão
# fixa e SHA-256 conferido. Só é preciso para compilar; o binário final já traz tudo linkado.
#
# Uso: sh scripts/fetch-vendor.sh
#   PRINT_HASHES=1  mostra os hashes baixados em vez de conferir (ao trocar de versão)
#
# RNNoise: https://github.com/xiph/rnnoise (tag v0.2), BSD-3. Só os fontes de inferência.
# Opus:    https://opus-codec.org, BSD-3. Só os fontes do encoder/decoder, sem os modelos de dnn/.
set -eu

RNNOISE_COMMIT=904a876dce1f9ab8860c0a5000ed151f9f6eef58
RNNOISE_SHA=975488a6b6ed404b176f9e7a72b418470e50b1e7596f875eb7799f5b785e3ebf
RNNOISE_MODEL=0b50c45
RNNOISE_MODEL_SHA=4ac81c5c0884ec4bd5907026aaae16209b7b76cd9d7f71af582094a2f98f4b43
OPUS_VERSION=1.5.2
OPUS_SHA=65c1d2f78b9f2fb20082c38cbe47c951ad5839345876e46941612ee87f9a7ce1

cd "$(dirname "$0")/../native/vendor"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# fetch <url> <arquivo> <sha256>
fetch() {
  curl -sSfL --retry 3 "$1" -o "$2"
  got=$(sha256sum "$2" | cut -d' ' -f1)
  if [ "${PRINT_HASHES:-}" = 1 ]; then
    echo "$got  $1"
  elif [ "$got" != "$3" ]; then
    echo "SHA-256 não confere: $1" >&2
    echo "  esperado $3" >&2
    echo "  obtido   $got" >&2
    exit 1
  fi
}

stamp_ok() { [ -f "$1/.version" ] && [ "$(cat "$1/.version")" = "$2" ]; }

if ! stamp_ok rnnoise "$RNNOISE_COMMIT"; then
  fetch "https://github.com/xiph/rnnoise/archive/$RNNOISE_COMMIT.tar.gz" "$tmp/rnnoise.tar.gz" "$RNNOISE_SHA"
  fetch "https://media.xiph.org/rnnoise/models/rnnoise_data-$RNNOISE_MODEL.tar.gz" "$tmp/model.tar.gz" "$RNNOISE_MODEL_SHA"
  tar -xzf "$tmp/rnnoise.tar.gz" -C "$tmp"
  src="$tmp/rnnoise-$RNNOISE_COMMIT"
  tar -xzf "$tmp/model.tar.gz" -C "$src"
  rm -rf rnnoise
  mkdir -p rnnoise/src/x86 rnnoise/include
  cp "$src/COPYING" rnnoise/
  cp "$src/include/rnnoise.h" rnnoise/include/
  cp "$src"/src/*.h rnnoise/src/
  cp "$src"/src/x86/*.h rnnoise/src/x86/
  for f in denoise rnn pitch kiss_fft celt_lpc nnet nnet_default parse_lpcnet_weights rnnoise_tables rnnoise_data; do
    cp "$src/src/$f.c" rnnoise/src/
  done
  echo "$RNNOISE_COMMIT" > rnnoise/.version
  echo "rnnoise $RNNOISE_COMMIT ok"
fi

if ! stamp_ok opus "$OPUS_VERSION"; then
  fetch "https://downloads.xiph.org/releases/opus/opus-$OPUS_VERSION.tar.gz" "$tmp/opus.tar.gz" "$OPUS_SHA"
  tar -xzf "$tmp/opus.tar.gz" -C "$tmp"
  rm -rf opus
  mkdir opus
  for d in include src celt silk; do cp -r "$tmp/opus-$OPUS_VERSION/$d" opus/; done
  cp "$tmp/opus-$OPUS_VERSION/COPYING" "$tmp/opus-$OPUS_VERSION"/*_sources.mk opus/
  echo "$OPUS_VERSION" > opus/.version
  echo "opus $OPUS_VERSION ok"
fi
