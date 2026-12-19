@echo off
rem Builds dist\Triki Pad\Triki Pad.exe. Run start.bat once first: it prepares .venv.
cd /d "%~dp0.."
if not exist .venv\Scripts\python.exe (
  echo Run start.bat once first, it prepares the .venv folder.
  pause
  exit /b 1
)
.venv\Scripts\python.exe -m pip install --disable-pip-version-check -q pyinstaller
if errorlevel 1 goto failed
.venv\Scripts\python.exe -m PyInstaller --noconfirm --clean --distpath dist --workpath build packaging\triki-pad.spec
if errorlevel 1 goto failed
echo.
echo Done: dist\Triki Pad\Triki Pad.exe
exit /b 0

:failed
echo.
echo Build failed. The reason is in the text above.
pause
exit /b 1
