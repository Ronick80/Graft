@echo off
setlocal
node "%~dp0scripts\build-exe.mjs" %*
exit /b %ERRORLEVEL%
