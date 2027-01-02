#!/usr/bin/env bash
set -euo pipefail
umask 077
mkdir -p local/study/minilm/local
exec >local/study/minilm/setup.log 2>&1
cd local/study/minilm
uv venv --python 3.13 local/env
uv pip install --exclude-newer 2026-11-01 --python local/env/bin/python onnxruntime==1.31.1 tokenizers==0.23.3 numpy==2.5.4
for f in onnx/model_quint8_avx2.onnx tokenizer.json; do
  curl -fsSL --retry 2 "https://huggingface.co/sentence-transformers/all-MiniLM-L6-v2/resolve/main/$f" -o "local/${f##*/}"
done
cd local
sha256sum -c <<'SUMS'
b941bf19f1f1283680f449fa6a7336bb5600bdcd5f84d10ddc5cd72218a0fd21  model_quint8_avx2.onnx
be50c3628f2bf5bb5e3a7f17b1f74611b2561a3a27eeab05e5aa30f411572037  tokenizer.json
SUMS
