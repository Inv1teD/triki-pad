@echo off
cd /d "%~dp0"
rem .venv\ready is a copy of requirements.txt, so a new library triggers setup again
fc .venv\ready requirements.txt >nul 2>nul && goto run

set PY=py -3
where py >nul 2>nul || set PY=python
%PY% --version
if errorlevel 1 goto nopython

echo First start: preparing the program, please wait...
%PY% -m venv .venv
if errorlevel 1 goto failed
.venv\Scripts\python.exe -m pip install --disable-pip-version-check -r requirements.txt
if errorlevel 1 goto failed
copy /y requirements.txt .venv\ready >nul

:run
start "" .venv\Scripts\pythonw.exe src\app.py
exit /b 0

:nopython
echo.
echo Python is not installed. Get it from https://www.python.org/downloads/ and run this file again.
pause
exit /b 1

:failed
echo.
echo Setup failed. The reason is in the text above.
pause
exit /b 1
