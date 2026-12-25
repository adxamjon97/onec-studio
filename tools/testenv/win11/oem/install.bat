@echo off
setlocal EnableDelayedExpansion
rem Последний шаг установки Windows: тихая установка 1С и тест 1C_Studio. Журнал — \\host.lan\Data\results.
set SHARE=\\host.lan\Data
mkdir %SHARE%\results 2>nul
for /d %%D in (%SHARE%\1c\*) do (
  if exist "%%D\vc_redist.x64.exe" "%%D\vc_redist.x64.exe" /install /quiet /norestart
  for %%M in ("%%D\1CEnterprise 8 (x86-64).msi") do if exist %%M (
    msiexec /i %%M /qn /l*v "%SHARE%\results\1c-install-%%~nxD.log" TRANSFORMS=adminstallrelogon.mst;1049.mst ^
      DESIGNERALLCLIENTS=1 THICKCLIENT=1 THINCLIENTFILE=1 THINCLIENT=1 WEBSERVEREXT=0 SERVER=0 ^
      CONFREPOSSERVER=0 CONVERTER77=0 SERVERCLIENT=0 LANGUAGES=RU
    echo %%~nxD exit=!ERRORLEVEL! >> %SHARE%\results\1c-install.txt
  )
)
powershell -NoProfile -ExecutionPolicy Bypass -File "%SHARE%\win-test.ps1"
