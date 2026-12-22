@echo off
chcp 65001 >nul
set GODOT="C:\Users\yarov\OneDrive\Рабочий стол\Godot_v4.3-stable_win64_console.exe"
set PATH=C:\Users\yarov\.rustup\toolchains\stable-x86_64-pc-windows-gnu\bin;C:\mingw64\bin;C:\Users\yarov\AppData\Local\Android\Sdk\ndk\android-ndk-r26d\toolchains\llvm\prebuilt\windows-x86_64\bin;%PATH%

echo [1/2] Building Rust Android ARM64 library...
pushd "%~dp0rust"
"C:\Users\yarov\.rustup\toolchains\stable-x86_64-pc-windows-gnu\bin\cargo.exe" build --release --target aarch64-linux-android
if errorlevel 1 (
  popd
  exit /b 1
)
popd

echo [2/2] Exporting PixelBoom.apk...
%GODOT% --headless --path "%~dp0godot" --export-debug "Android" "%~dp0PixelBoom.apk"
if errorlevel 1 exit /b 1

echo DONE: %~dp0PixelBoom.apk
