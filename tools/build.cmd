@echo off
rem Builds Horizons: Big Skies: the game (the Horizon fork with engine\patches applied) into bin\, and the Skies mod
rem into skies\dist\skies. Keep the game closed while it copies.
rem   tools\build.cmd [ENGINE]     ENGINE: the fork checkout on its big-skies branch (default %USERPROFILE%\horizon-orbital)
rem Needs Rust and the Visual Studio build tools. HORIZON_ENV names a script that sets up the build environment
rem (default %USERPROFILE%\tropical-island\tools\env.cmd, used when it exists).
setlocal
set "HERE=%~dp0.."
set "ENGINE=%~1"
if "%ENGINE%"=="" set "ENGINE=%USERPROFILE%\horizon-orbital"
if not defined HORIZON_ENV set "HORIZON_ENV=%USERPROFILE%\tropical-island\tools\env.cmd"
if exist "%HORIZON_ENV%" call "%HORIZON_ENV%"
for /f %%B in ('git -C "%ENGINE%" branch --show-current') do if /i not "%%B"=="big-skies" echo Note: %ENGINE% is on %%B, not big-skies.
pushd "%ENGINE%" || exit /b 1
cargo build --release -p horizon-client --features mods -p cargo-horizon-mod || ( popd & exit /b 1 )
popd
if not exist "%HERE%\bin" mkdir "%HERE%\bin"
for %%F in (horizon-client.exe horizon-ctl.exe) do copy /y "%ENGINE%\target\release\%%F" "%HERE%\bin\" >nul || exit /b 1
copy /y "%ENGINE%\LICENSE" "%HERE%\bin\LICENSE-horizon.txt" >nul
copy /y "%ENGINE%\THIRD_PARTY_NOTICES.md" "%HERE%\bin\THIRD_PARTY_NOTICES-horizon.md" >nul
python "%HERE%\skies\tools\build.py" --cargo-horizon-mod "%ENGINE%\target\release\cargo-horizon-mod.exe" || exit /b 1
echo Built bin\ and skies\dist\skies.
