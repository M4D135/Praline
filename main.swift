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
enum TouchGesture {
    case waiting, lifting, stroke, carry
    mutating func move(x: CGFloat, y: CGFloat, after seconds: Double) {
        if self == .waiting {
            guard hypot(x, y) >= 3 else { return }
            self = seconds >= 0.42 && y > abs(x) * 1.24 ? .lifting : .stroke
        }
        if self == .lifting {
            if y < 1 || abs(x) > max(5, y * 0.82) { self = .stroke } else if y >= 16 { self = .carry }
        }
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
        ctx.scaleBy(x: bounds.width / 192, y: bounds.height / 144)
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
    }

    override func mouseDragged(with event: NSEvent) {
        guard let press, let c = controller, let lastTouch else { return }
        let p = NSEvent.mouseLocation
        let scale = c.cat.scale
        travel += hypot(p.x - lastTouch.x, p.y - lastTouch.y) / scale
        self.lastTouch = p
        let wasStroking = stroking
        gesture.move(x: (p.x - press.x) / scale, y: (p.y - press.y) / scale, after: event.timestamp - pressedAt)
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
        controller?.menu(from: self)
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
    let popover = NSPopover()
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
        let size = UserDefaults.standard.double(forKey: "Taille")
        cat.scale = size > 1 ? 1.6 : size > 0 && size < 1 ? 0.6 : 1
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

    var moods: [String: (CGFloat, CGFloat)] = [:]
    func changeCoat(_ next: Coat) {
        let current = view.art.coat
        moods[current.rawValue] = (cat.trust, cat.stimulation)
        voice.stop()
        view.art.coat = next
        let saved = moods[next.rawValue] ?? (0.3, 0)
        cat.trust = saved.0
        cat.stimulation = saved.1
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
        let (clip, phase, direction) = cat.frame
        let aim = playTarget ?? (cat.action == .focus ? cat.hunt : nil) ?? NSEvent.mouseLocation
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
        let origin = panelOrigin(pos: cat.pos, scale: s)
        let frame = CGRect(
            x: (origin.x * screen.backingScaleFactor).rounded() / screen.backingScaleFactor,
            y: (origin.y * screen.backingScaleFactor).rounded() / screen.backingScaleFactor, width: (192 * s).rounded(),
            height: (144 * s).rounded())
        if panel.frame != frame { panel.setFrame(frame, display: false) }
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
                if r.intersects(screen.frame), !blocked.contains(where: { $0.intersects(screen.frame) }),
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
        pressed = down
        if !paused && view.press == nil && !popover.isShown {
            if now >= nextCheck {
                refresh()
                nextCheck = now + (down ? 0.15 : 0.44)
            }
            if desktop.enabled && now >= nextRead && !down {
                scan()
                nextRead = now + 15
            }
            play(p, now: now, dt: dt, down: down)
            cat.update(dt)
        } else if !paused && view.stroking && view.press != nil && cat.action != .held {
            cat.update(dt)
            if [.arch, .nuzzle].contains(cat.action), cat.elapsed > cat.duration * 0.68, now - lastPet < 0.44 {
                cat.elapsed = cat.duration * 0.68
            }
        } else if cat.action == .held {
            cat.elapsed += dt
            if !down {
                view.press = nil
                cat.drop(at: p)
            }
        }
        mouse = p
        if !paused && !popover.isShown { display() }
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
        guard !paused, cat.onFeet, cat.action != .recoil else { return }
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
                nextPlay = now + (toy == .none ? 2.4 : (toy == .yarn ? 1.05 : 0.80) / cat.playfulness)
                nextChase = now + Double.random(in: 13...28) / cat.playfulness
            } else if distance < 106 && dy > -14 * cat.scale && dy < 101 * cat.scale && abs(dx) > 17 * cat.scale {
                if cat.action == .look || distance < 55 { cat.strike(p) } else { cat.respond(to: p) }
                nextPlay = now + Double.random(in: 1.9...3.1)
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
    @objc func menuFromBar() { if let button = item.button { menu(from: button) } }
    func menu(from host: NSView) {
        if popover.isShown {
            popover.performClose(nil)
            return
        }
        effect.orderOut(nil)
        popover.behavior = .transient
        popover.contentViewController = NSHostingController(rootView: Controls(self))
        let edge: NSRectEdge = host !== view ? .minY : cat.pos.y < screen.frame.midY ? .maxY : .minY
        popover.show(relativeTo: host.bounds, of: host, preferredEdge: edge)
    }
    func resize(_ value: Int) {
        cat.scale = CGFloat(value) / 100
        UserDefaults.standard.set(cat.scale, forKey: "Taille")
        if cat.onFeet { cat.pos.x = cat.safeX(cat.pos.x, on: cat.ground) }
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
        popover.performClose(nil)
        screen = NSScreen.screens.first(where: { $0.frame.contains(NSEvent.mouseLocation) }) ?? screen
        let scale = cat.scale
        cat = Cat(Self.dock(screen), ceiling: screen.visibleFrame.maxY)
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
    advance(2)
    check(c.ground == rows[0] && c.dir == -1, "demi-tour et saut sur une rangée")
    c.reach(rows[1])
    advance(2)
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
    for _ in 0..<260 {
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
    for scale in [0.6, 1, 1.6] {
        var neck = TouchGesture.waiting
        neck.move(x: 0, y: 4, after: 0.1)
        neck.move(x: 0, y: 38, after: 0.9)
        check(neck == .stroke, "une caresse verticale au cou reste une caresse")
        var lift = TouchGesture.waiting
        lift.move(x: 1, y: 1, after: 0.34)
        lift.move(x: 1, y: 6, after: 0.46)
        lift.move(x: 2, y: 18, after: 0.51)
        check(lift == .carry, "prendre après un maintien immobile")
        var down = TouchGesture.waiting
        down.move(x: 0, y: -27, after: 0.74)
        check(down == .stroke, "caresse descendante")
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
            for _ in 0..<150 {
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
