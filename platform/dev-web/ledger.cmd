@echo off
rem Everfall dev ledger: http://127.0.0.1:8091/ (pass --port N to change it).
cd /d "%~dp0..\.."
bun platform/dev-web/serve.ts %*