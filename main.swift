import AppKit
import SwiftUI
import simd

final class Overlay: NSPanel {
    override func constrainFrameRect(_ frameRect: NSRect, to screen: NSScreen?) -> NSRect { frameRect }
}

func footing(_ frame: CGRect, _ area: CGRect, _ windows: [CGRect], _ dock: CGRect?) -> CGRect {
    if let dock {
        return CGRect(x: dock.minX + 12, y: dock.maxY - 1, width: dock.width - 24, height: 0)
    }
    let full = windows.contains {
        $0.minY <= frame.minY + 1 && $0.maxY >= area.maxY - 2 && $0.minX <= frame.minX + 1 && $0.maxX >= frame.maxX - 1
    }
    let y = full || area.minY - frame.minY < 8 ? frame.minY : area.minY
    return CGRect(x: area.minX, y: y, width: area.width, height: 0)
}

func ledges(_ windows: [CGRect], area: CGRect, height: CGFloat) -> [CGRect] {
    var result = [CGRect]()
    for (i, w) in windows.enumerated() where w.maxY + height < area.maxY && w.maxY > area.minY + 40 {
        var segments = [
            CGRect(
                x: max(area.minX, w.minX + 10), y: w.maxY - 2,
                width: max(0, min(area.maxX, w.maxX - 10) - max(area.minX, w.minX + 10)), height: 1)
        ]
        for front in windows.prefix(i) where front.maxY > w.maxY - 2 && front.minY < w.maxY + height {
            segments = segments.flatMap { r -> [CGRect] in
                guard front.maxX > r.minX && front.minX < r.maxX else { return [r] }
                var pieces = [CGRect]()
                if front.minX > r.minX {
                    pieces.append(CGRect(x: r.minX, y: r.minY, width: front.minX - r.minX, height: 1))
                }
                if front.maxX < r.maxX {
                    pieces.append(CGRect(x: front.maxX, y: r.minY, width: r.maxX - front.maxX, height: 1))
                }
                return pieces
            }
        }
        result += segments.filter { $0.width > 90 }
    }
    return result
}

// A stroke owns its whole drag, even if it leaves the silhouette or crosses the nape.
enum TouchGesture { case waiting, stroke, carry }

final class ControlsPanel: NSPanel {
    override var canBecomeKey: Bool { true }
    override func resignKey() {
        super.resignKey()
        orderOut(nil)
    }
    override func cancelOperation(_ sender: Any?) { orderOut(nil) }
    static let size = CGSize(width: 436, height: 570)
    static func frame(under button: CGRect, screen: CGRect, visible: CGRect) -> CGRect {
        let w = min(visible.width - 24, size.width)
        let top = min(visible.maxY, button.minY, screen.maxY - 26) - 14
        let height = min(top - visible.minY - 12, size.height)
        let x = clampValue(button.midX - w / 2, visible.minX + 12, visible.maxX - 12 - w)
        return CGRect(x: x.rounded(), y: top - height, width: w, height: height)
    }
    init() {
        super.init(
            contentRect: CGRect(origin: .zero, size: Self.size), styleMask: [.nonactivatingPanel, .borderless],
            backing: .buffered, defer: false)
        isReleasedWhenClosed = false
        backgroundColor = .clear
        isOpaque = false
        hasShadow = true
        level = .popUpMenu
        collectionBehavior = [.transient, .moveToActiveSpace, .fullScreenAuxiliary]
        hidesOnDeactivate = false
        isMovableByWindowBackground = false
        becomesKeyOnlyIfNeeded = false
    }
}

enum CatSize {
    static let small: CGFloat = 1, medium: CGFloat = 1.6, large: CGFloat = 2.25
    static let all = [small, medium, large]
    static func saved(_ defaults: UserDefaults) -> CGFloat {
        let v = CGFloat(defaults.double(forKey: "Taille"))
        if defaults.bool(forKey: "Tailles2027") && all.contains(v) { return v }
        return v > 1 ? large : v > 0 && v < 1 ? small : medium
    }
}

final class CatView: NSView {
    weak var controller: PralineController?
    let art = Art()
    var image: NSImage?
    var dir: CGFloat = 1
    var contact = true
    var press: CGPoint?
    var lastTouch: CGPoint?
    var travel: CGFloat = 0
    var gesture = TouchGesture.waiting
    var stroking: Bool { gesture == .stroke }
    var pressedAt: Double = 0
    var touchSpot: Cat.Spot = .back

    func containsBody(_ p: CGPoint) -> Bool {
        guard let controller, let rep = image?.representations.first as? NSBitmapImageRep else { return false }
        let x = 96 + dir * (p.x - controller.cat.pos.x) / controller.cat.scale
        let y = 132 - (p.y - controller.cat.pos.y) / controller.cat.scale
        guard x >= 0, x < 192, y >= 0, y < 144 else { return false }
        return
            (rep.colorAt(x: Int(x * CGFloat(rep.pixelsWide) / 192), y: Int(y * CGFloat(rep.pixelsHigh) / 144))?
            .alphaComponent ?? 0) > 0.08
    }

    override func draw(_ dirty: NSRect) {
        guard let ctx = NSGraphicsContext.current?.cgContext else { return }
        ctx.clear(bounds)
        ctx.saveGState()
        let scale = controller?.cat.scale ?? 1
        ctx.translateBy(x: bounds.midX - 96 * scale, y: 12 * (CatSize.large - scale))
        ctx.scaleBy(x: scale, y: scale)
        if dir < 0 {
            ctx.translateBy(x: 192, y: 0)
            ctx.scaleBy(x: -1, y: 1)
        }
        if contact {
            ctx.saveGState()
            ctx.translateBy(x: 96, y: 12)
            ctx.scaleBy(x: 1, y: 0.1)
            let colors = [NSColor.black.withAlphaComponent(0.24).cgColor, NSColor.clear.cgColor] as CFArray
            if let fade = CGGradient(colorsSpace: CGColorSpaceCreateDeviceRGB(), colors: colors, locations: nil) {
                ctx.drawRadialGradient(
                    fade, startCenter: .zero, startRadius: 0, endCenter: .zero, endRadius: 48, options: [])
            }
            ctx.restoreGState()
        }
        ctx.interpolationQuality = .high
        image?.draw(in: CGRect(x: 0, y: 0, width: 192, height: 144), from: .zero, operation: .sourceOver, fraction: 1)
        ctx.restoreGState()
    }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func mouseDown(with event: NSEvent) {
        let p = NSEvent.mouseLocation
        press = p
        lastTouch = p
        pressedAt = event.timestamp
        travel = 0
        gesture = .waiting
        touchSpot = controller?.cat.spot(p) ?? .back
        if event.modifierFlags.contains(.option) {
            gesture = .carry
            controller?.holdTo(p)
        }
    }

