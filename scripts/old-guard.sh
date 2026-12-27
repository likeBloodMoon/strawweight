#!/usr/bin/env bash
# Weighs the old guard, programs known for staying small while doing real work, and a
# few large editors for the studio class.
# The weight classes are set from these readings (skills/onemeg/references/classes.md).
# Runs in CI on Windows. Each program is weighed empty ("rest") and holding a real
# document ("work"); where its work can be driven without touching its window by hand,
# it is also weighed through a task ("task"), which adds what it keeps and how long it
# froze.
#
#   bash scripts/old-guard.sh <path to onemeg.exe>
#
# Writes guard-<program>-<rest|work|task>-scorecard.json into the folder it is run from.
# A program that cannot be fetched is skipped, and the tables say so.
set -u
scale=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
root=$PWD
tmp=${RUNNER_TEMP:-/tmp}/old-guard
load=$tmp/load
mkdir -p "$tmp"
node scripts/make-load.mjs "$load"
win() { cygpath -w "$1"; }
ps="powershell -NoProfile -ExecutionPolicy Bypass -File"

# weigh <name> <rest|work|task> <class> <exe> <folder it ships in, or - for the one file> [scale options...] [-- arguments for the program...]
weigh() {
  local name=$1 kind=$2 class=$3 exe=$4 ship=$5
  shift 5
  if [ ! -f "$exe" ]; then
    echo "::warning::old guard: $name was not found, skipped"
    return
  fi
  local shipped=()
  [ "$ship" != "-" ] && shipped=(--ship "$ship")
  echo "--- $name ($kind, $class class)"
  "$scale" weigh "$exe" "${shipped[@]}" --class "$class" --json "$@" > "$root/guard-$name-$kind-scorecard.json"
  node -e 'const j=JSON.parse(require("fs").readFileSync(process.argv[1],"utf8"));const m=j.measured;const mb=b=>b==null?"-":(b/1048576).toFixed(2);console.log(`    file ${mb(m.fileBytes)} MB · rest ${mb(m.privateBytes)} · peak ${mb(m.peakPrivateBytes)} · after ${mb(m.afterTaskBytes)} · kept ${mb(m.keptBytes)} · freeze ${m.freezeMs} ms · startup ${m.startupMs} ms · ${m.processes} proc · cpu ${m.idleCpuPercent} % · notes ${JSON.stringify(j.notes)}`)' "$root/guard-$name-$kind-scorecard.json"
}

# Start a freshly downloaded program once and throw the reading away, so that the
# startup times below are not the time it took to read it from disk the first time.
warm() {
  [ -f "$1" ] && "$scale" weigh "$1" --settle 2 --settle-max 2 --sample 1 --max-file 1gb > /dev/null 2>&1
  return 0
}

# --- utility class ---------------------------------------------------------
notepad="$SYSTEMROOT/System32/notepad.exe"
weigh notepad rest utility "$notepad" - || true
weigh notepad task utility "$notepad" - --task "$ps $(win "$root/skills/onemeg/example-app/task.ps1")" || true

# --- document class --------------------------------------------------------
sevenzip="/c/Program Files/7-Zip"
weigh 7zip rest document "$sevenzip/7zFM.exe" "$sevenzip" || true
weigh 7zip work document "$sevenzip/7zFM.exe" "$sevenzip" -- "$(win "$load/many")" || true

