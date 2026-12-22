; the same dark pages as the other apps' installer (crates/foolmoon-core/kit/setup.nsi)
!include "${__FILEDIR__}\..\crates\foolmoon-core\kit\dark.nsh"
!define MUI_BGCOLOR ${DARK_GROUND}
!define MUI_TEXTCOLOR ${DARK_INK}
!define MUI_CUSTOMFUNCTION_GUIINIT DarkFrame
!insertmacro DARK_WINDOW ""

; The template gives its pages no function to run when they show, so theirs is set here.
!macroundef MUI_PAGE_DIRECTORY
!macro MUI_PAGE_DIRECTORY
  !define MUI_PAGE_CUSTOMFUNCTION_SHOW DarkPage
  !insertmacro MUI_PAGE_INIT
  !insertmacro MUI_PAGEDECLARATION_DIRECTORY
!macroend
!macroundef MUI_PAGE_INSTFILES
!macro MUI_PAGE_INSTFILES
  !define MUI_PAGE_CUSTOMFUNCTION_SHOW DarkPage
  !insertmacro MUI_PAGE_INIT
  !insertmacro MUI_PAGEDECLARATION_INSTFILES
!macroend
; the page about an earlier install ends by giving its first choice the focus
!undef NSD_SetFocus
!macro FOOLMOON_FOCUS HANDLE
  Call DarkPage
  SendMessage $HWNDPARENT 0x28 ${HANDLE} 1
!macroend
!define NSD_SetFocus "!insertmacro FOOLMOON_FOCUS"
!macro NSIS_HOOK_PREFINISHPAGE
  !define MUI_PAGE_CUSTOMFUNCTION_SHOW DarkPage
!macroend
!define MUI_INSTFILESPAGE_COLORS "F5EEEE 151110"
!define MUI_HEADERIMAGE_RIGHT

; Close a running FoolMoon before files are replaced or removed, so an update or uninstall never
; fails on a file that is in use. It is asked first (the Local\FoolMoon.quit event), so it can
; stop its engines and finish writing its files; if it still runs a few seconds later it is ended.
; Only FoolMoon itself, never its process tree: when it updates itself, this installer is one of
; its children and would end itself with it. Its engines are tied to it and close on their own.
!macro FOOLMOON_CLOSE
  System::Call 'kernel32::OpenEventW(i 2, i 0, w "Local\FoolMoon.quit") p .r0'
  IntPtrCmp $0 0 fm_close_force
  System::Call 'kernel32::SetEvent(p r0)'
  System::Call 'kernel32::CloseHandle(p r0)'
  Sleep 2500
  fm_close_force:
  nsExec::Exec 'taskkill /F /IM FoolMoon.exe'
  Sleep 400
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro FOOLMOON_CLOSE
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro FOOLMOON_CLOSE
!macroend