    override func mouseDragged(with event: NSEvent) {
        guard let press, let c = controller, let lastTouch else { return }
        let p = NSEvent.mouseLocation
        let scale = c.cat.scale
        travel += hypot(p.x - lastTouch.x, p.y - lastTouch.y) / scale
        self.lastTouch = p
        let wasStroking = stroking
        if gesture == .waiting && hypot(p.x - press.x, p.y - press.y) > 2.4 * scale { gesture = .stroke }
        if gesture == .carry {
            c.holdTo(p)
        } else if stroking && (!wasStroking || (travel > 3.2 && containsBody(p))) {
            let force = travel / max(0.06, event.timestamp - pressedAt)
            c.pet(wasStroking ? c.cat.spot(p) : touchSpot, force: clampValue(force / 190, 0.75, 2))
            travel = 0
            pressedAt = event.timestamp
        }
    }
    override func mouseUp(with event: NSEvent) {
        press = nil
        guard let c = controller else { return }
        if c.cat.action == .held { c.cat.drop(at: NSEvent.mouseLocation) } else if !stroking { c.pet(touchSpot) }
    }
    override func rightMouseDown(with event: NSEvent) {
        let p = NSEvent.mouseLocation
        press = p
        gesture = .carry
        controller?.holdTo(p)
    }
    override func rightMouseDragged(with event: NSEvent) {
        guard gesture == .carry else { return }
        controller?.holdTo(NSEvent.mouseLocation)
    }
    override func rightMouseUp(with event: NSEvent) {
        press = nil
        if let c = controller, c.cat.action == .held { c.cat.drop(at: NSEvent.mouseLocation) }
        gesture = .waiting
    }
}

final class PralineController: NSObject {
    let panel: NSPanel
    let view = CatView(frame: NSRect(x: 0, y: 0, width: 192, height: 144))
    let desktop = Desktop()
    let interior = Interior()
    let voice = Voice()
    var yarn: Yarn?
    var teaser = Teaser()
    var playTarget: CGPoint?
    var lastBurst = 0
    func moveBall(_ p: CGPoint, at time: Double, phase: NSEvent.EventType) {
        guard toy == .yarn, !paused else { return }
        if phase == .leftMouseDown {
            yarn?.pickUp(p, at: time)
            if cat.onFeet { cat.respond(to: p) }
        } else if phase == .leftMouseUp {
            yarn?.release(at: time)
            nextPlay = time + 0.12
        } else {
            yarn?.drag(p, at: time)
        }
    }

    var nextStroke = 0.0
    var lastPet = -2.0
    var lastToyPoint = CGPoint.zero
    var frontWindow: CGRect?
    var lastDrag = CGPoint.zero
    var grabOffset = CGPoint.zero
    let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
    var cat: Cat
    var screen: NSScreen
    var paused = false
    var timer: Timer?
    var lastTime = ProcessInfo.processInfo.systemUptime
    var nextCheck = 0.0
    var nextRead = 0.0
    var mouse = NSEvent.mouseLocation
    var pressed = false
    var blocked: [CGRect] = []
    let controls = ControlsPanel()
    let toyView = ToyView(frame: NSRect(x: 0, y: 0, width: 144, height: 144))
    let effect = Overlay(
        contentRect: NSRect(x: 0, y: 0, width: 144, height: 144), styleMask: [.borderless, .nonactivatingPanel],
        backing: .buffered, defer: false)
    var windowsEnabled = !UserDefaults.standard.bool(forKey: "SansFenêtres") {
        didSet {
            UserDefaults.standard.set(!windowsEnabled, forKey: "SansFenêtres")
            refresh()
        }
    }
    var toy = Toy.none {
        didSet {
            yarn = toy == .yarn ? Yarn(cat: cat) : nil
            effect.ignoresMouseEvents = true
            teaser = Teaser()
            playTarget = nil
            toyView.reset()
            gesture = CallGesture()
            called = -20
            effect.orderOut(nil)
            nextPlay = 0
            if cat.onFeet { cat.clearPlans() }
        }
    }
    var gesture = CallGesture()
    var called = -20.0
    var nextPlay = 0.0
    var nextChase = 0.0
    var attentionTarget: CGFloat = 0

    static func dock(_ screen: NSScreen) -> CGRect {
        let frame = screen.visibleFrame
        return CGRect(x: frame.minX, y: frame.minY, width: frame.width, height: 0)
    }

