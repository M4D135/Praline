import AppKit
import ApplicationServices

// AX reports coordinates from the top left of the primary screen.
struct InteriorEdge {
    let role: String
    let frame: CGRect
    let clip: CGRect

    func surface(top: CGFloat, area: CGRect, height: CGFloat) -> CGRect? {
        let r = frame.intersection(clip)
        guard !r.isNull, frame.minY >= clip.minY, r.width > 84, r.height >= 20 else { return nil }
        switch role {
        case "AXTextArea", "AXTextField", "AXSearchField", "AXComboBox", "AXButton", "AXImage",
            "AXTable", "AXOutline", "AXTabGroup", "AXScrollArea", "AXToolbar", "AXList", "AXSplitGroup":
            break
        case "AXGroup":
            // Exclude small wrappers and containers that fill the entire document.
            guard r.width > 135, r.height >= 47, r.height < area.height * 0.4,
                r.width < area.width * 0.88
            else { return nil }
        default: return nil
        }
        let y = top - frame.minY
        let l = max(area.minX, r.minX + 5)
        let h = min(area.maxX, r.maxX - 5)
        guard h - l > 76, y > area.minY + 30, y + height < area.maxY else { return nil }
        return CGRect(x: l.rounded(), y: y.rounded() - 1, width: (h - l).rounded(), height: 1)
    }
}

final class Interior {
    private var reading = false
    private var last = -Double.infinity
    private var pid: pid_t?
    private var front: CGRect?
    private(set) var surfaces: [CGRect] = []
    var enabled = UserDefaults.standard.bool(forKey: "ExplorerÉléments") {
        didSet { UserDefaults.standard.set(enabled, forKey: "ExplorerÉléments") }
    }

    func request() {
        let key = kAXTrustedCheckOptionPrompt.takeUnretainedValue() as String
        _ = AXIsProcessTrustedWithOptions([key: true] as CFDictionary)
    }

    func refresh(window: CGRect?, area: CGRect, height: CGFloat, active: Bool, changed: @escaping () -> Void) {
        let current = NSWorkspace.shared.frontmostApplication?.processIdentifier
        if current != pid || window != front {
            surfaces.removeAll()
            pid = current
            front = window
            last = -Double.infinity
        }
        guard active, enabled, let current, let window, current != getpid(), AXIsProcessTrusted() else {
            surfaces.removeAll()
            return
        }
        let now = ProcessInfo.processInfo.systemUptime
        guard !reading, now - last > 0.85 else { return }
        last = now
        reading = true
        let top = NSScreen.screens.first?.frame.maxY ?? area.maxY
        let clip = CGRect(x: window.minX, y: top - window.maxY, width: window.width, height: window.height)
        DispatchQueue.global(qos: .utility).async {
            let edges = Self.read(current, inside: clip)
            let candidates = edges.compactMap { $0.surface(top: top, area: area, height: height) }
            let filtered = Self.distinct(candidates)
            DispatchQueue.main.async {
                self.reading = false
                guard self.enabled, current == self.pid, self.front == window,
                    NSWorkspace.shared.frontmostApplication?.processIdentifier == current,
                    self.surfaces != filtered
                else { return }
                self.surfaces = filtered
                changed()
            }
        }
    }

    static func distinct(_ candidates: [CGRect]) -> [CGRect] {
        var result: [CGRect] = []
        for r in candidates.sorted(by: { $0.width > $1.width }) {
            if result.contains(where: { abs($0.maxY - r.maxY) < 19 && $0.maxX > r.minX && $0.minX < r.maxX }) {
                continue
            }
            result.append(r)
            if result.count == 24 { break }
        }
        return result
    }

    private static func read(_ pid: pid_t, inside window: CGRect) -> [InteriorEdge] {
        let app = AXUIElementCreateApplication(pid)
        AXUIElementSetMessagingTimeout(app, 0.055)
        let end = ProcessInfo.processInfo.systemUptime + 0.24
        var seen = Set<AXUIElement>()
        var result: [InteriorEdge] = []
        let keys = [kAXRoleAttribute, kAXPositionAttribute, kAXSizeAttribute, kAXParentAttribute] as CFArray
        // Sample visible elements and walk upwards. Never request text, URLs, names or values.
        // On deep web views the focused editor and its container may be dozens of levels down.
        func inspect(_ hit: AXUIElement) {
            var node = hit
            var branch: [InteriorEdge] = []
            var clip = window
            for _ in 0..<18 {
                if seen.count >= 180 || ProcessInfo.processInfo.systemUptime > end { break }
                var owner: pid_t = 0
                guard AXUIElementGetPid(node, &owner) == .success, owner == pid else { return }
                AXUIElementSetMessagingTimeout(node, 0.045)
                var values: CFArray?
                guard AXUIElementCopyMultipleAttributeValues(node, keys, [], &values) == .success,
                    let items = values as? [AnyObject], items.count == 4, let role = items[0] as? String
                else { break }
                if role == "AXWindow" || role == "AXApplication" { break }
                let fresh = seen.insert(node).inserted
                var pos = CGPoint.zero
                var size = CGSize.zero
                if CFGetTypeID(items[1]) == AXValueGetTypeID(), CFGetTypeID(items[2]) == AXValueGetTypeID(),
                    AXValueGetValue(items[1] as! AXValue, .cgPoint, &pos),
                    AXValueGetValue(items[2] as! AXValue, .cgSize, &size)
                {
                    let rect = CGRect(origin: pos, size: size)
                    if role == "AXScrollArea" || role == "AXWebArea" { clip = clip.intersection(rect) }
                    if fresh { branch.append(InteriorEdge(role: role, frame: rect, clip: window)) }
                }
                guard CFGetTypeID(items[3]) == AXUIElementGetTypeID() else { break }
                node = items[3] as! AXUIElement
            }
            result += branch.map { InteriorEdge(role: $0.role, frame: $0.frame, clip: clip) }
        }
        var focus: CFTypeRef?
        if AXUIElementCopyAttributeValue(app, kAXFocusedUIElementAttribute as CFString, &focus) == .success,
            let focus, CFGetTypeID(focus) == AXUIElementGetTypeID()
        {
            inspect(focus as! AXUIElement)
        }
        for y in [0.93, 0.86, 0.69, 0.49, 0.28, 0.15, 0.78, 0.58, 0.37] {
            for x in [0.58, 0.81, 0.17, 0.39] {
                guard ProcessInfo.processInfo.systemUptime < end, seen.count < 180 else { return result }
                var hit: AXUIElement?
                if AXUIElementCopyElementAtPosition(
                    app, Float(window.minX + window.width * x), Float(window.minY + window.height * y), &hit)
                    == .success,
                    let hit, !seen.contains(hit)
                {
                    inspect(hit)
                }
            }
        }
        return result
    }
}
