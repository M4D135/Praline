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
        radius = cat.scale * 12
        p = CGPoint(x: cat.pos.x + cat.dir * 92 * cat.scale, y: cat.pos.y + radius + 35 * cat.scale)
        vx = -cat.dir * 31 * cat.scale
    }

    mutating func update(cat: Cat, area: CGRect, dt: CGFloat, now: Double) {
        let scale = cat.scale
        let dx = p.x - cat.pos.x
        let dy = p.y - cat.pos.y
        if cat.strikes != lastStrike && [.swat, .catchLow].contains(cat.action),
            cat.elapsed > cat.duration * 0.28, abs(dx) < 87 * scale, abs(dy) < 58 * scale
        {
            lastStrike = cat.strikes
            lastBounce = now
            vx = cat.dir * CGFloat.random(in: 240...430) * scale
            vy = CGFloat.random(in: 170...278) * scale
        }
        let old = p.y - radius
        vy -= gravityValue * dt * 0.63
        p.x += vx * dt
        p.y += vy * dt
        angle -= vx * dt / radius
        if p.x < area.minX + radius || p.x > area.maxX - radius {
            p.x = clampValue(p.x, area.minX + radius, area.maxX - radius)
            vx *= -0.75
        }
        let ledge = cat.icons.filter { $0.minX <= p.x && $0.maxX >= p.x && $0.maxY <= old + 0.5 }.map(\.maxY).max()
        let bottom = max(cat.floor.maxY, ledge ?? cat.floor.maxY)
        if p.y - radius <= bottom && vy < 0 {
            p.y = bottom + radius
            vy = abs(vy) > 85 ? -vy * 0.42 : 0
            vx = approachSpeed(vx, 0, dt, 173 * scale)
        }
    }

    func draw(_ ctx: CGContext) {
        ctx.saveGState()
        ctx.translateBy(x: 72, y: 72)
        ctx.scaleBy(x: radius / 12, y: radius / 12)
        let end = NSBezierPath()
        end.move(to: CGPoint(x: -4, y: -8))
        end.curve(
            to: CGPoint(x: -32, y: -10), controlPoint1: CGPoint(x: -14, y: -18), controlPoint2: CGPoint(x: -25, y: -5))
        NSColor.systemPink.setStroke()
        end.lineWidth = 1.6
        end.stroke()
        ctx.rotate(by: angle)
        let ball = NSBezierPath(ovalIn: CGRect(x: -12, y: -12, width: 24, height: 24))
        NSGradient(colors: [
            NSColor(calibratedRed: 1, green: 0.72, blue: 0.61, alpha: 1), .systemPink,
            NSColor(calibratedRed: 0.43, green: 0.05, blue: 0.17, alpha: 1),
        ])?.draw(in: ball, relativeCenterPosition: CGPoint(x: -0.28, y: 0.45))
        ball.addClip()
        for bundle in 0..<3 {
            ctx.rotate(by: 1.04)
            for i in 0..<6 {
                let x = CGFloat(i) * 1.75 - 7
                let thread = NSBezierPath()
                thread.move(to: CGPoint(x: x - 4, y: -12))
                thread.curve(
                    to: CGPoint(x: x + 5, y: 12), controlPoint1: CGPoint(x: x + 5, y: -6),
                    controlPoint2: CGPoint(x: x + 6, y: 1))
                thread.lineWidth = 1
                NSColor.white.withAlphaComponent(bundle == 2 ? 0.39 : 0.19).setStroke()
                thread.stroke()
            }
        }
        ctx.restoreGState()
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
    lazy var purr = cue("Ronron")
    lazy var hiss = cue("Feulement")
    func stop() {
        purr?.stop()
        hiss?.stop()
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
