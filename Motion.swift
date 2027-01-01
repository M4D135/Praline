import Foundation
import simd

// Local joint rotations keep limb lengths intact through an interrupted gesture.
struct Posture {
    var bones: [Bone]
    var pitch, yaw, tilt: Float
    var offset: Vector = .zero
    var blink: Float = 0
    var ears: Float = 0
    var bodyOffset: Float = 0

    mutating func enter(from old: Posture, fraction: Float) {
        let f = smooth(fraction)
        let lead = smooth(fraction * 1.38)
        pitch = old.pitch + (pitch - old.pitch) * lead
        yaw = old.yaw + (yaw - old.yaw) * lead
        tilt = old.tilt + (tilt - old.tilt) * lead
        offset = old.offset + f * (offset - old.offset)
        blink = old.blink + lead * (blink - old.blink)
        ears = old.ears + lead * (ears - old.ears)
        bodyOffset = old.bodyOffset + f * (bodyOffset - old.bodyOffset)
        for i in bones.indices {
            let delay = i >= 48 && i <= 52 ? Float(52 - i) * 0.064 : 0
            let amount = smooth((fraction - delay) / (1 - delay))
            bones[i].p = old.bones[i].p + amount * (bones[i].p - old.bones[i].p)
            bones[i].q = simd_slerp(old.bones[i].q, bones[i].q, amount)
        }
    }
}

struct Motion {
    var pose: Posture
    var aim: SIMD2<Float>?
    var extent: Float = 0

    var wrist: Float = -0.5
    var opposite: SIMD2<Float>?
    var offWeight: Float = 0

    // Solve to the wrist first. A flexed carpus brings the toes down onto the toy,
    // leaving a reserve of elbow flexion even on a missed strike.
    func placePaw(_ world: inout [Matrix], short: Bool, angle: Float) {
        let view = Projection(angle)
        for side in [23, 17] {
            let near = side == 23
            let mix = near ? extent : offWeight
            guard mix > 0, let goal = near ? aim : opposite else { continue }
            let foot = side + (short ? 3 : 4)
            let tip: Vector =
                near
                ? (short ? [-0.057, 0.026, 0.405, 1] : [-0.065, 0.019, 0.376, 1])
                : (short ? [0.064, 0.025, 0.394, 1] : [0.057, 0.017, 0.352, 1])
            func joint(_ i: Int) -> Vector { (world[i] * inverse[i].inverse).columns.3 }
            let root = joint(side)
            let hinge = joint(side + 1)
            let carpus = joint(side + 2)
            let s = view.xy(root)
            let e = view.xy(hinge)
            let w = view.xy(carpus)
            let pad = view.xy(world[foot] * tip)
            let a = simd_distance(s, e)
            let b = simd_distance(e, w)
            guard a > 1, b > 1 else { continue }
            let palm = near ? wrist : -0.84
            let target = goal - s - SIMD2(cos(palm), sin(palm)) * simd_distance(w, pad)
            let d = min((a + b) * 0.932, max(abs(a - b) + 1.4, simd_length(target)))
            func heading(_ v: SIMD2<Float>) -> Float { atan2(v.y, v.x) }
            let direction = heading(target)
            let flex = acos(max(-1, min(1, (a * a + d * d - b * b) / (2 * a * d))))
            let upper = direction - flex
            let lower = atan2(d * sin(direction) - a * sin(upper), d * cos(direction) - a * cos(upper))
            func wrap(_ r: Float) -> Float { atan2(sin(r), cos(r)) }
            let shoulder = wrap(upper - heading(e - s))
            let elbow = wrap(lower - heading(w - e) - shoulder)
            let previousPalm = heading(pad - w) + elbow + shoulder
            let curl = max(-1.64, min(1.64, wrap(palm - previousPalm)))
            let pivot = view.around(root, shoulder * mix)
            let bend = pivot * view.around(hinge, elbow * mix)
            let hook = bend * view.around(carpus, curl * mix)
            world[side] = pivot * world[side]
            world[side + 1] = bend * world[side + 1]
            for i in (side + 2)...(side + 4) { world[i] = hook * world[i] }
        }
    }
}

