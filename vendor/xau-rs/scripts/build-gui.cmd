@echo off
REM build-gui.cmd — rebuild xau-gui even if a previous instance is running.
REM Windows locks the .exe file while it's running, so a naive `cargo build`
REM fails with "Access denied" (os error 5). This script kills the running
REM process first, then rebuilds.
REM
REM Usage (from xau-rs/ root):
REM     scripts\build-gui.cmd
REM
REM Or via just:
REM     just build-gui

REM Silently kill any running xau-gui.exe — don't error if it's not running.
taskkill /F /IM xau-gui.exe >nul 2>&1

REM Build in release mode. Forward exit code to caller.
cargo build --release -p xau-gui
exit /b %errorlevel%
