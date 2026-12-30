#!/bin/sh
# Downloads the two Bergamot models Translated needs into models/enar and models/aren.
# Files come from Mozilla's Remote Settings CDN, the same copies Firefox uses. 72.6 MB in total (72,626,380 bytes).
set -eu
base=https://firefox-settings-attachments.cdn.mozilla.net/main-workspace/translations-models
fetch() { mkdir -p "$(dirname "$2")"; echo "-> $2"; curl -fsSL -o "$2" "$1"; }
mkdir -p models/enar models/aren
fetch $base/e282aa49-a77e-466e-b1b7-f98f34a9ea58.bin models/enar/model.enar.intgemm.alphas.bin
fetch $base/793d9667-7929-4375-855d-96bbed2f113d.spm models/enar/vocab.enar.spm
fetch $base/d821aec4-485b-4747-b643-6e63cda5117d.bin models/enar/lex.50.50.enar.s2t.bin
fetch $base/d66f948a-452f-45d4-adc1-e9cb9acb8766.bin models/aren/model.aren.intgemm.alphas.bin
fetch $base/2dc6ab68-1f3e-4149-9c7c-d3dc1e6f70c3.spm models/aren/vocab.aren.spm
fetch $base/856e509e-56c6-4b05-ab20-acd66650eaf0.bin models/aren/lex.50.50.aren.s2t.bin
echo "done: models/enar and models/aren"
