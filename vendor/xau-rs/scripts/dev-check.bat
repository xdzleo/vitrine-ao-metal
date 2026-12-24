@echo off
REM Local dev gate: fmt-check + clippy + tests on the MSVC toolchain.
REM The default rustup toolchain on this box is GNU with no gcc, so
REM every cargo invocation is pinned to MSVC with its own target dir.
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul
set PATH=%USERPROFILE%\.cargo\bin;%PATH%
set RUST_MIN_STACK=134217728
set TC=+stable-x86_64-pc-windows-msvc
cd /d C:\xau-rs
if "%1"=="" goto all
cargo %TC% %*
exit /b %ERRORLEVEL%
:all
cargo %TC% fmt --all -- --check || exit /b 1
cargo %TC% clippy --workspace --all-targets || exit /b 1
cargo %TC% test --workspace --lib || exit /b 1
