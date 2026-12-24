#!/usr/bin/env bash
# Weighs the old guard: programs known for staying small while doing real work.
# The weight classes are set from these readings (skills/onemeg/references/classes.md).
# Runs in CI on Windows; each program is weighed twice, empty and holding a real document.
#
#   bash scripts/old-guard.sh <path to onemeg.exe>
#
# Writes guard-<program>-<rest|work>-scorecard.json into the folder it is run from.
# A program that cannot be fetched is skipped, and the tables say so.
set -u
scale=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
root=$PWD
tmp=${RUNNER_TEMP:-/tmp}/old-guard
load=$tmp/load
mkdir -p "$tmp"
node scripts/make-load.mjs "$load"
win() { cygpath -w "$1"; }

# weigh <name> <rest|work> <class> <exe> <folder it ships in> [arguments for the program...]
weigh() {
  local name=$1 kind=$2 class=$3 exe=$4 ship=$5
  shift 5
  if [ ! -f "$exe" ]; then
    echo "::warning::old guard: $name was not found, skipped"
    return
  fi
  echo "--- $name ($kind, $class class)"
  "$scale" weigh "$exe" --ship "$ship" --class "$class" --json -- "$@" > "$root/guard-$name-$kind-scorecard.json"
  NO_COLOR=1 node "$root/scripts/scorecard-table.mjs" "$name=$root/guard-$name-$kind-scorecard.json" | tail -1
}

# --- utility class ---------------------------------------------------------
notepad="$SYSTEMROOT/System32/notepad.exe"
echo "--- notepad (work: a 100 KB note typed, saved to nowhere, deleted)"
"$scale" weigh "$notepad" --class utility --json \
  --task "powershell -NoProfile -ExecutionPolicy Bypass -File $(win "$root/skills/onemeg/example-app/task.ps1")" \
  > "$root/guard-notepad-work-scorecard.json" || true

choco install everything.portable -y --no-progress > "$tmp/choco-everything.log" 2>&1 || choco install everything -y --no-progress >> "$tmp/choco-everything.log" 2>&1 || tail -5 "$tmp/choco-everything.log"
everything=$(find /c/ProgramData/chocolatey/lib "/c/Program Files/Everything" -iname 'Everything*.exe' 2>/dev/null | head -1)
weigh everything rest utility "${everything:-missing}" "$(dirname "${everything:-/}")" || true

# --- document class --------------------------------------------------------
sevenzip="/c/Program Files/7-Zip"
weigh 7zip rest document "$sevenzip/7zFM.exe" "$sevenzip" || true
weigh 7zip work document "$sevenzip/7zFM.exe" "$sevenzip" "$(win "$load/many")" || true

mkdir -p "$tmp/npp"
gh release view --repo notepad-plus-plus/notepad-plus-plus --json tagName,assets --jq '.tagName, (.assets[].name)' | head -40
gh release download --repo notepad-plus-plus/notepad-plus-plus --pattern 'npp.*.portable.x64.zip' --dir "$tmp/npp" --clobber \
  && 7z x -y -o"$tmp/npp/app" "$tmp"/npp/*.zip > /dev/null
npp=$(find "$tmp/npp/app" -iname 'notepad++.exe' 2>/dev/null | head -1)
weigh notepadpp rest document "${npp:-missing}" "$tmp/npp/app" -multiInst -nosession || true
weigh notepadpp work document "${npp:-missing}" "$tmp/npp/app" -multiInst -nosession "$(win "$load/big.txt")" || true

choco install sumatrapdf.portable -y --no-progress > "$tmp/choco-sumatra.log" 2>&1 || tail -5 "$tmp/choco-sumatra.log"
sumatra=$(find /c/ProgramData/chocolatey/lib/sumatrapdf* -iname 'SumatraPDF*.exe' 2>/dev/null | head -1)
weigh sumatrapdf rest document "${sumatra:-missing}" "$(dirname "${sumatra:-/}")" || true
weigh sumatrapdf work document "${sumatra:-missing}" "$(dirname "${sumatra:-/}")" "$(win "$load/book.pdf")" || true

# --- media class -----------------------------------------------------------
paint="$SYSTEMROOT/System32/mspaint.exe"
echo "--- paint (work: a 12-megapixel picture)"
"$scale" weigh "$paint" --class media --json -- "$(win "$load/photo.bmp")" > "$root/guard-paint-work-scorecard.json" || true

mkdir -p "$tmp/jpegview"
gh release view --repo sylikc/jpegview --json tagName,assets --jq '.tagName, (.assets[].name)' | head -40
gh release download --repo sylikc/jpegview --pattern '*.zip' --dir "$tmp/jpegview" --clobber \
  && for z in "$tmp"/jpegview/*.zip; do 7z x -y -o"$tmp/jpegview/app" "$z" > /dev/null; done
jpegview=$(find "$tmp/jpegview/app" -ipath '*64*' -iname 'JPEGView.exe' 2>/dev/null | head -1)
weigh jpegview work media "${jpegview:-missing}" "$(dirname "${jpegview:-/}")" "$(win "$load/photo.bmp")" || true

mkdir -p "$tmp/mpc"
gh release view --repo clsid2/mpc-hc --json tagName,assets --jq '.tagName, (.assets[].name)' | head -40
gh release download --repo clsid2/mpc-hc --pattern 'MPC-HC.*.x64.zip' --dir "$tmp/mpc" --clobber \
  && 7z x -y -o"$tmp/mpc/app" "$tmp"/mpc/*.zip > /dev/null
mpc=$(find "$tmp/mpc/app" -iname 'mpc-hc64.exe' 2>/dev/null | head -1)
weigh mpchc rest media "${mpc:-missing}" "$(dirname "${mpc:-/}")" || true

echo "--- what was weighed"
ls -1 "$root"/guard-*-scorecard.json 2>/dev/null
for f in "$root"/guard-*-scorecard.json; do
  echo "== $f"
  node -e 'const j=JSON.parse(require("fs").readFileSync(process.argv[1],"utf8"));const m=j.measured;const mb=b=>b==null?"-":(b/1048576).toFixed(2);console.log(`file ${mb(m.fileBytes)} rest ${mb(m.privateBytes)} peak ${mb(m.peakPrivateBytes)} after ${mb(m.afterTaskBytes)} kept ${mb(m.keptBytes)} freeze ${m.freezeMs} startup ${m.startupMs} procs ${m.processes} cpu ${m.idleCpuPercent} notes ${JSON.stringify(j.notes)}`)' "$f" || true
done
exit 0