    override init() {
        screen = NSScreen.main ?? NSScreen.screens[0]
        cat = Cat(Self.dock(screen), ceiling: screen.visibleFrame.maxY)
        panel = Overlay(
            contentRect: view.bounds, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        super.init()
        view.controller = self
        panel.contentView = view
        panel.backgroundColor = .clear
        panel.isOpaque = false
        panel.hasShadow = false
        panel.isFloatingPanel = true
        panel.level = .floating
        panel.collectionBehavior = [.canJoinAllSpaces, .stationary, .ignoresCycle, .fullScreenAuxiliary]
        panel.hidesOnDeactivate = false
        panel.isMovable = false
        panel.isReleasedWhenClosed = false
        item.button?.image = NSImage(systemSymbolName: "pawprint.fill", accessibilityDescription: "Praline")
        item.button?.toolTip = "Praline"
        cat.scale = CatSize.saved(.standard)
        cat.restoreDiary(view.art.coat.id)
        applyProfile()
        if CommandLine.arguments.contains("--bureau") { desktop.enabled = true }
        item.button?.target = self
        item.button?.action = #selector(menuFromBar)
        effect.contentView = toyView
        toyView.owner = self
        effect.isOpaque = false
        effect.hasShadow = false
        effect.backgroundColor = .clear
        effect.ignoresMouseEvents = true
        effect.hidesOnDeactivate = false
        effect.level = NSWindow.Level(rawValue: panel.level.rawValue + 1)
        effect.collectionBehavior = panel.collectionBehavior
        cat.pos.x -= min(225, cat.floor.width / 4)
        cat.walk(to: cat.floor.midX + 104, run: true)
        refresh()
        display()
        panel.orderFrontRegardless()
        schedule()
    }

    let dish = Dish()
    var nextSave = 0.0
    var savedCount = -1
    var previousServing: Treat?
    func save() {
        cat.saveDiary(view.art.coat.id, paused: paused)
        savedCount = cat.needs.memory.count
        nextSave = ProcessInfo.processInfo.systemUptime + 20
    }
    func offer(_ kind: Treat) {
        guard !cat.busy else { return }
        controls.orderOut(nil)
        paused = false
        cat.order(kind)
        nextPlay = ProcessInfo.processInfo.systemUptime + 1
        effect.orderOut(nil)
        display()
    }
    func changeCoat(_ next: Coat) {
        save()
        if cat.busy {
            cat.clearPlans()
            if cat.action == .care { cat.begin(.idle, for: 0.72) }
        }
        voice.stop()
        view.art.coat = next
        cat.restoreDiary(next.id)
        applyProfile()
        display()
    }
    func applyProfile() {
        let profile = view.art.coat.traits.settings
        cat.activity = profile.activity
        cat.affection = profile.affection
        cat.playfulness = profile.playfulness
    }

    func schedule() {
        let delay =
            paused
            ? 0.2
            : toy != .none ? 1 / 60.0 : cat.action == .sleep ? 1 / 16.0 : cat.action == .idle ? 1 / 30.0 : 1 / 60.0
        if let t = timer, t.timeInterval == delay { return }
        timer?.invalidate()
        let t = Timer(timeInterval: delay, repeats: true) { [weak self] _ in self?.tick() }
        t.tolerance = delay * 0.025
        RunLoop.main.add(t, forMode: .common)
        timer = t
    }

    func display() {
        dish.show(cat)
        if previousServing != cat.serving?.kind {
            previousServing = cat.serving?.kind
            if previousServing == .food { voice.supper() }
            if previousServing == .mint { voice.play(.nuzzle) }
        }
        let (clip, phase, direction) = cat.frame
        let aim =
            cat.serving?.position ?? playTarget ?? (cat.action == .focus ? cat.hunt : nil) ?? NSEvent.mouseLocation
        let image = view.art.animate(
            cat, point: aim, rubbing: view.press != nil, now: ProcessInfo.processInfo.systemUptime)
        let shadow =
            cat.pos.y > screen.frame.minY + 2 && cat.action != .held && cat.action != .rebound
            && (cat.action != .jump || cat.elapsed + cat.flight < cat.duration)
        let s = cat.scale
        if cat.action == .held {
            let grip = view.art.grip(clip, phase)
            let f = max(0, 1 - cat.elapsed / 0.18)
            cat.pos = CGPoint(
                x: lastDrag.x - cat.dir * grip.x * s + grabOffset.x * f * f,
                y: lastDrag.y - grip.y * s + grabOffset.y * f * f)
        }
        // Keep the transparent canvas stable while scaling around the foot line.
        let canvas = CatSize.large
        let origin = panelOrigin(pos: cat.pos, scale: canvas)
        let frame = CGRect(
            x: (origin.x * screen.backingScaleFactor).rounded() / screen.backingScaleFactor,
            y: (origin.y * screen.backingScaleFactor).rounded() / screen.backingScaleFactor, width: 192 * canvas,
            height: 144 * canvas)
        if panel.frame != frame {
            panel.setFrame(frame, display: false)
            view.frame = CGRect(origin: .zero, size: frame.size)
        }
        if view.image !== image || view.dir != direction || view.contact != shadow {
            view.image = image
            view.dir = direction
            view.contact = shadow
            view.needsDisplay = true
        }
    }

    func refresh() {
        if !NSScreen.screens.contains(screen) { screen = NSScreen.main ?? NSScreen.screens[0] }
        let area = screen.visibleFrame
        let top = NSScreen.screens[0].frame.maxY
        let windows =
            CGWindowListCopyWindowInfo(
                [.optionOnScreenOnly, .excludeDesktopElements],
                kCGNullWindowID) as? [[String: Any]] ?? []
        blocked.removeAll(keepingCapacity: true)
        var dockWindow: CGRect?
        frontWindow = nil
        let frontPID = NSWorkspace.shared.frontmostApplication?.processIdentifier
        for w in windows {
            guard let box = w["kCGWindowBounds"] as? [String: CGFloat],
                let x = box["X"], let y = box["Y"], let width = box["Width"], let h = box["Height"]
            else { continue }
            let r = CGRect(x: x, y: top - y - h, width: width, height: h)
            if w["kCGWindowLayer"] as? Int == 0 && h > 48 && width > 60 {
                if r.intersects(screen.frame), frontWindow == nil,
                    w["kCGWindowOwnerPID"] as? Int32 == frontPID
                {
                    frontWindow = r
                }
                blocked.append(r)
            }
            if w["kCGWindowOwnerName"] as? String == "Dock" || w["kCGWindowLayer"] as? Int == 20,
                width > 200, h > 20, h < 200, r.intersects(screen.frame), abs(r.minY - screen.frame.minY) < 18
            {
                dockWindow = r
            }
        }
        var dock = footing(screen.frame, area, blocked, dockWindow)
        // The Dock can report a screen-sized surface. Keep away from its empty ends.
        if dockWindow == nil && dock.minY > screen.frame.minY + 8 {
            let prefs = UserDefaults(suiteName: "com.apple.dock")
            let count =
                (prefs?.array(forKey: "persistent-apps")?.count ?? 0)
                + (prefs?.array(forKey: "persistent-others")?.count ?? 0) + 1
            if count > 1 {
                let span = min(dock.width, CGFloat(count) * (dock.minY - screen.frame.minY) * 0.82)
                dock = dock.insetBy(dx: max(0, (dock.width - max(150, span)) / 2), dy: 0)
            }
        }
        if cat.floor != dock {
            let onDock = cat.ground == cat.floor
            cat.floor = dock
            if cat.action == .jump && cat.destination == cat.ground && onDock {
                cat.destination = dock
                cat.target.y = dock.maxY
            }
            if onDock && cat.action != .held && cat.action != .jump && cat.action != .rebound {
                cat.ground = dock
                cat.pos = CGPoint(x: cat.safeX(cat.pos.x, on: dock), y: dock.maxY)
                if cat.action == .turn || cat.action == .walk || cat.action == .run {
                    if cat.target.x < dock.minX || cat.target.x > dock.maxX { cat.begin(.idle, for: 0.6) }
                }
            }
        }
        cat.ceiling = area.maxY
        cat.fullWidthFloor =
            windowsEnabled && abs(dock.minX - screen.frame.minX) < 1 && abs(dock.maxX - screen.frame.maxX) < 1
            && dock.minY <= screen.frame.minY + 1
        interior.refresh(window: frontWindow, area: area, height: 93 * cat.scale, active: windowsEnabled) {
            [weak self] in self?.updateIcons(nil)
        }
        updateIcons(nil)
    }

    func updateIcons(_ moved: CGRect?) {
        cat.icons = desktop.rects.filter { r in
            let spot = CGPoint(x: r.midX, y: r.maxY)
            let clear = CGRect(x: r.midX - 31, y: r.maxY - 2, width: 62, height: 84 * cat.scale)
            return screen.visibleFrame.contains(spot) && r.maxY + 85 * cat.scale <= cat.ceiling
                && !blocked.contains(where: { $0.intersects(clear) })
        }
        if windowsEnabled {
            cat.icons += ledges(blocked, area: screen.visibleFrame, height: 93 * cat.scale)
            if interior.enabled {
                cat.icons += interior.surfaces.filter {
                    $0.maxY > cat.floor.maxY + 25 && $0.maxY + 93 * cat.scale < cat.ceiling
                }
            }
        }
        if cat.action == .held || cat.action == .jump || cat.action == .rebound { return }
        if cat.busy {
            if cat.ground != cat.floor && !cat.icons.contains(cat.ground) { cat.drop() }
            return
        }
        if let fresh = interior.surfaces.first(where: { cat.icons.contains($0) && cat.reachable($0) }),
            cat.ground == cat.floor, interior.firstVisit, cat.approach == nil, cat.pending == nil,
            view.press == nil, !controls.isVisible, !paused, [.idle, .walk, .run, .look].contains(cat.action)
        {
            interior.firstVisit = false
            cat.clearPlans()
            cat.reach(fresh)
            return
        }
        if let moved, cat.icons.contains(moved), moved != cat.ground, cat.reachable(moved),
            cat.icons.contains(cat.ground) || cat.ground == cat.floor
        {
            cat.clearPlans()
            cat.reach(moved)
        } else if cat.ground != cat.floor && !cat.icons.contains(cat.ground) {
            if let new = cat.icons.first(where: {
                abs($0.maxY - cat.pos.y) < 5 && $0.minX < cat.pos.x && $0.maxX > cat.pos.x
            }) {
                cat.ground = new
                cat.pos.y = new.maxY
                cat.pos.x = cat.safeX(cat.pos.x, on: new)
                if [.walk, .run, .stalk].contains(cat.action) { cat.target.x = cat.safeX(cat.target.x, on: new) }
            } else {
                cat.drop()
            }
        }
    }

    func scan() {
        desktop.read { [weak self] moved, ok in
            guard let self else { return }
            self.updateIcons(moved)
            if !ok {
                self.item.button?.toolTip = "Praline · Accès au Finder indisponible"
            }
        }
    }

    func tick() {
        let now = ProcessInfo.processInfo.systemUptime
        let dt = min(0.045, max(0, now - lastTime))
        lastTime = now
        let p = NSEvent.mouseLocation
        let down = NSEvent.pressedMouseButtons & 1 != 0
        if desktop.enabled && pressed && !down && view.press == nil
            && NSWorkspace.shared.frontmostApplication?.bundleIdentifier == "com.apple.finder"
        {
            nextRead = now + 0.12
        }
        let before = cat.action
        pressed = down
        if view.press != nil && view.gesture == .waiting && down && now - view.pressedAt > 0.14 {
            view.gesture = .stroke
            pet(view.touchSpot)
        }
        if view.press == nil && (controls.isVisible || paused) && now >= nextCheck {
            refresh()
            nextCheck = now + 0.8
        }
        if !paused && view.press == nil && (!controls.isVisible || cat.busy) {
            if now >= nextCheck {
                refresh()
                nextCheck = now + (down ? 0.15 : 0.44)
            }
            if desktop.enabled && now >= nextRead && !down {
                scan()
                nextRead = now + 15
            }
            if !cat.busy { play(p, now: now, dt: dt, down: down) }
            cat.update(dt)
        } else if !paused && view.stroking && view.press != nil && cat.action != .held {
            cat.update(dt)
            if [.arch, .nuzzle].contains(cat.action), cat.elapsed > cat.duration * 0.68, now - lastPet < 0.44 {
                cat.elapsed = cat.duration * 0.68
            }
        } else if cat.action == .held {
            lastDrag = p
            cat.elapsed += dt
            if NSEvent.pressedMouseButtons & 3 == 0 {
                view.press = nil
                cat.drop(at: p)
            }
        }
        if before != .request && cat.action == .request { voice.supper() }
        mouse = p
        if !paused && (!controls.isVisible || cat.busy || dish.isVisible) { display() }
        if now >= nextSave || cat.needs.memory.count != savedCount { save() }
        if view.press == nil && !down {
            let ignore = !view.containsBody(p)
            if panel.ignoresMouseEvents != ignore { panel.ignoresMouseEvents = ignore }
        }
        schedule()
    }

    func holdTo(_ p: CGPoint) {
        if let next = NSScreen.screens.first(where: { $0.frame.contains(p) }), next != screen {
            screen = next
            refresh()
        }
        if cat.action != .held {
            paused = false
            cat.clearPlans()
            cat.begin(.held)
            let g = view.art.grip("lift", 0)
            grabOffset = CGPoint(x: cat.pos.x - p.x + cat.dir * g.x * cat.scale, y: cat.pos.y - p.y + g.y * cat.scale)
            voice.stop()
        }
        lastDrag = p
        display()
    }

    func pet(_ spot: Cat.Spot, force: CGFloat = 1) {
        let now = ProcessInfo.processInfo.systemUptime
        guard !paused, cat.onFeet, !cat.busy, cat.action != .recoil else { return }
        let shifted =
            (spot == .head && cat.action == .arch) || (spot == .back && cat.action == .nuzzle)
            || (spot == .tail && cat.action != .flick) || (spot == .belly && cat.action != .belly)
        guard now >= nextStroke || (shifted && now - lastPet > 0.16) else { return }
        nextStroke = now + 0.5
        lastPet = now
        nextPlay = now + 1.9
        let previous = cat.action
        let progress = cat.elapsed
        cat.stroke(spot, force: force)
        if previous == cat.action && [.nuzzle, .arch].contains(previous) { cat.elapsed = min(progress, cat.duration) }
        voice.play(cat.action)
    }

    func play(_ cursor: CGPoint, now: Double, dt: Double, down: Bool) {
        var p = cursor
        let paw = view.art.paw
        toyView.toyScale = cat.scale
        if toy == .yarn, var ball = yarn {
            if ball.grip != nil && !down { ball.release(at: now) }
            ball.update(cat: cat, area: screen.frame, dt: dt, now: now, paw: paw)
            if ball.lastBounce == now {
                lastBurst += 1
                nextPlay = now + (lastBurst % 4 == 0 ? 3.8 : 0.35)
            }
            p = ball.p
            if ball.grip == nil && !down {
                effect.ignoresMouseEvents = hypot(cursor.x - p.x, cursor.y - p.y) > ball.radius + 2
            }
            yarn = ball
            toyView.yarn = ball
        } else if toy == .feather {
            p = teaser.advance(anchor: cursor, cat: cat, paw: paw, now: now, dt: dt, area: screen.frame)
            toyView.string = CGPoint(x: cursor.x - p.x, y: cursor.y - p.y)
            toyView.flutter(delta: cursor.x - mouse.x, dt: dt, now: now)
        } else if toy == .laser {
            toyView.lightTrail(from: lastToyPoint, to: p, dt: dt)
        }
        playTarget = toy == .none ? nil : p
        let cue: Cue = toy == .yarn ? .yarn : toy == .feather ? .feather : toy == .laser ? .laser : .pointer
        if ![.swat, .catchLow, .reachUp].contains(cat.action) {
            cat.toyCue = cue
        } else if let paw, cat.toyCue == cue, hypot(paw.x - p.x, paw.y - p.y) < 15 * cat.scale {
            cat.pawContact = true
        }
        let enthusiasm = Double(
            max(
                0.38,
                1 + 0.49 * cat.needs.memory.predict(cue, cat.energy, cat.stimulation)
                    - 0.24 * (1 - min(cat.needs.food, cat.needs.water))))
        let toyActive = toy == .yarn || (toy != .none && (cursor != mouse || p != lastToyPoint))
        let moving = (toy == .none ? p != mouse && !down : toyActive) && screen.frame.contains(p)
        let dx = p.x - cat.pos.x
        let dy = p.y - cat.pos.y
        let distance = hypot(dx, dy) / cat.scale
        let available = [Action.idle, .walk, .run, .look].contains(cat.action)
        if down || now - lastPet < 1.6 { gesture = CallGesture() }
        if toy != .none && cat.action == .focus && moving { cat.hunt = p }
        if toy != .none && moving && [.stalk, .run, .walk].contains(cat.action) && cat.approach != nil {
            cat.approach = p
            let x = cat.safeX(p.x - cat.dir * 41 * cat.scale, on: cat.ground)
            if (x - cat.pos.x) * cat.dir > 0 && abs(x - cat.pos.x) < 380 * cat.scale { cat.target.x = x }
        }
        if toy == .none && moving && now - lastPet > 1.6 && now - called > 2.2 && gesture.sample(p.x, now) {
            called = now
            lastCall = p
            nextPlay = now + 1.6
            cat.call = p
            if cat.action == .sleep {
                cat.begin(.wake, for: 0.7)
            } else if available || cat.action == .groom {
                cat.respond(to: p)
            }
        } else if moving && available && now > nextPlay && cat.approach == nil {
            if toy == .none && distance < 60 && view.containsBody(p) {
                nextPlay = now + 0.28
            } else if toy != .none
                || (distance < 220 && distance > 90 && now > nextChase && Int.random(in: 0..<42) == 0)
            {
                cat.respond(to: p)
                nextPlay = now + (toy == .none ? 2.4 : (toy == .yarn ? 1.05 : 0.80) / (cat.playfulness * enthusiasm))
                nextChase = now + Double.random(in: 13...28) / (cat.playfulness * enthusiasm)
            } else if distance < 106 && dy > -14 * cat.scale && dy < 101 * cat.scale && abs(dx) > 17 * cat.scale {
                if cat.action == .look || distance < 55 { cat.strike(p) } else { cat.respond(to: p) }
                nextPlay = now + Double.random(in: 1.9...3.1) / enthusiasm
            } else if distance < 173 && abs(dy) > 5 && cat.action != .run {
                attentionTarget = clampValue((dy / cat.scale + 10) / 130, 0, 1)
                if cat.action == .look {
                    cat.elapsed = min(0.9, cat.elapsed)
                } else if dx * cat.dir < -30 {
                    cat.afterTurn = .look
                    cat.begin(.turn, for: 0.4)
                } else {
                    cat.begin(.look, for: 1.25)
                }
            }
        }
        cat.attention += (attentionTarget - cat.attention) * min(1, dt * 11)
        let pulse = min(1, (now - called) / 0.82)
        if toy != .none || pulse < 1 {
            let at = pulse < 1 ? (cat.call ?? lastCall) : p
            if toy != .none || at != lastToyPoint || toyView.pulse < 1 || toyView.toy != toy || !effect.isVisible {
                lastToyPoint = at
                toyView.toy = toy
                toyView.pulse = pulse
                toyView.needsDisplay = true
                effect.setFrameOrigin(CGPoint(x: at.x - 72, y: at.y - 72))
                if !effect.isVisible { effect.orderFrontRegardless() }
            }
        } else if effect.isVisible {
            effect.orderOut(nil)
        }
    }
    var lastCall = CGPoint.zero
    @objc func menuFromBar() {
        if controls.isVisible {
            controls.orderOut(nil)
            return
        }
        guard let button = item.button, let bar = button.window, let target = bar.screen else { return }
        let anchor = bar.convertToScreen(button.convert(button.bounds, to: nil))
        effect.orderOut(nil)
        let frame = ControlsPanel.frame(under: anchor, screen: target.frame, visible: target.visibleFrame)
        let ratio = min(1, frame.height / ControlsPanel.size.height, frame.width / ControlsPanel.size.width)
        let body = Controls(self).scaleEffect(ratio, anchor: .top).frame(
            width: frame.width, height: frame.height, alignment: .top)
        let content = NSHostingView(rootView: body)
        content.sizingOptions = []
        controls.contentView = content
        controls.setFrame(frame, display: true)
        controls.makeKeyAndOrderFront(nil)
    }
    func resize(_ value: Int) {
        if cat.action == .care {
            cat.clearPlans()
            cat.begin(.idle, for: 0.74)
        }
        cat.scale = CGFloat(value) / 100
        UserDefaults.standard.set(cat.scale, forKey: "Taille")
        UserDefaults.standard.set(true, forKey: "Tailles2027")
        if cat.onFeet && cat.ground != cat.floor && cat.pos.y + cat.scale * 93 > cat.ceiling { cat.drop() }
        if cat.onFeet {
            cat.pos.x = cat.safeX(cat.pos.x, on: cat.ground)
            if [.walk, .stalk, .run].contains(cat.action) { cat.target.x = cat.safeX(cat.target.x, on: cat.ground) }
        }
        refresh()
        if toy == .yarn { yarn = Yarn(cat: cat) }
        view.needsDisplay = true
        display()
    }
    func setIcons(_ enabled: Bool) {
        desktop.enabled = enabled
        nextRead = 0
        item.button?.toolTip = "Praline"
        updateIcons(nil)
    }
    func recall() {
        controls.orderOut(nil)
        screen = NSScreen.screens.first(where: { $0.frame.contains(NSEvent.mouseLocation) }) ?? screen
        let scale = cat.scale
        save()
        cat = Cat(Self.dock(screen), ceiling: screen.visibleFrame.maxY)
        cat.restoreDiary(view.art.coat.id)
        cat.scale = scale
        applyProfile()
        paused = false
        refresh()
        display()
        panel.orderFrontRegardless()
    }
}
final class AppDelegate: NSObject, NSApplicationDelegate {
    var controller: PralineController?
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        controller?.menuFromBar()
        return true
    }
    func applicationWillTerminate(_ notification: Notification) { controller?.save() }
    func applicationDidFinishLaunching(_ notification: Notification) {
        controller = PralineController()
    }
}