mkdir -p "$tmp/npp"
gh release download --repo notepad-plus-plus/notepad-plus-plus --pattern 'npp.*.portable.x64.zip' --dir "$tmp/npp" --clobber \
  && 7z x -y -o"$tmp/npp/app" "$tmp"/npp/*.zip > /dev/null
ls "$tmp/npp" 2>/dev/null
npp=$(find "$tmp/npp/app" -iname 'notepad++.exe' 2>/dev/null | head -1)
npp=${npp:-missing}
warm "$npp"
weigh notepadpp rest document "$npp" "$tmp/npp/app" -- -multiInst -nosession || true
weigh notepadpp work document "$npp" "$tmp/npp/app" -- -multiInst -nosession "$(win "$load/big.txt")" || true
weigh notepadpp task document "$npp" "$tmp/npp/app" \
  --task "$ps $(win "$root/scripts/old-guard-npp-task.ps1") -Exe $(win "$npp") -File $(win "$load/big.txt")" -- -nosession || true

choco install sumatrapdf.portable -y --no-progress > "$tmp/choco-sumatra.log" 2>&1 || tail -5 "$tmp/choco-sumatra.log"
sumatra=$(find /c/ProgramData/chocolatey/lib/sumatrapdf* -iname 'SumatraPDF*64*.exe' 2>/dev/null | head -1)
sumatra=${sumatra:-missing}
warm "$sumatra"
weigh sumatrapdf rest document "$sumatra" - || true
weigh sumatrapdf work document "$sumatra" - -- "$(win "$load/book.pdf")" || true

# --- media class -----------------------------------------------------------
paint="$SYSTEMROOT/System32/mspaint.exe"
weigh paint rest media "$paint" - || true
weigh paint work media "$paint" - -- "$(win "$load/photo.bmp")" || true

mkdir -p "$tmp/jpegview"
gh release download --repo sylikc/jpegview --pattern 'JPEGView_*.zip' --dir "$tmp/jpegview" --clobber \
  && 7z x -y -o"$tmp/jpegview/app" "$tmp"/jpegview/*.zip > /dev/null
ls "$tmp/jpegview" 2>/dev/null
jpegview=$(find "$tmp/jpegview/app" -ipath '*64*' -iname 'JPEGView.exe' 2>/dev/null | head -1)
jpegview=${jpegview:-missing}
warm "$jpegview"
weigh jpegview work media "$jpegview" "$(dirname "$jpegview")" -- "$(win "$load/photo.bmp")" || true

mkdir -p "$tmp/mpc"
gh release download --repo clsid2/mpc-hc --pattern 'MPC-HC.*.x64.zip' --dir "$tmp/mpc" --clobber \
  && 7z x -y -o"$tmp/mpc/app" "$tmp"/mpc/*.zip > /dev/null
ls "$tmp/mpc" 2>/dev/null
mpc=$(find "$tmp/mpc/app" -iname 'mpc-hc64.exe' 2>/dev/null | head -1)
mpc=${mpc:-missing}
warm "$mpc"
weigh mpchc rest media "$mpc" "$(dirname "$mpc")" || true

# --- studio class ----------------------------------------------------------
# Large editors as people install them. Their first start builds caches and asks
# questions, so each is started once, for long enough, before it counts.
mkdir -p "$APPDATA/inkscape"
cat > "$APPDATA/inkscape/preferences.xml" <<'XML'
<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<inkscape version="1" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape">
  <group id="options"><group id="boot" enabled="0" /></group>
</inkscape>
XML
for package in sublimetext4 krita inkscape; do
  choco install $package -y --no-progress > "$tmp/choco-$package.log" 2>&1 || tail -5 "$tmp/choco-$package.log"
done
large() { # <name> <exe> <folder it ships in> <document>
  [ -f "$2" ] && "$scale" weigh "$2" --settle 20 --settle-max 60 --sample 1 --max-file 9gb > /dev/null 2>&1
  weigh "$1" rest studio "$2" "$3" --settle-max 60 || true
  weigh "$1" work studio "$2" "$3" --settle-max 60 -- "$(win "$load/$4")" || true
}
large sublime "/c/Program Files/Sublime Text/sublime_text.exe" "/c/Program Files/Sublime Text" big.txt
large krita "/c/Program Files/Krita (x64)/bin/krita.exe" "/c/Program Files/Krita (x64)" photo.bmp
large inkscape "/c/Program Files/Inkscape/bin/inkscape.exe" "/c/Program Files/Inkscape" drawing.svg

# The versions that were weighed, for the table.
{
  for f in "$tmp"/npp/*.zip "$tmp"/jpegview/*.zip "$tmp"/mpc/*.zip; do [ -f "$f" ] && basename "$f"; done
  grep -ihE '^ ?(sumatrapdf.portable|sublimetext4|krita|inkscape) v' "$tmp"/choco-*.log 2>/dev/null | sort -u
  "$sevenzip/7z.exe" | head -2 | tail -1
} > "$root/guard-versions.txt" 2>/dev/null
cat "$root/guard-versions.txt"
exit 0
