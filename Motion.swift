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
    var opening: Float = 0

    // Solve the near forelimb in the screen plane, rotating the entire distal chain
    // around each joint. A missed swipe stays a miss if the target is out of reach.
    func placePaw(_ world: inout [Matrix], short: Bool, angle: Float) {
        guard let aim, extent > 0 else { return }
        let across = Vector(sin(angle), 0, cos(angle), 0)
        let up = Vector(cos(angle) * sin(0.06), cos(0.06), -sin(angle) * sin(0.06), 0)
        let axis = SIMD3<Float>(-cos(angle) * cos(0.06), sin(0.06), sin(angle) * cos(0.06))
        func project(_ p: Vector) -> SIMD2<Float> {
            SIMD2(simd_dot(across, p) * 112 - 12, simd_dot(up, p) * 112)
        }
        let shoulder = (world[23] * inverse[23].inverse).columns.3
        let elbow = (world[24] * inverse[24].inverse).columns.3
        let tip = short ? Vector(-0.057, 0.026, 0.405, 1) : Vector(-0.065, 0.019, 0.376, 1)
        let paw = world[short ? 26 : 27] * tip
        let s = project(shoulder)
        let e = project(elbow)
        let p = project(paw)
        let target = aim - s
        let a = simd_length(e - s)
        let b = simd_length(p - e)
        let d = min(a + b - 0.18, max(abs(a - b) + 1.2, simd_length(target)))
        guard d > 0.1, a > 0.1, b > 0.1 else { return }
        let bearing = atan2(target.y, target.x)
        let flex = acos(max(-1, min(1, (a * a + d * d - b * b) / (2 * a * d))))
        let upper = bearing - flex
        let fore = atan2(d * sin(bearing) - a * sin(upper), d * cos(bearing) - a * cos(upper))
        func shortest(_ v: Float) -> Float { atan2(sin(v), cos(v)) }
        let shoulderDelta = shortest(upper - atan2(e.y - s.y, e.x - s.x))
        let elbowDelta = shortest(fore - atan2(p.y - e.y, p.x - e.x) - shoulderDelta)
        func rotate(_ point: Vector, _ angle: Float) -> Matrix {
            var m = Matrix(simd_quatf(angle: angle, axis: axis))
            m.columns.3 = point - m * Vector(point.x, point.y, point.z, 0)
            return m
        }
        let pivot = rotate(shoulder, extent * max(-1.25, min(1.25, shoulderDelta)))
        let bend = rotate(elbow, extent * max(-1.44, min(1.44, elbowDelta)))
        world[23] = pivot * world[23]
        for joint in 24...27 { world[joint] = pivot * bend * world[joint] }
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
        now: Double, doubleTap: Bool = false
    ) -> Motion? {
        let dt = Float(max(0.001, min(0.048, now - clock)))
        clock = now
        let changed = name != clip
        if changed {
            let continuous = ["jump", "bound", "land", "sleep", "loaf", "held", "curl", "settle"].contains(clip)
            let skip = continuous || clip == "rebound"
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
        if !tracking && !petting && previous == nil && !["walk", "run", "sprint", "turn"].contains(clip) {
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
        var aim: SIMD2<Float>?
        var extent: Float = 0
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
                let contact: Float = up ? 0.49 : low ? 0.52 : 0.405
                let anticipation = smooth(t * 9) * smooth((0.23 - t) * 8)
                pose.bones[20].turn(0.22 * anticipation)
                pose.bones[19].turn(-0.37 * anticipation)
                let extensionTime = up ? Float(0.26) : 0.145
                extent = smooth((t - extensionTime) / (contact - extensionTime)) * smooth((0.91 - t) / 0.31)
                let ahead = mouse + velocity * max(0, min(0.048, (contact - t) * 0.4))
                if impact == nil && t >= contact { impact = ahead }
                let goal = impact ?? ahead
                let sweep = smooth((t - contact) / 0.3)
                let curl = sin(Float.pi * min(1, sweep))
                aim = SIMD2(
                    max(11, goal.x) - sweep * 10, max(5, goal.y) - sweep * (low ? 3 : 15) + curl * (low ? 2 : 5))
                pose.bones[17].turn(-0.24 * extent + 0.48 * curl)
                if doubleTap && !up {
                    // A second short hook with the raised paw keeps the other leg planted.
                    let hook = smooth((t - 0.60) * 12) * smooth((0.89 - t) * 9)
                    aim! += SIMD2(10, low ? 3 : 12) * hook
                    extent = max(extent, hook * 0.9)
                }
                if up {
                    let alternate = smooth((t - 0.32) * 5.1) * smooth((0.87 - t) * 5)
                    pose.bones[14].turn(-0.5 * alternate)
                    pose.bones[13].turn(0.33 * alternate)
                }
            }
        }
        if petting {
            let fade = smooth(t * 5) * smooth((1 - t) * 4)
            let pace = Float(now.truncatingRemainder(dividingBy: 120)) * 5.1
            let side = tanh((mouse.x - 30) * 0.097)
            let brush = tanh(velocity.x / 55)
            if clip == "nuzzle" || clip == "arch" {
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
        if let previous { pose.enter(from: previous, fraction: f) }
        last = pose
        return Motion(pose: pose, aim: aim, extent: extent, opening: 0)
    }

    mutating func remember(_ clip: String, _ phase: Float, short: Bool) {
        last = posture(clip, phase, short)
    }
}
