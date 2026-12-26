@echo off
rem Compila a ponte de torrent (native\torrent) e a libtorrent pelo vcpkg, com a versao travada
rem em native\torrent\vcpkg.json. Uso: build-torrent-bridge.bat <pasta de trabalho>
rem Depois copie a DLL para vendor\hydra-torrent e atualize o provenance.json.
setlocal
if "%~1"=="" (echo uso: %~nx0 ^<pasta de trabalho^> & exit /b 2)
set "VS=C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools"
call "%VS%\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
set "PATH=%VS%\Common7\IDE\CommonExtensions\Microsoft\CMake\Ninja;%VS%\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin;%PATH%"
set "PONTE=%~dp0..\native\torrent"
"%VS%\VC\vcpkg\vcpkg.exe" install --x-manifest-root="%PONTE%" --overlay-triplets="%PONTE%\triplets" --triplet x64-windows-static-release --host-triplet x64-windows-static-release --x-install-root="%~1\inst" --x-buildtrees-root="%~1\bt" --x-packages-root="%~1\pk" --downloads-root="%~1\baixados" || exit /b 1
cmake -G Ninja -S "%PONTE%" -B "%~1\cons" -DCMAKE_BUILD_TYPE=Release -DVCPKG_MANIFEST_MODE=OFF -DVCPKG_INSTALLED_DIR="%~1\inst" -DVCPKG_TARGET_TRIPLET=x64-windows-static-release -DCMAKE_TOOLCHAIN_FILE="%VS%\VC\vcpkg\scripts\buildsystems\vcpkg.cmake" || exit /b 1
cmake --build "%~1\cons" || exit /b 1
echo %~1\cons\hydra_torrent_bridge.dll
