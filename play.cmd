@echo off
rem Horizons: Big Skies. The Horizon Skies weather mod, Horizon Ranges big terrain with smooth far terrain, and the
rem Aurora shader, started from one place. Defaults are in settings.txt; words here override them for this start:
rem   play.cmd [WORLD] [ranges, continents or vanilla] [aurora or noaurora] [seed N]
rem A missing world is made with the chosen terrain (a random seed unless given). Keep the game closed while
rem this sets up its home, %APPDATA%\horizon-skies, the first time.
setlocal
set "HERE=%~dp0"
set "BIN=%HERE%bin"
set "HORIZON_HOME=%APPDATA%\horizon-skies"
if defined COLLECTION_HOME set "HORIZON_HOME=%COLLECTION_HOME%"
rem No trailing backslash: "C:\h\" would end the quoted argument with \" when passed on.
for %%H in ("%HORIZON_HOME%\.") do set "HORIZON_HOME=%%~fH"
set "cfg_world=Ranges"
set "cfg_terrain=ranges"
set "cfg_aurora=on"
set "cfg_seed="
rem key=value lines; spaces around the = and indented # comments are allowed.
if exist "%HERE%settings.txt" (
  for /f "usebackq eol=# tokens=1,* delims== " %%A in ("%HERE%settings.txt") do set "cfg_%%A=%%B"
)
rem Trailing spaces, which `for /f` keeps on a value.
for %%V in (%cfg_terrain%) do set "cfg_terrain=%%V"
for %%V in (%cfg_aurora%) do set "cfg_aurora=%%V"
for %%V in (%cfg_seed%) do set "cfg_seed=%%V"

:args
if "%~1"=="" goto ready
if /i "%~1"=="ranges"   ( set "cfg_terrain=ranges" & shift & goto args )
if /i "%~1"=="continents" ( set "cfg_terrain=continents" & shift & goto args )
if /i "%~1"=="vanilla"  ( set "cfg_terrain=vanilla" & shift & goto args )
if /i "%~1"=="aurora"   ( set "cfg_aurora=on" & shift & goto args )
if /i "%~1"=="noaurora" ( set "cfg_aurora=off" & shift & goto args )
if /i "%~1"=="seed"     ( set "cfg_seed=%~2" & shift & shift & goto args )
set "cfg_world=%~1"
shift
goto args

:ready
if /i not "%cfg_terrain%"=="ranges" if /i not "%cfg_terrain%"=="continents" if /i not "%cfg_terrain%"=="vanilla" (
  echo settings.txt: terrain must be ranges, continents or vanilla, not "%cfg_terrain%".
  goto fail
)
if /i not "%cfg_aurora%"=="on" if /i not "%cfg_aurora%"=="off" (
  echo settings.txt: aurora must be on or off, not "%cfg_aurora%".
  goto fail
)
if not exist "%BIN%\horizon-client.exe" ( echo The game is not built yet: run tools\build.cmd. & goto fail )
rem `where python` also finds the Microsoft Store's stand-in, which is not Python.
python -c "import sys" >nul 2>nul || ( echo Python 3 is needed: https://www.python.org/downloads/ ^(tick "Add to PATH"^). & goto fail )
rem The newest resources the Horizon launcher finished preparing, chosen the same way for the world maker.
if not defined HORIZON_RESOURCES for /f "delims=" %%R in ('python "%HERE%ranges\make_world.py" --print-resources 2^>nul') do set "HORIZON_RESOURCES=%%R"
if not defined HORIZON_RESOURCES (
  echo No prepared 26.3 resources found. Open the Horizon launcher once, or set HORIZON_RESOURCES.
  goto fail
)
for %%R in ("%HORIZON_RESOURCES%\.") do set "HORIZON_RESOURCES=%%~fR"
python "%HERE%tools\setup_home.py" "%HORIZON_HOME%" || goto fail

rem A world is made once the game or make_world.py has written its level or generator settings.
set "WORLD_DIR=%HORIZON_HOME%\saves\%cfg_world%"
set "MADE="
if exist "%WORLD_DIR%\level.dat" set "MADE=1"
if exist "%WORLD_DIR%\data\minecraft\world_gen_settings.dat" set "MADE=1"
set "SEEDARG="
if defined MADE goto launch
if not defined cfg_seed for /f %%S in ('python -c "import random; print(random.getrandbits(63) - (1 << 62))"') do set "cfg_seed=%%S"
python -c "import sys; assert -2**63 <= int(sys.argv[1]) < 2**63" "%cfg_seed%" >nul 2>nul || ( echo The seed must be a whole number, not "%cfg_seed%". & goto fail )
echo Making a new %cfg_terrain% world "%cfg_world%" (seed %cfg_seed%).
if /i not "%cfg_terrain%"=="vanilla" (
  python "%HERE%ranges\make_world.py" --preset %cfg_terrain% --world "%cfg_world%" --home "%HORIZON_HOME%" --resources "%HORIZON_RESOURCES%" --seed %cfg_seed% || goto fail
) else (
  rem The game makes a command-line world with seed 0 unless told otherwise.
  set "SEEDARG=--seed %cfg_seed%"
)

:launch
set "HORIZON_SHADER_PACK="
if /i "%cfg_aurora%"=="on" set "HORIZON_SHADER_PACK=%HERE%aurora"
echo World "%cfg_world%", Aurora %cfg_aurora%
cd /d "%HORIZON_HOME%"
"%BIN%\horizon-ctl.exe" launch --world "%cfg_world%" --creative --wait --game "%BIN%\horizon-client.exe" --resources "%HORIZON_RESOURCES%" %SEEDARG% %HORIZON_EXTRA%
if errorlevel 1 goto fail
exit /b 0

:fail
pause
exit /b 1
