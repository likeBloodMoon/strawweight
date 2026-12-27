@echo off
rem Builds and tests everything on Windows, weighs the example app, and writes
rem what happened to windows-test-log.txt in the repository folder.
rem The example app's window opens for about half a minute while it is weighed.
setlocal
cd /d "%~dp0.."
set "LOG=%CD%\windows-test-log.txt"
set "SCALE=skills\onemeg\scale\target\release\onemeg.exe"
set "JOT=skills\onemeg\example-app\target\release\jot.exe"
set NO_COLOR=1

echo strawweight Windows check > "%LOG%"
ver >> "%LOG%"

call :step "Rust toolchain" cargo --version
if errorlevel 1 (
  echo Rust was not found. Install it from https://rustup.rs and run this again. >> "%LOG%"
  echo Rust was not found. See %LOG%
  goto :done
)
call :step "Scale: tests" cargo test --manifest-path skills\onemeg\scale\Cargo.toml
call :step "Scale: release build" cargo build --release --manifest-path skills\onemeg\scale\Cargo.toml
call :step "Jot: release build" cargo build --release --manifest-path skills\onemeg\example-app\Cargo.toml
call :step "The scale weighs its own file" %SCALE% weigh %SCALE% --file-only
rem Jot is weighed from its own folder, where onemeg.json names its class and its task,
rem and on a scratch file, so the task never touches real notes.
pushd skills\onemeg\example-app
call :step "The scale weighs Jot, at rest and at work" ..\scale\target\release\onemeg.exe weigh target\release\jot.exe -- "%TEMP%\jot-scratch.txt"
call :step "The scale weighs Jot again, as JSON" ..\scale\target\release\onemeg.exe weigh target\release\jot.exe --json -- "%TEMP%\jot-scratch.txt"
popd

rem The viewer example: built, then weighed while it reads a 256 MB log.
call :step "The viewer example's own tests" cargo test --manifest-path skills\onemeg\example-viewer\Cargo.toml
call :step "Build the viewer example" cargo build --release --manifest-path skills\onemeg\example-viewer\Cargo.toml
rem The log goes in the viewer's own build folder and is named by a relative path, so the
rem task's command line holds no folder name that could have a space in it.
call :step "Write a 256 MB log to weigh it with" node scripts\make-big-log.mjs skills\onemeg\example-viewer\target\strawweight-big.log 256
pushd skills\onemeg\example-viewer
call :step "The scale weighs the viewer at work" ..\scale\target\release\onemeg.exe weigh target\release\scroll.exe --task "powershell -NoProfile -ExecutionPolicy Bypass -File task.ps1 -File target\strawweight-big.log"
popd
del skills\onemeg\example-viewer\target\strawweight-big.log >nul 2>&1
call :step "For comparison: Notepad" %SCALE% weigh %SystemRoot%\System32\notepad.exe --max-memory 1gb --max-cpu 100

where node >nul 2>&1
if errorlevel 1 (
  echo ===== Node was not found, onebar steps skipped >> "%LOG%"
  goto :done
)
call :step "Node version" node --version
call :step "onebar: tests" cmd /c npm test
call :step "onebar weighs the example site" node skills\onebar\scripts\weigh.mjs skills\onebar\example-site
call :step "onebar opens the example site in a browser" node skills\onebar\scripts\weigh.mjs skills\onebar\example-site --browser

:done
echo ===== ALL STEPS FINISHED >> "%LOG%"
echo.
echo Finished. The results are in %LOG%
timeout /t 5 >nul
goto :eof

:step
echo ===== %~1 >> "%LOG%"
echo %~1 ...
%2 %3 %4 %5 %6 %7 %8 %9 >> "%LOG%" 2>&1
echo [exit code %errorlevel%] >> "%LOG%"
exit /b %errorlevel%
