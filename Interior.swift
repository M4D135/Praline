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
    var firstVisit = true
    private var misses = 0
    private var wasTrusted = false
    private var previousArea: CGRect?
    private var previousHeight: CGFloat = 0
    private func report(_ value: Int) {
        // Only a count for local diagnostics. No names, frames, or other app data.
        let d = UserDefaults.standard
        if d.object(forKey: "AppuisAX") as? Int != value { d.set(value, forKey: "AppuisAX") }
    }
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
        let trusted = AXIsProcessTrusted()
        if current != pid || window != front || trusted != wasTrusted || height != previousHeight
            || previousArea != area
        {
            wasTrusted = trusted
            previousHeight = height
            previousArea = area
            misses = 0
            firstVisit = true
            surfaces.removeAll()
            pid = current
            front = window
            last = -Double.infinity
        }
        guard active, enabled, let current, let window, current != getpid(), trusted else {
            report(!enabled || !active ? -2 : !trusted ? -1 : 0)
            firstVisit = true
            surfaces.removeAll()
            return
        }
        let now = ProcessInfo.processInfo.systemUptime
        guard !reading, now - last > (surfaces.isEmpty ? 0.62 : 0.88) else { return }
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
                    self.previousArea == area, self.previousHeight == height, AXIsProcessTrusted()
                else { return }
                if filtered.isEmpty && !self.surfaces.isEmpty && self.misses == 0 {
                    self.misses = 1
                    return
                }
                self.misses = 0
                self.report(filtered.count)
                guard self.surfaces != filtered else { return }
                if self.surfaces.isEmpty { self.firstVisit = true }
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
        for y in [0.94, 0.88, 0.78, 0.66, 0.49, 0.31, 0.17, 0.57, 0.39, 0.83, 0.72, 0.22] {
            for x in [0.58, 0.81, 0.17, 0.39, 0.67, 0.27] {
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
