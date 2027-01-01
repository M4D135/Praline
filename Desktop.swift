import AppKit

// The Finder reports the icon centre in global coordinates measured from the top left.
func shelves(_ points: [CGPoint], icon: CGFloat, top: CGFloat) -> [CGRect] {
    let edge = icon + max(20, icon * 0.37)
    var groups: [CGRect] = []
    for p in points.sorted(by: { $0.x < $1.x }) {
        let r = CGRect(x: p.x - edge / 2, y: top - p.y - edge / 2, width: edge, height: edge)
        if let n = groups.lastIndex(where: { abs($0.midY - r.midY) < 6 && r.minX - $0.maxX < icon * 0.68 }) {
            groups[n] = groups[n].union(r)
        } else {
            groups.append(r)
        }
    }
    return groups
}

private final class Glass: NSView {
    override func draw(_ dirty: NSRect) {
        let frame = bounds.insetBy(dx: 1, dy: 1)
        let path = NSBezierPath(roundedRect: frame, xRadius: 13, yRadius: 13)
        NSGradient(
            starting: NSColor.white.withAlphaComponent(0.13),
            ending: NSColor.black.withAlphaComponent(0.1))?.draw(in: path, angle: -90)
        NSColor.white.withAlphaComponent(0.38).setStroke()
        path.lineWidth = 1
        path.stroke()
    }
}

final class Desktop {
    private var panes: [NSWindow] = []
    private(set) var rects: [CGRect] = []
    private var reading = false
    private var positions: [CGPoint] = []
    var enabled = UserDefaults.standard.object(forKey: "Bureau") as? Bool ?? true {
        didSet {
            UserDefaults.standard.set(enabled, forKey: "Bureau")
            if !enabled {
                positions = []
                redraw([])
            }
        }
    }

    private func redraw(_ next: [CGRect]) {
        guard rects != next else { return }
        rects = next
        while panes.count > next.count { panes.removeLast().orderOut(nil) }
        for (i, r) in next.enumerated() {
            if i == panes.count {
                let w = NSPanel(
                    contentRect: r, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
                w.isOpaque = false
                w.backgroundColor = .clear
                w.hidesOnDeactivate = false
                w.hasShadow = true
                w.level = NSWindow.Level(rawValue: Int(CGWindowLevelForKey(.desktopIconWindow)) - 1)
                w.ignoresMouseEvents = true
                w.collectionBehavior = [.canJoinAllSpaces, .stationary, .ignoresCycle]
                w.contentView = Glass(frame: NSRect(origin: .zero, size: r.size))
                w.orderFrontRegardless()
                panes.append(w)
            } else {
                panes[i].setFrame(r, display: true)
            }
        }
    }

    func read(_ changed: @escaping (CGRect?, Bool) -> Void) {
        guard enabled, !reading else { return }
        reading = true
        DispatchQueue.global(qos: .utility).async {
            let proc = Process()
            proc.executableURL = URL(fileURLWithPath: "/usr/bin/osascript")
            proc.arguments = ["-e", "tell application \"Finder\" to get desktop position of every item of desktop"]
            let pipe = Pipe()
            proc.standardOutput = pipe
            proc.standardError = FileHandle.nullDevice
            var data: Data?
            do {
                try proc.run()
                data = pipe.fileHandleForReading.readDataToEndOfFile()
                proc.waitUntilExit()
                if proc.terminationStatus != 0 { data = nil }
            } catch { data = nil }
            let answer = data.flatMap { String(data: $0, encoding: .utf8) }
            DispatchQueue.main.async {
                self.reading = false
                guard self.enabled else { return }
                guard let answer else {
                    self.enabled = false
                    changed(nil, false)
                    return
                }
                let values = answer.split(separator: ",").compactMap {
                    Int($0.trimmingCharacters(in: .whitespacesAndNewlines))
                }
                let top = NSScreen.screens.first?.frame.maxY ?? 0
                let current = stride(from: 1, to: values.count, by: 2).map {
                    CGPoint(x: values[$0 - 1], y: values[$0])
                }.filter { p in NSScreen.screens.contains { $0.frame.contains(CGPoint(x: p.x, y: top - p.y)) } }
                let settings = UserDefaults(suiteName: "com.apple.finder")?.dictionary(forKey: "DesktopViewSettings")
                let options = settings?["IconViewSettings"] as? [String: Any]
                let size = (options?["iconSize"] as? NSNumber)?.doubleValue ?? 64
                let newPoint = self.positions.isEmpty ? nil : current.first { !self.positions.contains($0) }
                self.positions = current
                self.redraw(shelves(current, icon: size, top: top))
                let target = newPoint.flatMap { point in
                    self.rects.first { $0.contains(CGPoint(x: point.x, y: top - point.y)) }
                }
                changed(target, true)
            }
        }
    }
}
