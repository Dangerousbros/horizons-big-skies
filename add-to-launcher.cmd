@echo off
rem Adds Horizons: Big Skies to the Horizon launcher as an instance of its own, "Big Skies": pick it in the
rem launcher's sidebar and press Play. settings.txt still says what's on, as for play.cmd.
rem   add-to-launcher.cmd [--launcher PATH\horizon-launcher.exe] [--name NAME]
rem It imports bin\launcher\horizon-client.exe, the small program built here by tools\build.cmd that starts the game
rem in bin\, and tells the launcher you trust it (nothing signed it): that is your call, so run this yourself.
rem tools\add_to_launcher.py says the rest.
setlocal
python -c "import sys" >nul 2>nul || ( echo Python 3 is needed: https://www.python.org/downloads/ ^(tick "Add to PATH"^). & goto fail )
python "%~dp0tools\add_to_launcher.py" %* || goto fail
echo %cmdcmdline% | find /i "/c" >nul && pause
exit /b 0

:fail
pause
exit /b 1