func check(_ cond: Bool, _ msg: String) {
    assert(cond, msg)
    if !cond {
        FileHandle.standardError.write(Data("FAIL: \(msg)\n".utf8))
        exit(1)
    }
}

func runTests() {
    check(clampValue(5, 0, 10) == 5, "clamp milieu")
    check(clampValue(-2, 0, 10) == 0, "clamp bas")
    check(clampValue(20, 0, 10) == 10, "clamp haut")
    check(abs(normPhase(1.25) - 0.25) < 0.0001, "phase boucle")
    check(abs(normPhase(-0.25) - 0.75) < 0.0001, "phase negative")
    check(panelOrigin(pos: CGPoint(x: 200, y: 100), scale: 1) == CGPoint(x: 104, y: 88), "ancre echelle 1")
    check(abs(panelOrigin(pos: CGPoint(x: 200, y: 100), scale: 0.8).x - 123.2) < 0.001, "ancre echelle 0.8 x")
    check(abs(panelOrigin(pos: CGPoint(x: 200, y: 100), scale: 0.8).y - 90.4) < 0.001, "ancre echelle 0.8 y")
    let full = CGRect(x: 0, y: 0, width: 1710, height: 1107)
    let visible = CGRect(x: 0, y: 79, width: 1710, height: 994)
    let cover = CGRect(x: 0, y: 0, width: 1710, height: 1073)
    check(footing(full, visible, [cover], nil).maxY == 0, "pas de Dock en plein écran")
    let real = CGRect(x: 180, y: 0, width: 1350, height: 79)
    check(footing(full, visible, [], real).maxY == 78, "surface réelle du Dock")
    let win = CGRect(x: 240, y: 160, width: 700, height: 290)
    check(ledges([win], area: visible, height: 92).first?.maxY == 449, "haut de fenêtre")
    check(ledges([cover, win], area: visible, height: 92).isEmpty, "fenêtre masquée")
    var gesture = CallGesture()
    for (i, x) in [0, 30, 60, 90, 120].enumerated() {
        check(!gesture.sample(CGFloat(x), Double(i) * 0.05), "aucun appel sur mouvement ordinaire")
    }
    check(!gesture.sample(85, 0.28) && !gesture.sample(120, 0.38) && gesture.sample(80, 0.48), "appel volontaire")
    let rows = shelves([CGPoint(x: 310, y: 630), CGPoint(x: 210, y: 630), CGPoint(x: 530, y: 480)], icon: 64, top: 900)
    check(rows.count == 2 && rows[0].width > 175, "icônes groupées")
    let dock = CGRect(x: 0, y: 72, width: 1200, height: 0)
    var c = Cat(dock, ceiling: 875)
    c.icons = rows
    func advance(_ seconds: Double) {
        for _ in 0..<Int(seconds * 60) {
            c.update(1 / 60)
            check(c.pos.y >= dock.maxY - 0.1 && c.pos.y < c.ceiling, "trajectoire visible")
            check(c.pos.x.isFinite && c.frame.1.isFinite, "animation finie")
        }
    }
    c.pos.x = 475
    c.leap(to: rows[0], x: 260)
    for _ in 0..<180 where c.ground != rows[0] { advance(1 / 60) }
    check(c.ground == rows[0] && c.dir == -1, "demi-tour et saut sur une rangée")
    c.reach(rows[1])
    for _ in 0..<210 where c.ground != rows[1] { advance(1 / 60) }
    check(c.ground == rows[1], "rejoindre un dossier déplacé")
    c.pos = CGPoint(x: 244, y: 585)
    c.begin(.held)
    c.drop(at: CGPoint(x: 244, y: 655))
    advance(0.9)
    check(c.ground == rows[0], "lâcher sur icône")
    advance(1.5)
    check(c.action == .groom, "toilette")
    advance(5.2)
    check(c.action == .curl, "coucher")
    advance(2)
    check(c.action == .sleep, "sommeil")
    c.icons = []
    c.drop()
    advance(1.3)
    check(c.ground == dock && c.pos.y == dock.maxY, "retour au Dock après disparition")
    advance(47)
    c.pos = CGPoint(x: 530, y: 330)
    c.icons = rows
    c.drop()
    advance(1)
    check(c.ground == dock, "ne pas remonter sur une icône au-dessus du chat")
    c.pos = CGPoint(x: 300, y: 72)
    c.icons = []
    c.dir = 1
    c.respond(to: CGPoint(x: 410, y: 196))
    check(c.action == .focus && c.frame.0 == "focus", "temps d’observation")
    advance(0.35)
    check(c.pos.y == dock.maxY, "pas de saut immédiat")
    var seen = Set<Action>()
    for _ in 0..<360 {
        seen.insert(c.action)
        c.update(1 / 60)
    }
    check(
        seen.contains(.stalk) && seen.contains(.reachUp) && seen.contains(.jump) && seen.contains(.land),
        "approche et tentative avant le bond")
    let entry = InteriorEdge(
        role: "AXTextArea", frame: CGRect(x: 600, y: 970, width: 885, height: 119),
        clip: CGRect(x: 0, y: 34, width: 1710, height: 1073))
    let ledge = entry.surface(top: 1107, area: full, height: 94)!
    check(ledge.maxY == 137 && Interior.distinct([ledge, ledge]) == [ledge], "éditeur en plein écran")
    let hidden = InteriorEdge(
        role: "AXImage", frame: CGRect(x: 230, y: 130, width: 255, height: 250),
        clip: CGRect(x: 80, y: 150, width: 550, height: 400))
    check(hidden.surface(top: 1107, area: full, height: 94) == nil, "rebord hors défilement")
    for scale in CatSize.all {
        for x: CGFloat in [5, 810, 1695] {
            let frame = ControlsPanel.frame(
                under: CGRect(x: x, y: 1073, width: 26, height: 34), screen: full, visible: visible)
            check(
                visible.contains(frame) && frame.maxY <= 1059 && frame.height == 570, "menu entièrement sous la barre")
        }
        var pet = Cat(CGRect(x: 0, y: 0, width: 1710, height: 0), ceiling: 1073)
        pet.scale = scale
        pet.icons = [ledge]
        pet.fullWidthFloor = true
        for _ in 0..<175 { pet.update(1 / 60) }
        check(pet.ground == ledge && pet.pos.y == 137, "explorer le champ de saisie")
        pet.icons = []
        pet.drop()
        for _ in 0..<90 { pet.update(1 / 60) }
        let high = CGRect(x: 180, y: 680, width: 900, height: 1)
        pet.icons = [high]
        check(!pet.reachable(high), "pas de saut vers un support hors de portée")
        pet.nextBounce = .infinity
        for _ in 0..<2500 {
            pet.update(1 / 60)
            check(pet.pos.y == 0, "aucune montée sans support accessible")
        }
        for sign: CGFloat in [-1, 1] {
            var sprinter = Cat(pet.floor)
            sprinter.scale = scale
            sprinter.fullWidthFloor = true
            sprinter.dir = sign
            sprinter.nextBounce = 0
            let edge = sign < 0 ? pet.floor.minX : pet.floor.maxX
            sprinter.pos.x = edge - sign * 322 * scale
            sprinter.walk(to: edge, run: true)
            var seenImpact = false
            var peak: CGFloat = 0
            var previous = abs(sprinter.pos.x - edge)
            var reversals = 0
            for _ in 0..<Int(ceil((1.1 + sqrt(8 * 87 * scale / gravityValue)) * 90)) {
                sprinter.update(1 / 90)
                let gap = abs(sprinter.pos.x - edge)
                if sprinter.action == .rebound {
                    if gap > previous && !seenImpact {
                        reversals += 1
                        seenImpact = true
                    }
                    if seenImpact { check(gap >= previous, "un seul rebond") }
                    peak = max(peak, sprinter.pos.y)
                }
                previous = gap
                if sprinter.action == .land { break }
            }
            check(reversals == 1 && peak < 90 * scale && peak > 84 * scale, "appui bref en course")
            check(sprinter.dir == -sign && sprinter.pos.y == 0 && sprinter.action == .land, "retour au sol")
        }
        for dir: CGFloat in [-1, 1] {
            pet.dir = dir
            let touch = CGPoint(x: pet.pos.x + dir * 27 * scale, y: pet.pos.y + 48 * scale)
            check(pet.spot(touch) == .head, "tête du bon côté")
        }
        for (area, reaction) in [(Cat.Spot.head, Action.nuzzle), (.back, .arch), (.belly, .belly), (.tail, .flick)] {
            var p = Cat(dock)
            p.stroke(area)
            check(p.action == reaction, "caresse " + String(describing: area))
            for _ in 0..<10 { p.stroke(area) }
            check(p.action == .recoil, "saturation")
        }
        var playing = Cat(dock)
        playing.scale = scale
        var ball = Yarn(cat: playing)
        ball.p = CGPoint(x: playing.pos.x + scale * 45, y: playing.pos.y + ball.radius)
        playing.strike(ball.p)
        playing.update(0.36)
        ball.update(cat: playing, area: full, dt: 0.01, now: 1, paw: nil)
        check(ball.vx < 0, "une patte éloignée ne frappe pas la pelote")
        ball.update(cat: playing, area: full, dt: 0.01, now: 1.01, paw: ball.p)
        check(ball.vx > 0 && ball.vy > 0, "coup de patte sur la pelote")
        ball.pickUp(ball.p, at: 2)
        ball.drag(CGPoint(x: 450, y: 200), at: 2.08)
        ball.release(at: 2.09)
        check(ball.vx < 0 && ball.vy > 0 && ball.grip == nil, "lancer par glisser")
        for i in 0..<500 { ball.update(cat: playing, area: full, dt: 1 / 60, now: Double(i) / 60 + 2.10, paw: nil) }
        check(ball.vx == 0 && ball.vy == 0 && ball.floorGap < 0.01, "roulement et repos")
        var lure = Teaser()
        let fixed = CGPoint(x: 500, y: 500)
        let hanging = lure.advance(anchor: fixed, cat: playing, paw: nil, now: 1, dt: 1 / 60, area: full)
        let trailing = lure.advance(
            anchor: CGPoint(x: 530, y: 500), cat: playing, paw: nil, now: 1.02, dt: 1 / 60, area: full)
        check(hanging.y < fixed.y && trailing.x > 500 && trailing.x < 530, "inertie de la plume")
    }
    var territory = Cat(dock)
    territory.icons = [ledge]
    territory.ground = ledge
    territory.pos = CGPoint(x: ledge.midX, y: ledge.maxY)
    territory.visits = 1
    territory.decide()
    check(territory.action == .sniff, "flairer le nouveau support")
    territory.update(1.7)
    check(territory.action == .rub, "frottement de la joue")
    territory.update(2.2)
    check(territory.familiar(ledge) && territory.marked.count == 1, "mémoire du rebord")
    territory.life += 121
    check(!territory.familiar(ledge), "renouvellement du marquage")
    for kind in ["plume", "laine"] {
        for i in 0..<48 {
            let path = Bundle.main.url(
                forResource: kind + "-" + String(i), withExtension: "png", subdirectory: "Jouets")
            check(path != nil, "présence de chaque vue des jouets")
        }
    }
    var sequence = Cat(dock)
    var memory = [Gesture]()
    for _ in 0..<90 {
        sequence.strike(CGPoint(x: sequence.pos.x + 45, y: sequence.pos.y + 45))
        check(!memory.suffix(3).contains(sequence.gesture), "aucun geste identique parmi les trois derniers")
        memory.append(sequence.gesture)
    }
    var shortJump = Cat(dock)
    var highJump = Cat(dock)
    shortJump.leap(to: dock, x: dock.midX + 47)
    highJump.leap(to: CGRect(x: 415, y: 334, width: 410, height: 1), x: dock.midX + 137)
    check(shortJump.preparation < highJump.preparation, "prise d’élan selon la hauteur et la distance")
    highJump.update(highJump.preparation * 0.62)
    check(highJump.frame.0 == "launch" && highJump.pos.y == dock.maxY, "appuis durant la flexion")
    for short in [true, false] {
        let view = Projection(0.29)
        for name in ["walk", "stalk", "run", "sprint"] {
            let contact: Float = name == "walk" || name == "stalk" ? 0.215 : 0.87
            var plant: SIMD2<Float>?
            for frame in 0...12 {
                let t = contact + Float(frame) / 80
                let phase = t - floor(t)
                var pose = matrices(posture(name, phase, short), short)
                Gait.place(&pose, name, phase, short, 0.29, 1)
                let (index, pad) = Gait.pads(short)[3]
                let at = view.xy(pose[index] * pad) + SIMD2(t * Gait.stride(name), 0)
                if let plant { check(simd_distance(plant, at) < 0.02, "patte immobile durant un appui " + name) }
                plant = at
            }
        }
        for variant in Gesture.allCases {
            for name in ["swat", "reach", "catch", "recoil"] {
                var player = Animator()
                var peak: Float = 0
                var last: Float = 0
                for frame in 0...60 {
                    let f = Float(frame) / 60
                    let m = player.sample(
                        name, phase: f, short: short, point: [48, 43], rubbing: false, now: Double(frame) / 60,
                        gesture: variant)!
                    var b = matrices(m.pose, short)
                    m.placePaw(&b, short: short, angle: 0.29)
                    check(b[26].columns.3.x.isFinite, "articulation au poignet")
                    peak = max(peak, m.extent)
                    last = m.extent
                }
                check(peak > 0.94 && last < 0.01, "frappe puis retour de la patte")
            }
        }
    }
    var asking = Cat(dock)
    asking.needs.water = 0.12
    asking.life = 30
    asking.decide()
    check(asking.action == .request && asking.nextRequest > 400, "demande occasionnelle si la soif augmente")
    var familiar = Cat(dock)
    let baseline = familiar
    familiar.order(.food)
    check(
        familiar.serving != nil && familiar.needs.food == baseline.needs.food,
        "pas de satiété avant la première bouchée")
    for _ in 0..<450 where familiar.busy { familiar.update(1 / 60) }
    check(!familiar.busy && familiar.needs.food > 0.98 && familiar.needs.water < 0.65, "repas complet")
    familiar.order(.water)
    for _ in 0..<450 where familiar.busy { familiar.update(1 / 60) }
    check(familiar.needs.water > 0.98 && familiar.needs.memory.count == 2, "eau et repas séparés")
    familiar.order(.mint)
    for _ in 0..<780 where familiar.busy { familiar.update(1 / 60) }
    familiar.order(.mint)
    check(!familiar.busy && familiar.needs.cooldown > 0, "pause après la cataire")
    var interrupted = Cat(dock)
    interrupted.order(.food)
    interrupted.update(0.2)
    interrupted.clearPlans()
    interrupted.begin(.held)
    check(interrupted.needs.food <= 0.55 && interrupted.needs.memory.count == 0, "repas interrompu")
    var learns = Cat(dock)
    for _ in 0..<7 {
        learns.stroke(.head, force: 0.6)
        learns.stimulation = 0
        learns.begin(.idle, for: 1)
    }
    let suite = "test.praline." + UUID().uuidString
    let store = UserDefaults(suiteName: suite)!
    defer { store.removePersistentDomain(forName: suite) }
    learns.saveDiary("Roux", paused: false, at: 1, store: store)
    var trained = Cat(dock)
    var unknown = Cat(dock)
    trained.restoreDiary("Roux", at: 901, store: store)
    unknown.restoreDiary("Maine", at: 901, store: store)
    check(
        trained.needs.water < learns.needs.water && trained.needs.memory.count == 7 && unknown.needs.memory.count == 0,
        "mémoire individuelle et temps hors ligne")
    trained.trust = unknown.trust
    trained.energy = unknown.energy
    trained.stroke(.head)
    unknown.stroke(.head)
    check(
        trained.duration > unknown.duration + 0.12 && trained.stimulation < unknown.stimulation,
        "même geste, réaction apprise après redémarrage")
    print("Caresse avant et après apprentissage", unknown.duration, trained.duration)
    var chase = Cat(dock)
    let target = CGPoint(x: chase.pos.x + 45, y: chase.pos.y + 45)
    chase.respond(to: target)
    let slow = chase.duration
    for _ in 0..<5 {
        chase.strike(target)
        chase.pawContact = true
        chase.update(chase.duration + 0.01)
    }
    chase.respond(to: target)
    check(chase.needs.memory.contacts == 5 && chase.duration < slow, "la réussite encourage la poursuite")
    for kind in Treat.allCases {
        for i in 0..<(kind == .mint ? 1 : 13) {
            check(
                Bundle.main.url(
                    forResource: kind.rawValue + "-" + String(i), withExtension: "png", subdirectory: "Jouets") != nil,
                "gamelles et cataire")
        }
    }
    var motion = Animator()
    var hits = [Float]()
    for y: Float in [18, 43, 60] {
        let m = motion.sample("swat", phase: 0.42, short: true, point: [53, y], rubbing: false, now: 1)!
        var transforms = matrices(m.pose, true)
        motion = Animator()
        m.placePaw(&transforms, short: true, angle: 0.29)
        let fingertip = transforms[26] * Vector(-0.057, 0.026, 0.405, 1)
        hits.append(fingertip.y * 112)
    }
    print("Cibles à 18, 43 et 60 points, hauteurs de patte", hits)
    check(hits[2] > hits[1] + 7 && hits[1] > hits[0] + 7, "visée à trois hauteurs")
    for coat in [Coat.ginger, Coat.maine] {
        var pet = Cat(dock)
        var animator = Animator()
        let toy = CGPoint(x: pet.pos.x + 42, y: pet.pos.y + 15)
        pet.strike(toy)
        var nearest = CGFloat.infinity
        for n in 0..<42 {
            let frame = pet.frame
            let motion = animator.sample(
                frame.0, phase: Float(frame.1), short: !coat.long, point: [42, 15], rubbing: false, now: Double(n) / 60)
            autoreleasepool {
                _ = render(frame.0, Float(frame.1), style: coat, motion: motion) { pad in
                    nearest = min(nearest, hypot(pad.x - 42, pad.y - 15))
                }
            }
            pet.update(1 / 60)
        }
        print(coat.title, "distance minimale patte–centre de la pelote", nearest)
        check(nearest < 15, "contact géométrique de la patte avec la pelote")
    }
    let assets = Bundle.main.resourceURL!.appendingPathComponent("Frames")
    check(Set(Coat.allCases.map(\.id)).count == Coat.allCases.count, "identifiants distincts")
    let catalog = Coat.allCases
    for testCoat in catalog.filter({ ["SIA", "PER", "SPH", "MAN", "MCP"].contains($0.id) }) {
        for clip in clips.keys {
            autoreleasepool {
                let frame = render(clip, 0.53, style: testCoat)
                check(frame.pixelsWide == 576 && frame.hasAlpha, "variantes animées")
            }
        }
    }
    for breed in Coat.allCases {
        let thumbnail = Bundle.main.resourceURL!.appendingPathComponent("Portraits/" + breed.rawValue + ".png")
        check(FileManager.default.fileExists(atPath: thumbnail.path), "portrait " + breed.title)
        if !breed.baked {
            autoreleasepool {
                let frame = render("walk", 0.31, style: breed)
                check(frame.pixelsWide == 576 && frame.hasAlpha, "rendu temps réel " + breed.title)
            }
            continue
        }
        let path = assets.appendingPathComponent(breed.rawValue)
        let meta = try! Data(contentsOf: path.appendingPathComponent("clips.json"))
        let counts = try! JSONDecoder().decode([String: Int].self, from: meta)
        for (clip, count) in counts {
            for i in 0..<count {
                autoreleasepool {
                    let file = path.appendingPathComponent("\(clip)-\(i).png")
                    let rep = (try? Data(contentsOf: file)).flatMap { NSBitmapImageRep(data: $0) }
                    check(rep?.pixelsWide == 576 && rep?.pixelsHigh == 432 && rep?.hasAlpha == true, "sprite \(file)")
                }
            }
        }
        print(breed.title, counts.values.reduce(0, +), "images vérifiées")
    }
    let art = Art()
    let img = art.frame("idle", 0.15)
    let rep = img.representations.first as? NSBitmapImageRep
    check((rep?.colorAt(x: 288, y: 281)?.alphaComponent ?? 0) > 0.1, "contact du pointeur avec le dos")
    check((rep?.colorAt(x: 4, y: 5)?.alphaComponent ?? 1) < 0.1, "clics hors du chat")
    print(Coat.allCases.count, "profils vérifiés")
    print("Praline · tests réussis")
}

if CommandLine.arguments.contains("--test") {
    runTests()
    exit(0)
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let delegate = AppDelegate()
app.delegate = delegate
app.run()