struct Projection {
    let right, up: Vector
    let axis: SIMD3<Float>
    init(_ angle: Float) {
        right = [sin(angle), 0, cos(angle), 0]
        up = [cos(angle) * sin(0.06), cos(0.06), -sin(angle) * sin(0.06), 0]
        axis = [-cos(angle) * cos(0.06), sin(0.06), sin(angle) * cos(0.06)]
    }
    func xy(_ p: Vector) -> SIMD2<Float> { [simd_dot(right, p) * 112 - 12, simd_dot(up, p) * 112] }
    func around(_ p: Vector, _ angle: Float) -> Matrix {
        var m = Matrix(simd_quatf(angle: angle, axis: axis))
        m.columns.3 = p - m * Vector(p.x, p.y, p.z, 0)
        return m
    }

}

enum Gesture: CaseIterable {
    case scoop, hook, double, pat, wait
    var rate: CGFloat {
        switch self {
        case .scoop: return 1
        case .hook: return 1.09
        case .double: return 1.31
        case .pat: return 0.84
        case .wait: return 1.24
        }
    }
}

struct Animator {
    private var last: Posture?
    private var previous: Posture?
    private var name = ""
    private var started = 0.0
    private var duration = 0.0
    private var clock = 0.0
    private var mouse = SIMD2<Float>(48, 44)
    private var velocity = SIMD2<Float>.zero
    private var impact: SIMD2<Float>?
    private var touch: Float = 0

