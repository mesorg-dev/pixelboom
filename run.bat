@echo off
chcp 65001 >nul
set GODOT="C:\Users\yarov\OneDrive\Рабочий стол\Godot_v4.3-stable_win64.exe"
set PATH=C:\Users\yarov\.rustup\toolchains\stable-x86_64-pc-windows-gnu\bin;C:\mingw64\bin;%PATH%
if not exist "%~dp0rust\target\x86_64-pc-windows-gnu\debug\pixelboom.dll" (
  echo Building Rust extension...
  pushd "%~dp0rust"
  "C:\Users\yarov\.rustup\toolchains\stable-x86_64-pc-windows-gnu\bin\cargo.exe" build --target x86_64-pc-windows-gnu
  popd
)
start "" %GODOT% --path "%~dp0godot"
