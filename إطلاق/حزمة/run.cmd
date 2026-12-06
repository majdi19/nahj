@echo off
chcp 65001 >nul
setlocal
if "%~1"=="" (
  echo usage: run file.nahj
  exit /b 2
)
set "HERE=%~dp0"
set "SRC=%~f1"
set "OUT=%~dpn1.exe"
rem compile and run from the file's folder, so imports and data files next to it are found
pushd "%~dp1" || exit /b 1
"%HERE%nahj.exe" "%SRC%" "%OUT%" || (popd & exit /b 1)
"%OUT%"
set "RC=%ERRORLEVEL%"
popd
exit /b %RC%