    mutating func sample(
        _ clip: String, phase t: Float, short: Bool, point: SIMD2<Float>, rubbing: Bool,
        now: Double, gesture: Gesture = .scoop, slope: Float = 0, spring: Float = 0
    ) -> Motion? {
        let dt = Float(max(0.001, min(0.048, now - clock)))
        clock = now
        let changed = name != clip
        if changed {
            let continuous = ["jump", "bound", "land", "sleep", "loaf", "held", "curl", "settle", "wriggle"].contains(
                clip)
            let skip = continuous || clip == "rebound" || name == "turn" || clip == "turn"
            previous = skip ? nil : last
            duration =
                clip == "launch" ? 0.11 : clip == "fall" ? 0.138 : clip == "swat" || clip == "catch" ? 0.095 : 0.192
            started = now
            name = clip
            impact = nil
        }
        let tracking = ["look", "focus", "stalk", "swat", "catch", "reach"].contains(clip)
        let petting = ["arch", "nuzzle", "belly", "recoil", "flick"].contains(clip)
        let f = Float((now - started) / max(0.01, duration))
        if f >= 1 { previous = nil }
        if !tracking && !petting && previous == nil
            && ![
                "walk", "run", "sprint", "turn", "launch", "jump", "bound", "land", "eat", "drink", "eager", "wriggle",
            ].contains(clip)
        {
            last = nil
            return nil
        }
        let clamped = simd_clamp(point, SIMD2(-85, -20), SIMD2(165, 160))
        if changed && (tracking || petting) {
            velocity = .zero
            mouse = clamped
        }
        let old = mouse
        mouse += (clamped - mouse) * (1 - exp(-dt * (tracking ? 26 : 18)))
        velocity += ((mouse - old) / dt - velocity) * (1 - exp(-dt * 12))
        velocity = simd_clamp(velocity, SIMD2(repeating: -235), SIMD2(repeating: 235))
        touch += ((rubbing ? 1 : 0) - touch) * (1 - exp(-dt * 10))
        var pose = posture(clip, t, short)
        if ["launch", "bound", "jump", "land"].contains(clip) {
            // Aim first, then raise the front half ahead of the push through the hocks.
            let load = clip == "launch" ? smooth((t - 0.09) / 0.42) * smooth((1 - t) / 0.31) : 0
            let lift = clip == "launch" ? smooth((t - 0.69) / 0.31) : clip == "land" ? 0 : smooth((0.93 - t) / 0.72)
            let settle = clip == "land" ? smooth(t / 0.28) * smooth((1 - t) / 0.72) : 0
            pose.pitch -= slope * (0.39 * load - 0.13 * lift)
            pose.yaw += load * 0.065
            pose.bones[54].turn(-0.19 * slope * lift)
            pose.bones[47].turn(0.073 * spring * settle)
            pose.bones[52].turn((spring * 0.21 - 0.095) * (lift + load))
            pose.bones[51].turn(0.13 * load * sin(t * 13), [0, 1, 0])
            pose.ears = 0.32 * lift
            pose.blink = 0.68 * settle
            pose.tilt = 0.066 * load * (gesture == .hook ? -1 : 1)
        }
        var aim: SIMD2<Float>?
        var extent: Float = 0
        var wrist: Float = -0.72
        var opposite: SIMD2<Float>?
        var offWeight: Float = 0
        if tracking {
            let e = clip == "look" || clip == "stalk" ? Float(1) : smooth(t * 7) * smooth((1 - t) * 5)
            let headY: Float = clip == "reach" ? 89 : clip == "stalk" ? 45 : 56
            let slope = atan2(headY - mouse.y, max(24, abs(mouse.x - 27)))
            pose.pitch += (min(0.66, max(-0.64, slope * 0.68)) - pose.pitch) * 0.72 * e
            pose.yaw += (-1.24 + 0.93 * smooth((mouse.x - 12) / 66) - pose.yaw) * e * 0.82
            if clip == "reach" {
                // Compensate for the upright torso, so the nose still points at the toy.
                let upright = smooth(t * 4) * smooth((1 - t) * 4)
                pose.pitch += upright * 0.63
                pose.offset.y -= upright * (short ? 0.043 : 0.01)
                pose.offset.z += upright * (short ? 0.033 : 0.005)
                pose.yaw += upright * 0.40
            }
            pose.tilt += 0.11 * e * min(1, max(-1, velocity.x / 120))
            pose.bones[49].turn(sin(t * 11.1) * 0.19 * e, [0, 1, 0])
            if ["swat", "catch", "reach"].contains(clip) {
                let up = clip == "reach"
                let low = clip == "catch"
                let second = gesture == .double
                let contact: Float = up ? 0.465 : second ? 0.36 : low ? 0.51 : gesture == .wait ? 0.57 : 0.42
                let windup = smooth(t / (contact - 0.09))
                let drive = smooth((t - contact + 0.147) / 0.147)
                let rake = smooth((t - contact) / 0.18)
                let back = smooth((t - contact - 0.084) / 0.209)
                let repeatTap = second ? smooth((t - 0.52) / 0.116) * smooth((0.79 - t) / 0.154) : 0
                let active = max(drive * (1 - rake), repeatTap)
                let incoming = mouse + velocity * max(0, min(0.044, (contact - t) * 0.31))
                if impact == nil && t >= contact { impact = incoming }
                let goal = impact ?? incoming
                let baseY: Float = up ? 69 : low ? 10 : 24
                let tucked = SIMD2<Float>(up ? 34 : 34, baseY + (gesture == .hook ? 5 : 0))
                let high: Float = up ? 110 : low ? 24 : 56
                let target = SIMD2<Float>(max(26, min(61, goal.x)), max(up ? 58 : 6, min(high, goal.y)))
                let scoop = gesture == .hook ? Float(10) : low ? 4 : 7
                var at = tucked + (target - tucked) * drive
                if gesture == .pat {
                    at.x += 3 * active
                    at.y -= 4 * active
                }
                if gesture == .hook { at.x -= 6 * sin(.pi * drive) }
                at.y += scoop * sin(.pi * drive)
                at.x -= (gesture == .hook ? 16 : 9) * rake
                at.y -= (low ? 3 : up ? 19 : 12) * rake
                at += (tucked - at) * back
                at += (target - at) * repeatTap
                aim = at
                let release: Float = second ? 0.93 : min(0.96, contact + 0.411)
                extent = smooth(t / (up ? 0.28 : 0.235)) * smooth((release - t) / 0.17)
                wrist = -1.04 + active * (low ? 0.72 : 0.74) - 0.24 * rake * (1 - back)
                pose.bones[47].turn(0.085 * windup * (1 - back) - 0.141 * active)
                pose.bones[46].p.z += active * 0.021
                pose.bones[52].turn(0.24 * windup * (1 - back), [0, 1, 0])
                pose.tilt += (gesture == .hook ? -0.22 : 0.105) * extent
                if up {
                    let close = smooth((t - 0.38) / 0.18) * smooth((0.73 - t) / 0.19)
                    offWeight = smooth(t / 0.29) * smooth((0.94 - t) / 0.25)
                    opposite = [41 + 7 * close, 65 + min(20, max(0, target.y - 65)) * close]
                }
            }
        }
        if petting {
            let fade = smooth(t * 5) * smooth((1 - t) * 4)
            let pace = Float(now.truncatingRemainder(dividingBy: 120)) * 5.1
            let side = tanh((mouse.x - 30) * 0.097)
            let brush = tanh(velocity.x / 55)
            if clip == "nuzzle" || clip == "arch" {
                let lean = smooth(t * 5) * smooth((1 - t) * 4)
                switch gesture {
                case .hook:
                    pose.tilt -= lean * 0.21
                    pose.offset.z += 0.017 * lean
                case .double: pose.pitch -= lean * (0.14 + 0.116 * sin(t * 12))
                case .wait:
                    pose.yaw += lean * 0.31
                    pose.offset.y -= 0.016 * lean
                case .pat:
                    pose.offset.y += 0.019 * lean
                    pose.pitch -= 0.18 * lean
                case .scoop: break
                }
                let jaw = smooth((55 - mouse.y) / 17) * smooth((mouse.x - 12) / 15)
                let ear = smooth((mouse.y - 57) / 16)
                let press = fade * (0.62 + 0.38 * touch)
                pose.tilt += press * (-0.19 * side + 0.11 * brush)
                pose.yaw += press * (0.24 * side + 0.11 * brush)
                pose.pitch += press * (-0.27 * jaw + 0.15 * ear + 0.047 * sin(pace))
                pose.offset.y += press * (0.007 + 0.006 * sin(pace))
                pose.offset.z += press * 0.016 * side
                pose.blink = fade * (0.95 + 0.04 * cos(pace))
                pose.ears = ear * fade * (0.30 + 0.12 * cos(pace))
                let spine = exp(-pow((mouse.x - 1) / 26, 2)) * press
                pose.bones[46].p.y += spine * 0.007
                pose.bones[47].turn(-0.031 * spine)
                pose.bones[46].turn(0.038 * spine)
                pose.bones[52].turn(0.15 * spine, [0, 1, 0])
                pose.bones[49].turn(0.24 * sin(pace - 1.6) * fade, [0, 1, 0])
                // Weight shifts between the two forefeet as the cat kneads.
                for i in [14, 20] {
                    let flex = max(0, (i == 14 ? 1 : -1) * sin(1.67 * pace)) * press
                    pose.bones[i].turn(-0.16 * flex)
                    pose.bones[i - 1].turn(0.36 * flex)
                    pose.bones[i - 2].turn(-0.28 * flex)
                }
            } else {
                pose.ears = fade
                pose.tilt -= fade * 0.16
                pose.bones[49].turn(0.54 * fade * sin(t * 16.5 - 1.8))
            }
        }
        if clip == "recoil" {
            let hit = smooth((t - 0.165) / 0.126)
            let pull = smooth((t - 0.298) / 0.225)
            if impact == nil { impact = mouse }
            let y = max(22, min(51, (impact ?? mouse).y))
            extent = smooth(t / 0.15) * smooth((0.70 - t) / 0.217)
            let apex: Float = gesture == .hook ? 14 : 9
            aim = [29 + 25 * hit - 24 * pull, 24 + (y - 24) * hit + apex * sin(.pi * hit) - 16 * pull]
            wrist = -1.28 + 0.94 * hit * (1 - pull)
            pose.blink = 0.29 * extent
            pose.yaw = max(-1.28, pose.yaw)
        }
        if let previous { pose.enter(from: previous, fraction: f) }
        last = pose
        return Motion(pose: pose, aim: aim, extent: extent, wrist: wrist, opposite: opposite, offWeight: offWeight)
    }

