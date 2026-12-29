@echo off
cd /d "%~dp0"
echo Medindo o FCE. A janela do programa abre e fecha sozinha. Aguarde...
fce-cli.exe medir medicao.txt
if exist medicao.txt start "" notepad.exe medicao.txt
pause
