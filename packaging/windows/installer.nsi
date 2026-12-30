; Downloader Windows installer (NSIS, per-user, no elevation required)
; Build:
;   makensis /DVERSION=0.1.11 /DARCH=x86_64 /DDIST=dist /DOUTFILE="$PWD/Downloader-Setup-0.1.11-x86_64.exe" packaging/windows/installer.nsi

Unicode true

!include "MUI2.nsh"
!include "FileFunc.nsh"

!ifndef VERSION
  !define VERSION "0.1.11"
!endif
!ifndef ARCH
  !define ARCH "x86_64"
!endif
!ifndef DIST
  !define DIST "dist"
!endif
!ifndef OUTFILE
  !define OUTFILE "Downloader-Setup-${VERSION}-${ARCH}.exe"
!endif

!define APPNAME "Downloader"
!define REGKEY "Software\Downloader"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Downloader"

Name "${APPNAME} ${VERSION}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\Downloader"
InstallDirRegKey HKCU "${REGKEY}" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "${APPNAME} ${VERSION} (${ARCH})"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

LangString DESC_MAIN ${LANG_ENGLISH} "Downloader application, browser extensions and documentation."
LangString DESC_DESKTOP ${LANG_ENGLISH} "Create a shortcut on the desktop."
LangString DESC_LAUNCH ${LANG_ENGLISH} "Launch Downloader when installation finishes."

Section "${APPNAME} (required)" SEC_MAIN
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "/oname=Downloader.exe" "${DIST}/Downloader.exe"
  File "${DIST}/icon.ico"
  File "${DIST}/README.md"

  SetOutPath "$INSTDIR\extensions\chromium"
  File /r "${DIST}/chrome-extension/*.*"
  SetOutPath "$INSTDIR\extensions\firefox"
  File /r "${DIST}/firefox-extension/*.*"

  WriteRegStr HKCU "${REGKEY}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayName" "${APPNAME} ${VERSION} (${ARCH})"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTKEY}" "Publisher" "SilenCN"
  WriteRegStr HKCU "${UNINSTKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayIcon" '"$INSTDIR\icon.ico"'
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoRepair" 1

  CreateShortcut "$SMPROGRAMS\${APPNAME}\${APPNAME}.lnk" "$INSTDIR\Downloader.exe" "" "$INSTDIR\icon.ico"
  CreateShortcut "$SMPROGRAMS\${APPNAME}\Uninstall ${APPNAME}.lnk" "$INSTDIR\Uninstall.exe" "" "$INSTDIR\icon.ico"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
SectionEnd

Section "Desktop shortcut" SEC_DESKTOP
  CreateShortcut "$DESKTOP\${APPNAME}.lnk" "$INSTDIR\Downloader.exe" "" "$INSTDIR\icon.ico"
SectionEnd

Section "Launch ${APPNAME}" SEC_LAUNCH
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SEC_MAIN} $(DESC_MAIN)
  !insertmacro MUI_DESCRIPTION_TEXT ${SEC_DESKTOP} $(DESC_DESKTOP)
  !insertmacro MUI_DESCRIPTION_TEXT ${SEC_LAUNCH} $(DESC_LAUNCH)
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Function .onInstSuccess
  SectionGetFlags ${SEC_LAUNCH} $0
  IntOp $0 $0 & ${SF_SELECTED}
  IntCmp $0 ${SF_SELECTED} launch_app done done
launch_app:
  Exec '"$INSTDIR\Downloader.exe"'
done:
FunctionEnd

Section "Uninstall"
  Delete "$DESKTOP\${APPNAME}.lnk"
  Delete "$SMPROGRAMS\${APPNAME}\*.lnk"
  RMDir "$SMPROGRAMS\${APPNAME}"

  DeleteRegKey HKCU "${UNINSTKEY}"
  DeleteRegKey HKCU "${REGKEY}"

  Delete "$INSTDIR\Uninstall.exe"
  RMDir /r "$INSTDIR\extensions"
  Delete "$INSTDIR\Downloader.exe"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\README.md"
  RMDir "$INSTDIR"
SectionEnd