    mutating func remember(_ clip: String, _ phase: Float, short: Bool) {
        last = posture(clip, phase, short)
    }
}

// Footprints are expressed in the same point units as Cat.distance. During
// stance each loaded toe travels exactly one point back per point of travel.
enum Gait {
    static func stride(_ name: String) -> Float {
        switch name {
        case "walk": return 60
        case "stalk": return 54
        case "run": return 144
        default: return 153
        }
    }
    static func pads(_ short: Bool) -> [(Int, Vector)] {
        if short {
            return [
                (5, [0.081, 0.004, -0.072, 1]), (10, [-0.077, 0.009, -0.024, 1]),
                (20, [0.064, 0.007, 0.385, 1]), (26, [-0.059, 0.009, 0.394, 1]),
            ]
        }
        return [
            (6, [0.078, 0.005, -0.094, 1]), (11, [-0.096, 0.008, -0.023, 1]),
            (21, [0.059, 0.007, 0.348, 1]), (27, [-0.065, 0.009, 0.366, 1]),
        ]
    }
    static func place(_ bones: inout [Matrix], _ name: String, _ t: Float, _ short: Bool, _ angle: Float, _ mix: Float)
    {
        let moving = name == "walk" || name == "stalk"
        guard moving || name == "run" || name == "sprint" else { return }
        let view = Projection(angle)
        let step = stride(name)
        let contacts: [Float] = moving ? [0.52, 0.02, 0.715, 0.215] : [0.42, 0.566, 0.056, 0.87]
        let centre: [Float] = moving ? [-12, -16, 28, 24] : [-9, -13, 27, 24]
        for (index, pair) in pads(short).enumerated() {
            let (i, tip) = pair
            let toe = short ? i : i - 1
            let front = index >= 2
            let q = t - contacts[index]
            let f = q - floor(q)
            let duty: Float = moving ? (name == "stalk" ? 0.695 : front ? 0.635 : 0.61) : (front ? 0.236 : 0.249)
            let swing = max(0, (f - duty) / (1 - duty))
            let lift = sin(.pi * swing)
            let height: Float = moving ? (name == "stalk" ? 4.3 : front ? 7.3 : 6.4) : 22
            let peak = height * lift * lift * (1 + 0.29 * cos(.pi * swing))
            let planted: Float = index % 2 == 0 ? 1.17 : 0.36
            let x = centre[index] + 4.5 + step * (duty / 2 - f + smooth(swing))
            let target = SIMD2<Float>(x, planted + peak)
            let influence = moving ? mix : mix * smooth(1 - min(swing, 1 - swing) * 5.2)
            let pivot = (bones[toe] * inverse[toe].inverse).columns.3
            let pad = view.xy(bones[i] * tip)
            let axis = pad - view.xy(pivot)
            let slope: Float = (front ? -0.94 : -0.70) - (front ? 0.74 : 0.51) * lift
            let delta = max(-0.67, min(0.67, slope - atan2(axis.y, axis.x)))
            let flex = view.around(pivot, delta * influence)
            for k in toe...toe + 1 { bones[k] = flex * bones[k] }
            let offset = (target - view.xy(bones[i] * tip)) * (influence / 112)
            let shift = view.right * offset.x + view.up * offset.y
            let weight: [Float] = [0.072, 0.34, 0.78, 1, 1]
            for k in 0...4 { bones[toe - 3 + k].columns.3 += shift * weight[k] }
        }
    }
}
