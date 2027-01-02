// Moves and clicks the mouse for the tests: mouse.swift move x y [x y ...] | click x y | drag x y x y
import CoreGraphics
import Foundation

let args = CommandLine.arguments
let n = args.dropFirst(2).compactMap(Double.init)
let spots = stride(from: 0, to: n.count - 1, by: 2).map { CGPoint(x: n[$0], y: n[$0 + 1]) }
func post(_ type: CGEventType, _ at: CGPoint) {
    CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: at, mouseButton: .left)?.post(tap: .cghidEventTap)
}
func glide(to end: CGPoint, _ type: CGEventType) {
    let start = CGEvent(source: nil)!.location
    for i in 1...30 {
        let t = Double(i) / 30
        post(type, CGPoint(x: start.x + (end.x - start.x) * t, y: start.y + (end.y - start.y) * t))
        usleep(6000)
    }
}
switch args[1] {
case "click":
    glide(to: spots[0], .mouseMoved)
    post(.leftMouseDown, spots[0])
    usleep(60000)
    post(.leftMouseUp, spots[0])
case "drag":
    glide(to: spots[0], .mouseMoved)
    post(.leftMouseDown, spots[0])
    glide(to: spots[1], .leftMouseDragged)
default:
    spots.forEach { glide(to: $0, .mouseMoved) }
}
