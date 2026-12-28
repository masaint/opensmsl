Unicode true
RequestExecutionLevel user
ManifestDPIAware true
SetCompressor /SOLID zlib
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"
!define ARP "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenSMSL"
!define DEST "$LOCALAPPDATA\Programs\OpenSMSL"
Name "OpenSMSL"
OutFile "..\dist\OpenSMSL-${VERSION}-Setup-x64.exe"
InstallDir "${DEST}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "OpenSMSL"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "OpenSMSL per-user setup"
VIAddVersionKey "LegalCopyright" "OpenSMSL contributors"
!define MUI_ICON "..\dist\OpenSMSL.ico"
!define MUI_UNICON "..\dist\OpenSMSL.ico"
!define MUI_WELCOMEPAGE_TITLE "Install OpenSMSL ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "Offline hardware EQ for the SMSL SU-1 DSP. This unofficial program can overwrite profiles or change output levels. Use at your own risk. Lower amplifier gain and back up your settings before editing.$\r$\n$\r$\nClose OpenSMSL before upgrading. Setup installs the app, CLI and docs for this account only. Setup never opens the DAC or changes firmware."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\OpenSMSL.exe"
!define MUI_FINISHPAGE_RUN_NOTCHECKED
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!macro CheckClosed
  !insertmacro CheckFile "OpenSMSL.exe"
  !insertmacro CheckFile "opensmsl-cli.exe"
!macroend
!macro CheckFile file
  IfFileExists "$INSTDIR\${file}" 0 +7
    ClearErrors
    FileOpen $1 "$INSTDIR\${file}" a
    IfErrors 0 +3
      MessageBox MB_ICONSTOP "Close the running OpenSMSL app or CLI and try again." /SD IDOK
      Abort
    FileClose $1
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "OpenSMSL requires 64-bit Windows." /SD IDOK
    Abort
  ${EndIf}
  SetShellVarContext current
  StrCpy $INSTDIR "${DEST}"
  IfFileExists "$INSTDIR\Uninstall.exe" checkbusy
  IfFileExists "$INSTDIR\*.*" 0 done
    MessageBox MB_ICONSTOP "The OpenSMSL destination already exists. Move unrelated files before installing." /SD IDOK
    Abort
  checkbusy:
    !insertmacro CheckClosed
  done:
FunctionEnd

Section "OpenSMSL, CLI and Start menu shortcut" Core
  SectionIn RO
  SetOutPath "$INSTDIR"
  SetOverwrite on
  !include "..\dist\payload.nsh"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  SetOutPath "$INSTDIR"
  CreateShortcut "$SMPROGRAMS\OpenSMSL.lnk" "$INSTDIR\OpenSMSL.exe" "" "$INSTDIR\OpenSMSL.ico"
  WriteRegStr HKCU "${ARP}" "DisplayName" "OpenSMSL"
  WriteRegStr HKCU "${ARP}" "Publisher" "OpenSMSL contributors"
  WriteRegStr HKCU "${ARP}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${ARP}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${ARP}" "DisplayIcon" "$INSTDIR\OpenSMSL.ico"
  WriteRegStr HKCU "${ARP}" "URLInfoAbout" "https://github.com/masaint/opensmsl"
  WriteRegStr HKCU "${ARP}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${ARP}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${ARP}" "NoModify" 1
  WriteRegDWORD HKCU "${ARP}" "NoRepair" 1
  WriteRegDWORD HKCU "${ARP}" "EstimatedSize" ${SIZEKB}
SectionEnd

Section "Desktop shortcut" Desktop
  IfFileExists "$DESKTOP\OpenSMSL.lnk" done
  ClearErrors
  CreateShortcut "$DESKTOP\OpenSMSL.lnk" "$INSTDIR\OpenSMSL.exe" "" "$INSTDIR\OpenSMSL.ico"
  IfErrors done
  WriteRegDWORD HKCU "${ARP}" "DesktopShortcut" 1
  done:
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
!insertmacro MUI_DESCRIPTION_TEXT ${Core} "Installs OpenSMSL in your local Programs folder. Your profile library and backups stay separate."
!insertmacro MUI_DESCRIPTION_TEXT ${Desktop} "Add a shortcut to your Windows desktop."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  SetShellVarContext current
  StrCmp $INSTDIR "${DEST}" +2
    Abort
  !insertmacro CheckClosed
  ReadRegDWORD $0 HKCU "${ARP}" "DesktopShortcut"
  StrCmp $0 "1" 0 +2
    Delete "$DESKTOP\OpenSMSL.lnk"
  Delete "$SMPROGRAMS\OpenSMSL.lnk"
  !include "..\dist\remove.nsh"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR\docs"
  RMDir "$INSTDIR\examples"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${ARP}"
SectionEnd
