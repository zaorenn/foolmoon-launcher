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
