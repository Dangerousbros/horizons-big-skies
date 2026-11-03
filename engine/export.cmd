@echo off
rem Rewrites engine\patches from the fork's big-skies branch, so this repo shows every engine change.
rem   engine\export.cmd [ENGINE]   default %USERPROFILE%\horizon-orbital
setlocal
set "ENGINE=%~1"
if "%ENGINE%"=="" set "ENGINE=%USERPROFILE%\horizon-orbital"
set /p BASE=<"%~dp0BASE.txt"
del /q "%~dp0patches\*.patch" 2>nul
git -C "%ENGINE%" format-patch -q --no-signature %BASE%..big-skies -o "%~dp0patches" || exit /b 1
dir /b "%~dp0patches"
