import AppKit

struct Yarn {
    var p: CGPoint
    var vx: CGFloat
    var vy: CGFloat = 0
    var angle: CGFloat = 0
    var radius: CGFloat
    var lastStrike = -1
    var lastBounce = -10.0

    init(cat: Cat) {
        radius = max(11, cat.scale * 15)
        p = CGPoint(x: cat.pos.x + cat.dir * 92 * cat.scale, y: cat.pos.y + radius + 35 * cat.scale)
        vx = -cat.dir * 31 * cat.scale
    }

    var grip: CGPoint?
    var previousTime = 0.0
    var compression: CGFloat = 0
    var swing: CGFloat = 0
    var trail: CGFloat = -1
    var floorGap: CGFloat = 0

    mutating func pickUp(_ cursor: CGPoint, at now: Double) {
        grip = CGPoint(x: p.x - cursor.x, y: p.y - cursor.y)
        previousTime = now
        vx = 0
        vy = 0
    }
    mutating func drag(_ cursor: CGPoint, at now: Double) {
        guard let grip else { return }
        let dt = max(0.005, now - previousTime)
        let next = CGPoint(x: cursor.x + grip.x, y: cursor.y + grip.y)
        let blend = 1 - exp(-40 * dt)
        vx += (clampValue((next.x - p.x) / dt, -1230, 1230) - vx) * blend
        vy += (clampValue((next.y - p.y) / dt, -950, 950) - vy) * blend
        angle -= (next.x - p.x) / radius * 0.42
        p = next
        previousTime = now
    }
    mutating func release(at now: Double) {
        let decay = exp(-max(0, now - previousTime - 0.032) * 21)
        vx *= decay
        vy *= decay
        grip = nil
    }
    mutating func update(cat: Cat, area: CGRect, dt: CGFloat, now: Double, paw: CGPoint?) {
        let scale = cat.scale
        trail += (clampValue(-vx / 93, -1, 1) - trail) * (1 - exp(-dt * 9))
        swing += (clampValue(vy / 375, -1, 1) - swing) * (1 - exp(-dt * 15))
        compression *= exp(-dt * 17)
        if grip != nil {
            floorGap = 60
            return
        }
        if let paw, cat.strikes != lastStrike && [.swat, .catchLow, .reachUp].contains(cat.action),
            hypot(paw.x - p.x, paw.y - p.y) <= radius + 5.0 * scale
        {
            lastStrike = cat.strikes
            lastBounce = now
            let tap = cat.strikes % 3 == 1
            vx = cat.dir * (tap ? 148 : CGFloat.random(in: 310...448)) * scale
            vy = (tap ? 75 : CGFloat.random(in: 170...278)) * scale
            compression = 0.17
        }
        let count = max(1, Int(ceil(dt * 120)))
        let h = dt / CGFloat(count)
        for _ in 0..<count {
            let old = p.y - radius
            vy -= gravityValue * h * 0.63
            p.x += vx * h
            p.y += vy * h
            angle -= vx * h / radius
            let left = area.minX + radius
            let right = area.maxX - radius
            if (p.x < left && vx < 0) || (p.x > right && vx > 0) { vx *= -0.75 }
            p.x = clampValue(p.x, left, right)
            if p.y > area.maxY - radius {
                p.y = area.maxY - radius
                vy = -abs(vy) * 0.46
            }
            var bottom = area.minY
            for r in cat.icons + [cat.floor] where r.minX <= p.x && r.maxX >= p.x && r.maxY <= old + 0.5 {
                bottom = max(bottom, r.maxY)
            }
            if p.y - radius <= bottom && vy < 0 {
                p.y = bottom + radius
                if vy < -84 {
                    compression = min(0.18, -vy / 2450)
                    vy *= -0.42
                } else {
                    vy = 0
                }
                vx = approachSpeed(vx, 0, h, 189 * scale)
            }
            floorGap = max(0, p.y - radius - bottom)
        }
    }
}

// Damped pendulum for the feather. Keep the cord short even on abrupt mouse jumps.
struct Teaser {
    var p: CGPoint?
    var v = CGVector.zero
    var lastStrike = -1
    var pinnedUntil = 0.0
    mutating func advance(anchor: CGPoint, cat: Cat, paw: CGPoint?, now: Double, dt: CGFloat, area: CGRect) -> CGPoint {
        let length = min(65, 40 * cat.scale)
        let end = CGPoint(x: anchor.x, y: anchor.y - length)
        var at = p ?? end
        let h = min(dt, 0.036)
        if let paw, cat.strikes != lastStrike, hypot(paw.x - at.x, paw.y - at.y) < 14 * cat.scale {
            lastStrike = cat.strikes
            pinnedUntil = now + 0.12
        }
        if let paw, now < pinnedUntil {
            at = paw
            v = CGVector(dx: cat.dir * 212 * cat.scale, dy: 96 * cat.scale)
        } else {
            v.dx += ((end.x - at.x) * 128 - v.dx * 9) * h
            v.dy += ((end.y - at.y) * 186 - v.dy * 14) * h
            at.x += v.dx * h
            at.y += v.dy * h
        }
        var x = at.x - anchor.x
        var y = at.y - anchor.y
        let distance = hypot(x, y)
        if distance > length + 13 {
            x /= distance
            y /= distance
            let radial = max(0, v.dx * x + v.dy * y)
            v.dx -= radial * x
            v.dy -= radial * y
            at = CGPoint(x: anchor.x + x * (length + 13), y: anchor.y + y * (length + 13))
        }
        let pad = 12 * cat.scale
        at.x = clampValue(at.x, area.minX + pad, area.maxX - pad)
        at.y = clampValue(at.y, area.minY + pad, area.maxY - pad)
        p = at
        return at
    }
}

final class Voice {
    var enabled = !UserDefaults.standard.bool(forKey: "Muet") {
        didSet {
            UserDefaults.standard.set(!enabled, forKey: "Muet")
            if !enabled { stop() }
        }
    }
    private func cue(_ name: String) -> NSSound? {
        guard let url = Bundle.main.url(forResource: name, withExtension: "wav", subdirectory: "Sons") else {
            return nil
        }
        return NSSound(contentsOf: url, byReference: false)
    }
    lazy var meow = cue("Miaou")
    func supper() {
        if enabled {
            meow?.volume = 0.36
            meow?.play()
        }
    }
    lazy var purr = cue("Ronron")
    lazy var hiss = cue("Feulement")
    func stop() {
        purr?.stop()
        hiss?.stop()
        meow?.stop()
    }
    func play(_ action: Action) {
        guard enabled else { return }
        if action == .recoil {
            purr?.stop()
            hiss?.volume = 0.18
            hiss?.play()
        } else if [.arch, .nuzzle].contains(action), purr?.isPlaying != true {
            purr?.volume = 0.44
            purr?.play()
        } else if [.flick, .belly].contains(action) {
            purr?.stop()
        }
    }
}
