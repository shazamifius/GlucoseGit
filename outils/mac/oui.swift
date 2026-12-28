// **Répond oui à la question que Glucose pose par le système**, d'un vrai clic : `swift oui.swift <processus>`. Sa fenêtre se trouve
// par son processus ; le bouton de droite, celui d'un oui, est à mi-hauteur de la dernière rangée. Un code d'échec : pas de question.
import CoreGraphics
import Foundation
let processus = Int(CommandLine.arguments[1])!
let toutes = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
let siennes = toutes.filter { $0[kCGWindowOwnerPID as String] as? Int == processus }
  .compactMap { CGRect(dictionaryRepresentation: $0[kCGWindowBounds as String] as! CFDictionary) }.filter { $0.width > 200 && $0.height > 150 }
guard let f = siennes.first else { print("aucune question à l'écran"); exit(1) }
let p = CGPoint(x: f.minX + f.width * 0.73, y: f.maxY - 29)
print("la question est en \(f), le clic en \(p)")
for sorte in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
  let e = CGEvent(mouseEventSource: CGEventSource(stateID: .hidSystemState), mouseType: sorte, mouseCursorPosition: p, mouseButton: .left)!
  if sorte != .mouseMoved { e.setIntegerValueField(.mouseEventClickState, value: 1) }
  e.post(tap: .cghidEventTap); usleep(200000)
}
