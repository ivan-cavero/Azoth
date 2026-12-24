@echo off
title New World Capture
set "EXE=%~dp0target\release\everfall-capture.exe"
if not exist "%EXE%" set "EXE=%~dp0target\debug\everfall-capture.exe"
if not exist "%EXE%" (
  echo Build first: cargo build --release --manifest-path "%~dp0Cargo.toml"
  pause
  exit /b 1
)
"%EXE%" start %*
