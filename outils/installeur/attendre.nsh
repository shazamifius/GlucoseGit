; Attendre que plus personne ne tienne un fichier (fiche 48), inclus par glucose.nsi.
;
; Un Glucose encore ouvert tient son glucose.exe : l'updater de Tauri lance l'installeur puis
; quitte sans dire son numéro, celui de Glucose Rust fait de même, et quelqu'un peut installer à
; la main Glucose ouvert. On demande au Gestionnaire de redémarrage de Windows si quelqu'un tient
; ces fichiers, jusqu'à ce qu'il réponde non ; rien n'est fermé de force : un Glucose ouvert à la
; main peut porter du travail. (L'installeur de Tauri, lui, les tue : tauri-bundler,
; nsis/utils.nsh, CheckIfAppIsRunning.)
;
; C'est le fichier libre qu'on attend, jamais la fin de celui qui le tient : l'explorateur, qui
; en lit l'icône un instant, ne finit pas, et l'installation l'attendait sans fin.
;
; Et jamais au-delà de ${DELAI} secondes : un antivirus peut le tenir longtemps. $R1 dit alors qui le
; tient encore, et rien n'a été touché ; vide, le fichier est libre.
;
; Sans Gestionnaire de redémarrage, rien n'est attendu : un fichier encore tenu se dit alors par
; la question habituelle de NSIS, « Réessayer ».
;
; Utilise $0 à $9, $R0 et $R1.

!include LogicLib.nsh
!include Win\RestartManager.nsh

; Ce que Windows lui-même laisse à une application pour se fermer (RmShutdown).
!define DELAI 30

!macro AttendreCeuxQuiTiennent premier second
  System::Call 'kernel32::GetTickCount() i .r6'
  StrCpy $7 0
  ${Do}
    StrCpy $R1 ""
    ; Une session neuve à chaque regard : dans la même, un programme fini reste dans la liste.
    !insertmacro RestartManager_StartSession $R0
    ${If} $R0 == ""
      ${ExitDo}
    ${EndIf}
    !insertmacro RestartManager_RegisterFile $R0 "${premier}"
    !insertmacro RestartManager_RegisterFile $R0 "${second}"
    ; Un appel sans tableau : ERROR_MORE_DATA (234) et le nombre, tant que quelqu'un en tient un.
    System::Call 'RSTRTMGR::RmGetList(i R0, *i .r1, *i 0 r2, p 0, *i .r3) i .r0'
    ${If} $0 = 234
      !insertmacro NommerCeuxQuiTiennent
    ${EndIf}
    !insertmacro RestartManager_EndSession $R0
    ${If} $R1 == ""
      ${ExitDo}
    ${EndIf}
    ${If} $7 = 0
      DetailPrint "Glucose est encore ouvert : l'installation reprend dès qu'il est fermé."
      StrCpy $7 1
    ${EndIf}
    System::Call 'kernel32::GetTickCount() i .r8'
    IntOp $8 $8 - $6
    ${If} $8 > ${DELAI}000
      ${ExitDo}
    ${EndIf}
    Sleep 200
  ${Loop}
!macroend

; Les noms de ceux qui tiennent le fichier, dans $R1 ; $1 en dit le nombre.
!macro NommerCeuxQuiTiennent
  StrCpy $R1 "un autre programme"
  ; RM_PROCESS_INFO : RM_UNIQUE_PROCESS (12 octets), le nom de l'application (256 caractères),
  ; celui du service (64), quatre entiers : 668 octets.
  IntOp $4 $1 * 668
  System::Alloc $4
  Pop $5
  System::Call 'RSTRTMGR::RmGetList(i R0, *i .r1, *i r1 r2, p r5, *i .r3) i .r0'
  ${If} $0 = 0
  ${AndIf} $2 > 0
    StrCpy $R1 ""
    StrCpy $8 0
    ${DoWhile} $8 < $2
      IntOp $9 $8 * 668
      IntPtrOp $9 $5 + $9
      IntPtrOp $9 $9 + 12
      System::Call '*$9(&w256 .r3)'
      ${If} $R1 != ""
        StrCpy $R1 "$R1, "
      ${EndIf}
      StrCpy $R1 "$R1$3"
      IntOp $8 $8 + 1
    ${Loop}
  ${EndIf}
  System::Free $5
!macroend
