#!/usr/bin/env bash
set -u
scale=$PWD/skills/onemeg/scale/target/release/onemeg.exe
out=$PWD/probe; mkdir -p "$out"
tmp=$RUNNER_TEMP/studio; mkdir -p "$tmp"
node scripts/make-load.mjs "$tmp/load"
node -e '
const fs=require("fs");const d=process.argv[1];
const sec=600,rate=44100,n=sec*rate*4;const h=Buffer.alloc(44);h.write("RIFF",0);h.writeUInt32LE(36+n,4);h.write("WAVEfmt ",8);h.writeUInt32LE(16,16);h.writeUInt16LE(1,20);h.writeUInt16LE(2,22);h.writeUInt32LE(rate,24);h.writeUInt32LE(rate*4,28);h.writeUInt16LE(4,32);h.writeUInt16LE(16,34);h.write("data",36);h.writeUInt32LE(n,40);
const b=Buffer.alloc(n);for(let i=0;i<n/4;i++){const v=Math.round(9000*Math.sin(i*0.05+Math.sin(i*0.0004)*8));b.writeInt16LE(v,i*4);b.writeInt16LE(-v,i*4+2);}
fs.writeFileSync(d+"/sound.wav",Buffer.concat([h,b]));
let s="<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 4000 4000\">";let x=7;const r=()=>(x=(x*48271)%2147483647)%4000;
for(let i=0;i<5000;i++)s+=`<path d="M${r()} ${r()}C${r()} ${r()} ${r()} ${r()} ${r()} ${r()}" fill="none" stroke="#${(r()*4095%4096|0).toString(16).padStart(3,"0")}" stroke-width="3"/>`;
fs.writeFileSync(d+"/drawing.svg",s+"</svg>");' "$tmp/load"
win() { cygpath -w "$1"; }
for p in audacity inkscape; do
  timeout 600 choco install $p -y --no-progress > "$tmp/$p.log" 2>&1; echo "choco $p: $?"; grep -iE "^ ?$p v" "$tmp/$p.log" | head -1
done
find_exe() { find "/c/Program Files" "/c/Program Files (x86)" "$LOCALAPPDATA" -maxdepth 5 -iname "$1" 2>/dev/null | head -1; }
w() { # name kind exe ship args...
  local name=$1 kind=$2 exe=$3 ship=$4; shift 4
  [ -f "$exe" ] || { echo "$name missing"; return; }
  timeout 400 "$scale" weigh "$exe" --ship "$ship" --class media --max-startup 60000 --settle 8 --settle-max 60 --json -- "$@" > "$out/$name-$kind.json" 2> "$out/$name-$kind.err"
  echo "exit $? $name $kind"; cat "$out/$name-$kind.err"
  node -e 'try{const j=JSON.parse(require("fs").readFileSync(process.argv[1]));const m=j.measured,b=x=>x==null?"-":(x/1048576).toFixed(1);console.log(`READ ${process.argv[2]} file ${b(m.fileBytes)} rest ${b(m.privateBytes)} peak ${b(m.peakPrivateBytes)} startup ${m.startupMs} freeze ${m.freezeMs} cpu ${m.idleCpuPercent} proc ${m.processes} ${JSON.stringify(j.notes)}`)}catch(e){console.log("no json")}' "$out/$name-$kind.json" "$name-$kind"
  # what was on screen
  "$exe" "$@" & sleep 25
  powershell -NoProfile -Command "Add-Type -A System.Windows.Forms,System.Drawing;\$s=[Windows.Forms.Screen]::PrimaryScreen.Bounds;\$b=New-Object Drawing.Bitmap \$s.Width,\$s.Height;[Drawing.Graphics]::FromImage(\$b).CopyFromScreen(0,0,0,0,\$b.Size);\$b.Save('$(win "$out/$name-$kind.png")')"
  taskkill //F //T //IM "$(basename "$exe")" > /dev/null 2>&1; sleep 2
}
run() { # name exe-pattern doc
  local exe; exe=$(find_exe "$2"); echo "== $1: $exe"
  [ -n "$exe" ] || return
  local ship; ship=$(dirname "$exe"); [ "$(basename "$ship")" = bin ] && ship=$(dirname "$ship")
  w "$1" rest "$exe" "$ship"
  w "$1" rest2 "$exe" "$ship"
  w "$1" work "$exe" "$ship" "$(win "$tmp/load/$3")"
}
mkdir -p "$APPDATA/audacity" "$APPDATA/inkscape"
printf 'NewPrefsInitialized=1\n[GUI]\nShowSplashScreen=0\n[Update]\nUpdateNoticeShown=1\nDefaultUpdatesChecking=0\n' > "$APPDATA/audacity/audacity.cfg"
cat > "$APPDATA/inkscape/preferences.xml" <<'X'
<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<inkscape version="1" xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape">
  <group id="options"><group id="boot" enabled="0" /></group>
</inkscape>
X
run audacity Audacity.exe sound.wav
run inkscape inkscape.exe drawing.svg
exit 0
