import Accelerate
// FERRO Metal renderer. Both the offline and the live paths use the same poses and materials.
import AppKit
import MetalKit
import simd

typealias JSON = [String: Any]
typealias Vector = SIMD4<Float>
typealias Matrix = simd_float4x4
#if BAKE
    let models = URL(fileURLWithPath: "work")
    let live = CommandLine.arguments.contains("--album")
#else
    let models = Bundle.main.resourceURL!.appendingPathComponent("Models")
    let live = true
#endif
let file = try! Data(contentsOf: models.appendingPathComponent("cat.glb"), options: .mappedIfSafe)
let length = file.withUnsafeBytes { Int($0.load(fromByteOffset: 12, as: UInt32.self)) }
let scene = try! JSONSerialization.jsonObject(with: file[20..<(20 + length)]) as! JSON
let views = scene["bufferViews"] as! [JSON]
let access = scene["accessors"] as! [JSON]
let nodes = scene["nodes"] as! [JSON]
let skin = (scene["skins"] as! [JSON])[0]
let joints = skin["joints"] as! [Int]
func block(_ view: Int) -> Data {
    let v = views[view]
    let start = 28 + length + (v["byteOffset"] as? Int ?? 0)
    return file.subdata(in: start..<(start + (v["byteLength"] as! Int)))
}
let inverse = block(5).withUnsafeBytes { Array($0.bindMemory(to: Matrix.self)) }
let floats = block(6).withUnsafeBytes { Array($0.bindMemory(to: Float.self)) }
func offset(_ index: Int) -> Int { (access[index]["byteOffset"] as? Int ?? 0) / 4 }

struct Bone {
    var p = Vector(0, 0, 0, 1)
    var q = simd_quatf(ix: 0, iy: 0, iz: 0, r: 1)
    mutating func turn(_ angle: Float, _ axis: SIMD3<Float> = [1, 0, 0]) {
        q = simd_quatf(angle: angle, axis: axis) * q
    }
}

func pose(_ name: String, _ t: Float) -> [Bone] {
    let animation = (scene["animations"] as! [JSON]).first { $0["name"] as? String == name }!
    var bones = Array(repeating: Bone(), count: joints.count)
    let samplers = animation["samplers"] as! [JSON]
    for channel in animation["channels"] as! [JSON] {
        let target = channel["target"] as! JSON
        let node = target["node"] as! Int
        let path = target["path"] as! String
        if path == "scale" { continue }
        let sampler = samplers[channel["sampler"] as! Int]
        let input = sampler["input"] as! Int
        let start = offset(input)
        let end = start + (access[input]["count"] as! Int) - 1
        let time = floats[end] * min(1, max(0, t))
        var i = start
        while i + 1 < end, floats[i + 1] < time { i += 1 }
        let s = (time - floats[i]) / (floats[i + 1] - floats[i])
        let rotation = path == "rotation"
        let stride = rotation ? 4 : 3
        let j = offset(sampler["output"] as! Int) + (i - start) * stride
        func value(_ k: Int) -> Vector {
            Vector(floats[k], floats[k + 1], floats[k + 2], rotation ? floats[k + 3] : 1)
        }
        let a = value(j)
        let b = value(j + stride)
        if rotation {
            bones[node].q = simd_slerp(simd_quatf(vector: a), simd_quatf(vector: b), s)
        } else {
            bones[node].p = a + s * (b - a)
        }
    }
    return bones
}

let baseStyle: Coat = CommandLine.arguments.contains("--roux") ? .ginger : .maine
let breed = baseStyle.rawValue
func smooth(_ x: Float) -> Float {
    let v = min(1, max(0, x))
    return v * v * (3 - 2 * v)
}
func blend(_ a: [Bone], _ b: [Bone], _ f: Float) -> [Bone] {
    zip(a, b).map { Bone(p: $0.p + f * ($1.p - $0.p), q: simd_slerp($0.q, $1.q, f)) }
}

func crouch(_ bones: inout [Bone], _ f: Float) {
    for hip in [4, 9] {
        bones[hip].turn(-0.55 * f)
        bones[hip - 1].turn(1.13 * f)
        bones[hip - 2].turn(-0.9 * f)
    }
    for shoulder in [14, 20] {
        bones[shoulder].turn(0.52 * f)
        bones[shoulder - 1].turn(-1.07 * f)
        bones[shoulder - 2].turn(0.6 * f)
    }
    bones[47].turn(0.15 * f)
    bones[42].turn(-0.18 * f)
}

func posture(_ clip: String, _ t: Float, _ shortHair: Bool) -> Posture {
    var bones: [Bone]
    var pitch: Float = 0.13
    var yaw: Float = shortHair ? -1.02 : -1.15
    switch clip {
    case "settle", "loaf":
        let f = clip == "settle" ? smooth(t) : 1
        let cycle = clip == "settle" ? Float(0) : 2 * Float.pi * t
        bones = pose("idle", 0)
        let fold = clip == "settle" ? smooth((t - 0.16) * 1.25) : 1
        let chin = clip == "settle" ? smooth((t - 0.42) / 0.58) : 1
        for hip in [4, 9] {
            bones[hip].turn(-0.694 * f)
            bones[hip - 1].turn(1.435 * f)
            bones[hip - 2].turn(-1.72 * f)
            bones[hip - 3].turn(0.54 * f)
        }
        // Elbows stay behind the wrists. Both forepaws reach out under the muzzle.
        for shoulder in [14, 20] {
            let lead: Float = shoulder == 20 ? 0.09 : -0.06
            bones[shoulder].turn((0.23 + lead) * fold)
            bones[shoulder - 1].turn((-1.37 - lead) * fold)
            bones[shoulder - 2].turn(-0.04 * fold)
            bones[shoulder - 3].turn(0.72 * fold)
        }
        bones[47].turn(0.04 * fold)
        bones[43].p.y -= (shortHair ? 0.011 : 0.034) * fold
        bones[46].p.y += 0.005 * sin(cycle)
        bones[52].turn(0.83 - 1.42 * f)
        bones[51].turn(0.32 - 0.33 * fold)
        bones[52].turn(-0.63 * f, [0, 1, 0])
        bones[51].turn(-0.74 * fold, [0, 1, 0])
        bones[50].turn(-0.69 * fold, [0, 1, 0])
        pitch += (0.18 + 0.027 * sin(cycle)) * chin
        yaw += 0.41 * fold
    case "sprint", "run", "walk", "stalk":
        bones = pose(clip == "stalk" ? "walk" : clip == "sprint" ? "run" : clip, t)
        pitch = 0.15
        yaw = shortHair ? -0.43 : -0.62
        let beat = 2 * Float.pi * t
        if clip == "run" || clip == "sprint" {
            let gather = 0.5 - 0.5 * cos(beat)
            bones[47].turn(-0.15 + 0.38 * gather)
            bones[42].turn(-0.04 + 0.17 * gather)
            bones[52].turn(-0.54 + 0.17 * sin(beat - 0.7))
            bones[51].turn(-0.09)
            for i in [14, 20] { bones[i].turn(-0.23 + 0.23 * gather) }
            for i in [4, 9] { bones[i].turn(0.13 - 0.22 * gather) }
            pitch -= 0.16 + 0.23 * gather
            if clip == "sprint" {
                bones[47].turn(0.26 * gather - 0.13)
                bones[42].turn(-0.12 * gather)
                bones[52].turn(-0.43 + 0.22 * sin(beat - 0.2))
                bones[51].turn(0.34 * sin(beat - 1.1))
                for i in [14, 20] { bones[i].turn(-0.34 * (1 - gather)) }
                for i in [4, 9] { bones[i].turn(0.31 * (1 - gather)) }
                yaw += 0.24
            }
        } else {
            bones[52].turn(0.18 + 0.13 * sin(beat - 0.5))
            bones[51].turn(0.14)
            bones[49].turn(-0.3 + 0.16 * sin(beat))
            bones[42].turn(0.048 * sin(beat * 2))
            pitch -= 0.048 * sin(beat * 2)
        }
        if clip == "stalk" {
            crouch(&bones, 0.62)
            bones[52].turn(-0.49)
            bones[49].turn(-0.26 * cos(beat))
            pitch -= 0.05
        }
    case "groom":
        let neutral = pose("idle", t)
        bones = neutral
        let lift = smooth((t - 0.15) * 6) * smooth((0.85 - t) * 6)
        let lick = (1 + sin(12 * Float.pi * t + 0.6 * sin(14 * t))) * 0.5
        let rub = smooth((t - 0.4) * 12) * smooth((0.7 - t) * 12)
        bones[53].turn(-0.65)
        bones[47].turn(-0.09)
        for i in [4, 9] {
            bones[i].turn(-0.49)
            bones[i - 1].turn(1.69)
            bones[i - 2].turn(-1.37)
        }
        bones[42].turn(0.52)
        bones[41].turn(0.65)
        pitch = 0.13 + smooth(t * 6) * smooth((1 - t) * 6) * (0.4 + lift * (0.33 + 0.38 * lick))
        yaw = -0.71 + 0.48 * lift
        bones[39].turn(0.18 * lift * lick)
        bones[14].turn(0.16)
        bones[20].turn(0.16 - 1.12 * lift)
        bones[19].turn(-1.44 * lift)
        bones[18].turn(-0.5 * lift + 0.27 * lift * lick)
        bones[52].turn(0.63)
        bones[51].turn(1.14)
        bones[50].turn(0.65)
        bones[51].turn(-1.03, [0, 1, 0])
        bones[50].turn(-0.85, [0, 1, 0])
        bones[52].turn(0.42)
        bones[19].turn(0.29 * rub)
        bones[20].turn(-0.61 * rub)
        pitch += 0.13 * lick
        yaw -= 0.41 * rub
        bones = blend(neutral, bones, smooth(t * 6) * smooth((1 - t) * 6))
    case "rebound":
        var state = posture("bound", t, shortHair)
        let flex = smooth((t - 0.29) / 0.15) * smooth((0.72 - t) / 0.26)
        let turn = smooth((t - 0.33) / 0.21) * smooth((0.75 - t) / 0.21)
        state.yaw *= 1 - turn
        state.tilt -= 0.14 * flex * (1 - turn)
        state.bones[47].turn(0.24 * flex)
        state.bones[42].turn(-0.15 * flex)
        for leg in [14, 20] {
            state.bones[leg].turn(0.47 * flex)
            state.bones[leg - 1].turn(-0.93 * flex)
            state.bones[leg - 2].turn(0.53 * flex)
        }
        for hip in [4, 9] {
            state.bones[hip].turn(-0.44 * flex)
            state.bones[hip - 1].turn(0.72 * flex)
        }
        state.bones[52].turn(-0.34 * flex)
        return state
    case "reach":
        let f = smooth(t * 4) * smooth((1 - t) * 4)
        let reach = pose("act-cute", 0.13 + 0.65 * t)
        bones = blend(pose("idle", 0), reach, f)
        let pat = sin(4 * Float.pi * t) * f
        bones[14].turn(0.36 * pat)
        bones[20].turn(-0.36 * pat)
        bones[19].turn(0.22 * pat)
        bones[52].turn(0.83 * (1 - f))
        bones[51].turn(0.36 * (1 - f))
        pitch += f * 0.21
        yaw += f * 0.42
    case "focus", "sniff", "stretch", "nuzzle", "arch", "belly", "flick", "recoil", "catch":
        bones = pose("idle", t)
        let wave = 2 * Float.pi * t
        let lift = smooth(t * 4.5) * smooth((1 - t) * 3.1)
        let follow = smooth((t - 0.09) * 4.5) * smooth((1 - t) * 3.5)
        let tip = smooth((t - 0.2) * 5) * smooth((1 - t) * 5)
        bones[52].turn(0.83 + 0.12 * sin(wave))
        bones[51].turn(0.30 + 0.15 * sin(wave - 0.8))
        bones[50].turn(-0.27)
        switch clip {
        case "focus":
            crouch(&bones, 0.64 * follow)
            bones[53].turn(0.09 * tip * sin(wave * 3), [0, 1, 0])
            bones[52].turn(-0.65 * lift)
            bones[49].turn(0.41 * tip * sin(wave * 2.7), [0, 1, 0])
            pitch -= 0.25 * lift
            yaw += 0.67 * lift
        case "sniff":
            pitch += lift * (0.62 + 0.10 * sin(wave * 3))
            yaw += lift * (0.57 + 0.28 * sin(wave))
            bones[47].turn(0.17 * follow)
            bones[42].turn(0.17 * follow)
            bones[52].turn(0.4 * tip)
            bones[49].turn(-0.47 * tip)
        case "stretch":
            bones[47].turn(0.49 * follow)
            bones[42].turn(-0.32 * lift)
            for i in [14, 20] {
                bones[i].turn(-1.13 * follow)
                bones[i - 1].turn(0.22 * follow)
                bones[i - 2].turn(-0.32 * tip)
                bones[i - 3].turn(0.76 * tip)
            }
            bones[52].turn(0.62 * lift)
            bones[50].turn(-0.4 * tip)
            yaw += 0.5 * lift
            pitch += 0.25 * lift
        case "nuzzle":
            pitch -= lift * (0.46 + 0.17 * sin(wave * 1.7))
            yaw -= 0.46 * follow * sin(wave)
            bones[42].turn(-0.12 * follow)
            bones[47].turn(-0.10 * lift)
            bones[52].turn(0.52 * follow)
            bones[50].turn(-0.34 * tip)
        case "arch":
            bones[46].p.y += 0.012 * follow
            bones[43].p.y -= 0.011 * tip
            bones[47].turn(-0.116 * lift)
            bones[46].turn(0.185 * follow)
            bones[43].turn(0.048 * tip)
            for i in [14, 20] {
                bones[i].turn(0.19 * follow)
                bones[i - 1].turn(-0.28 * follow)
                bones[i - 2].turn(0.095 * follow)
            }
            pitch -= 0.27 * tip
            bones[52].turn(0.88 * lift)
            bones[51].turn(0.30 * follow)
            bones[50].turn(-0.75 * tip)
        case "belly":
            crouch(&bones, 0.42 * lift)
            bones[20].turn(-0.81 * lift)
            bones[19].turn(-0.66 * tip)
            bones[18].turn(0.79 * tip)
            pitch += 0.49 * lift
            yaw -= 0.44 * follow
        case "flick", "recoil":
            let f = clip == "recoil" ? lift : 0
            let flick = sin(wave * 2) * follow
            crouch(&bones, f * 0.74)
            bones[52].turn(-0.67 * lift)
            bones[51].turn(0.62 * flick)
            bones[50].turn(0.82 * sin(wave * 2 - 0.89) * tip)
            pitch += 0.15 * lift
            yaw -= 0.84 * lift + 0.38 * f
            bones[20].turn(-0.92 * f)
            bones[19].turn(-0.5 * f)
        default:
            let scoop = smooth((t - 0.14) * 6) * smooth((1 - t) * 3.2)
            crouch(&bones, 0.72 * lift)
            bones[20].turn(-1.06 * scoop)
            bones[19].turn(0.51 * tip)
            bones[18].turn(0.72 * scoop)
            bones[47].turn(0.24 * lift)
            pitch += 0.45 * follow
            yaw += 0.54 * lift
            bones[52].turn(-0.32 * tip)
        }
    case "eager":
        bones = pose("idle", t)
        let f = sin(t * .pi)
        let dance = sin(4 * .pi * t) * f
        bones[52].turn(0.94 - 0.64 * f)
        bones[51].turn(0.55 * sin(t * 8) * f)
        bones[49].turn(-0.74 * f)
        bones[47].turn(-0.12 * f)
        bones[46].p.y += 0.021 * abs(dance)
        for i in [14, 20] {
            let press = max(0, dance * (i == 14 ? 1 : -1))
            bones[i].turn(-0.45 * press)
            bones[i - 1].turn(-0.23 * press)
            bones[i - 2].turn(0.62 * press)
        }
        pitch -= 0.36 * f
        yaw += 0.19 * dance
    case "drink", "eat":
        let f = smooth(t / 0.165) * smooth((1 - t) / 0.17)
        let wet = clip == "drink"
        let beat = t * (wet ? 89 : 49)
        let swallow = smooth((t - 0.42) / 0.08) * smooth((0.63 - t) / 0.104)
        let lean = f * (1 - 0.23 * swallow)
        let chew = sin(beat + 0.57 * sin(beat * 0.36))
        bones = pose("idle", t)
        bones[53].turn(-0.09 * lean)
        bones[47].turn(0.41 * lean)
        bones[42].turn(0.25 * lean)
        bones[52].turn(0.97 - 0.35 * f)
        bones[51].turn(0.33 + 0.15 * sin(t * 7.7))
        bones[49].turn(0.31 * f * sin(t * 10), [0, 1, 0])
        for i in [14, 20] {
            bones[i].turn((i == 14 ? -0.12 : -0.26) * lean)
            bones[i - 1].turn(-0.34 * lean)
            bones[i - 2].turn(0.21 * lean)
        }
        pitch += (0.32 + (wet ? 0.022 : 0.076) * chew) * lean
        yaw += (0.77 + 0.075 * cos(t * 18)) * f
    case "rub":
        let f = smooth(t * 3.1) * smooth((1 - t) * 3.1)
        let nudge = smooth((t - 0.18) * 4.2) * smooth((1 - t) * 3.9)
        let rub = sin(Float.pi * 2 * (t - 0.21)) * nudge
        bones = pose("idle", t)
        bones[47].turn(0.35 * f)
        bones[42].turn(-0.02 * f)
        bones[52].turn(0.83 + 0.74 * f)
        bones[51].turn(0.37 - 0.12 * rub)
        bones[49].turn(-0.49 * nudge)
        for i in [14, 20] {
            bones[i].turn(-0.77 * f)
            bones[i - 1].turn(-0.54 * f)
            bones[i - 2].turn(-0.18 * f)
            bones[i - 3].turn(0.33 * f)
        }
        pitch += 0.16 * f
        yaw += 0.16 * f - 0.31 * rub
    case "swat":
        bones = pose("idle", 0.15)
        let stretch = smooth((t - 0.106) * 3.2) * smooth((0.79 - t) * 3.9)
        let bend = sin(t * Float.pi)
        bones[20].turn(-0.72 * stretch)
        bones[19].turn(-0.98 * stretch)
        bones[18].turn(0.83 * stretch)
        bones[17].turn(0.58 * sin(t * Float.pi * 2) * stretch)
        bones[47].turn(-0.18 * bend)
        bones[42].turn(0.06 * bend)
        bones[14].turn(0.12 * bend)
        bones[52].turn(0.82 + 0.36 * bend)
        bones[51].turn(0.39)
        pitch = 0.1 + 0.16 * stretch
        yaw += 0.5 * stretch
    case "look":
        bones = pose("idle", 0.15)
        bones[52].turn(0.79 + 0.13 * t)
        bones[51].turn(0.41)
        pitch = 0.32 - 0.95 * t
        yaw = -0.79 - 0.32 * t
    case "curl", "sleep", "wriggle":
        let f = clip == "curl" ? smooth(t) : 1
        var nap = pose("sleep", clip == "curl" ? 0 : t)
        nap[47].turn(-0.28, [1, 0, 0])
        nap[42].turn(0.1, [0, 1, 0])
        nap[47].turn(-0.31, [0, 0, 1])
        nap[20].turn(0.5)
        nap[14].turn(0.58)
        if clip == "wriggle" {
            let wave = sin(4 * .pi * t) * sin(.pi * t)
            nap[53].turn(0.43 * wave, [0, 0, 1])
            nap[47].turn(0.27 * wave, [0, 0, 1])
            nap[42].turn(-0.38 * wave, [0, 1, 0])
            nap[20].turn(0.41 * wave)
            nap[19].turn(-0.54 * wave)
            nap[4].turn(-0.38 * wave)
            nap[9].turn(0.3 * wave)
            nap[52].turn(-0.56 * wave)
        }
        pitch = 0.13 + 0.85 * f
        yaw = -0.91 + 0.55 * f
        bones = blend(pose("idle", 0), nap, f)
    case "turn", "idle":

        bones = pose("idle", t)
        bones[52].turn(1.25 + 0.16 * sin(2 * Float.pi * t))
        bones[51].turn(0.44 + 0.14 * sin(2 * Float.pi * t - 0.8))
        bones[50].turn(-0.57 + 0.20 * sin(2 * Float.pi * t))
        bones[41].turn(0.25)
        bones[40].turn(-0.18)
        if clip == "turn" {
            // The skull leads the shoulders. The two forefeet step in succession.
            let look = smooth((t - 0.09) / 0.82)
            yaw = (shortHair ? -0.93 : -1.02) * (1 - 2 * look) + 0.17 * sin(2 * .pi * t)
            pitch -= 0.092 * sin(.pi * t)
            bones[52].turn(-0.49 * sin(.pi * t), [0, 1, 0])
            bones[50].turn(0.33 * sin(2 * .pi * t), [0, 1, 0])
            for i in [20, 14] {
                let step = smooth((t - (i == 20 ? 0.025 : 0.47)) / 0.48)
                let lift = sin(.pi * step)
                bones[i].turn(-0.36 * lift)
                bones[i - 1].turn(0.54 * lift)
                bones[i - 2].turn(-0.28 * lift)
                bones[i].turn((i == 20 ? -0.15 : 0.15) * lift, [0, 0, 1])
            }
        }
    case "bound", "launch", "jump", "land", "fall":
        bones = pose("idle", 0)
        // Body pitch, hind-leg drive, foreleg reach and spinal bend have independent timing.
        let launch = clip == "launch"
        let landing = clip == "land"
        let drop = clip == "fall"
        let phase: Float = launch ? 0 : landing ? 1 : drop ? 0.54 + 0.46 * t : t
        let drive = launch ? smooth((t - 0.725) / 0.275) : landing ? 1 - smooth(t / 0.535) : 1
        let lift = launch ? smooth((t - 0.625) / 0.375) : drive
        let survey = launch ? smooth(t / 0.19) * smooth((0.59 - t) / 0.36) : 0
        let load =
            launch ? smooth((t - 0.143) / 0.534) * (1 - drive) : landing ? smooth(t / 0.34) * smooth((1 - t) / 0.66) : 0
        let weight = drive
        let incline = (-0.48 + 1.03 * smooth(phase)) * weight
        let extensionRear = weight * (1 - smooth((phase - 0.255) / 0.48))
        let reach = lift * (0.39 + 0.52 * smooth(phase / 0.69) - 0.58 * smooth((phase - 0.74) / 0.26))
        let gather = weight * smooth((phase - 0.42) / 0.37)
        let brace = landing ? smooth(t / 0.19) * smooth((1 - t) / 0.81) : 0
        bones[53].p.z -= 0.034 * load
        bones[46].p.z += 0.013 * survey
        bones[47].turn(-0.072 * survey + 0.125 * brace)
        bones[52].turn(0.21 * sin(11 * t) * load, [0, 1, 0])
        bones[54].turn(incline)
        bones[53].turn(-0.11 * load + 0.11 * gather)
        bones[47].turn(0.21 * load - 0.13 * weight + 0.14 * gather)
        bones[42].turn(-0.12 * load + weight * 0.12)
        for i in [4, 9] {
            let offset: Float = i == 4 ? 1 : -1
            bones[i].turn(-0.78 * load + 1.01 * extensionRear + 0.19 * weight + offset * 0.092 * weight - 0.72 * gather)
            bones[i - 1].turn(1.47 * load - 0.39 * extensionRear + 0.91 * gather)
            bones[i - 2].turn(-1.19 * load + 0.24 * extensionRear - 0.97 * gather)
            bones[i - 3].turn(0.37 * extensionRear + 0.31 * gather)
        }
        for i in [14, 20] {
            let offset: Float = i == 14 ? 1 : -1
            bones[i].turn(0.71 * load * (1 - lift) - 1.32 * reach + offset * 0.14 * lift + 0.18 * brace)
            bones[i - 1].turn(-1.54 * load * (1 - lift) - 0.37 * reach - 0.16 * brace)
            bones[i - 2].turn(0.81 * load + 0.49 * reach - 0.4 * gather)
            bones[i - 3].turn(0.51 * weight * cos(phase * Float.pi))
        }
        bones[52].turn(0.85 + weight * (0.41 - 0.51 * phase) - 0.29 * load)
        bones[51].turn(0.40 + 0.15 * weight)
        bones[50].turn(-0.46 + 0.32 * sin(phase * Float.pi))
        pitch = 0.13 - 0.17 * load - 0.60 * incline - 0.21 * survey + 0.064 * brace
        yaw += 0.59 * weight + (launch ? smooth(t / 0.365) * (1 - drive) * 0.55 : 0)
        if landing { yaw += 0.31 * brace }
        if clip == "bound" {
            let f = sin(phase * Float.pi)
            bones[47].turn(0.28 * f)
            bones[42].turn(-0.25 * f)
            bones[52].turn(0.43 * f)
            for i in [4, 9] {
                bones[i].turn(-0.82 * f)
                bones[i - 1].turn(0.69 * f)
                bones[i - 2].turn(-0.6 * f)
            }
            bones[14].turn(0.32 * f)
            bones[13].turn(-0.26 * f)
            bones[18].turn(0.55 * f)
        }
    case "lift", "held":
        let f = clip == "lift" ? smooth(t) : 1
        let wave = clip == "held" ? t * 2 * Float.pi : 0
        let swing = 0.065 * sin(wave) + 0.018 * sin(2 * wave)
        bones = pose("idle", 0)
        bones[54].turn((-1.13 + swing) * f)
        bones[47].turn(0.39 * f)
        bones[42].turn(0.31 * f)
        pitch += (0.67 - 0.65 * swing) * f
        yaw += 0.24 * f
        bones[52].turn(0.83 - 0.29 * f)
        bones[51].turn(0.31 + 0.22 * sin(wave - 0.55) * f)
        bones[50].turn(-0.27 + 0.31 * sin(wave - 1.07) * f)
        for i in [4, 9] {
            let delay: Float = i == 4 ? 1 : -1
            bones[i].turn((0.24 + delay * 0.075 + swing) * f)
            bones[i - 1].turn(1.23 * f)
            bones[i - 2].turn((-1.22 - 0.08 * delay) * f)
            bones[i - 3].turn(0.86 * f)
        }
        for i in [14, 20] {
            bones[i].turn((0.98 + (i == 14 ? 0.085 : -0.08)) * f)
            bones[i - 1].turn((-1.05 - swing) * f)
            bones[i - 2].turn(1.24 * f)
            bones[i - 3].turn(0.25 * f)
        }
    default: bones = pose(clip, t)
    }
    // Distribute the bend from the tail base along its length.
    if shortHair {
        let q = bones[52].q
        let portion = simd_slerp(simd_quatf(angle: 0, axis: [1, 0, 0]), q, 0.38)
        bones[52].q = portion.inverse * q
        bones[51].q = portion * bones[51].q
    }
    var state = Posture(bones: bones, pitch: pitch, yaw: yaw, tilt: clip == "nuzzle" ? -0.24 * sin(Float.pi * t) : 0)
    if clip == "held" || clip == "lift" {
        let f = clip == "lift" ? smooth(t) : 1
        let cycle: Float = clip == "held" ? t * 2 * .pi : 0
        state.blink = f * (0.39 + 0.54 * pow(max(0, sin(cycle)), 6))
        state.tilt = f * (0.08 + 0.057 * sin(cycle - 0.69))
    }
    if clip == "drink" || clip == "eat" {
        let f = smooth(t / 0.165) * smooth((1 - t) / 0.17)
        let swallow = smooth((t - 0.42) / 0.08) * smooth((0.63 - t) / 0.104)
        state.offset.y = -(shortHair ? 0.178 : 0.15) * f * (1 - 0.32 * swallow)
        state.offset.z = -0.026 * f
        state.tilt = 0.094 * sin(t * 20) * f
        state.blink = (0.33 + 0.61 * swallow) * f
    }
    if clip == "rub" {
        let f = smooth((t - 0.13) * 4.6) * smooth((1 - t) * 4.1)
        let rub = sin(Float.pi * 2 * (t - 0.2)) * f
        state.offset.y = -(shortHair ? 0.243 : 0.224) * f
        state.offset.z = -0.060 * f + 0.026 * rub
        state.tilt = -0.49 * f
        state.blink = f
    }
    state.bodyOffset = ["walk", "run", "sprint", "stalk"].contains(clip) ? 9 : 0
    if clip == "loaf" || clip == "settle" {
        let chin: Float = clip == "settle" ? smooth((t - 0.36) / 0.64) : 1
        state.offset.y -= chin * (shortHair ? 0.193 : 0.15)
        state.offset.z += chin * (shortHair ? -0.006 : 0.016)
    }
    return state
}

func matrices(_ state: Posture, _ shortHair: Bool) -> [Matrix] {
    let bones = state.bones
    let yaw = state.yaw
    let pitch = state.pitch
    var world = Array(repeating: matrix_identity_float4x4, count: bones.count)
    for (i, node) in joints.enumerated() {
        var local = Matrix(bones[node].q)
        local.columns.3 = bones[node].p
        world[node] *= local
        for child in nodes[node]["children"] as? [Int] ?? [] { world[child] = world[node] }
        world[node] *= inverse[i]
    }
    var pivot = matrix_identity_float4x4
    pivot.columns.3 = [0, 0.467, 0.363, 1]
    if shortHair { pivot.columns.3.z = 0.422 }
    let tilt = state.tilt
    let turn = simd_quatf(angle: pitch, axis: [1, 0, 0]) * simd_quatf(angle: yaw, axis: [0, 1, 0])
    var head =
        world[42] * pivot * Matrix(turn) * Matrix(simd_quatf(angle: tilt, axis: [0, 0, 1])) * pivot.inverse
    head.columns.3 += state.offset
    // A cervical joint rotates the skin through the intermediate pose. A linear
    // shoulder-to-skull blend alone pinches the throat on large head turns.
    let halfTurn = simd_slerp(
        simd_quatf(angle: 0, axis: [1, 0, 0]), turn * simd_quatf(angle: tilt, axis: [0, 0, 1]), 0.5)
    var neck = world[42] * pivot * Matrix(halfTurn) * pivot.inverse
    neck.columns.3 += state.offset * 0.49
    return joints.map { world[$0] } + [head, neck]
}

let gpu = MTLCreateSystemDefaultDevice()!
let queue = gpu.makeCommandQueue()!
// Render calls run sequentially on the main thread, including the offline baker.
private final class Sculpture {
    private var current = ""
    var buffer: MTLBuffer!
    var measures = Vector.zero
    func select(_ id: String, count: Int) {
        guard id != current else { return }
        let url = models.appendingPathComponent("Studio").appendingPathComponent(id + ".form")
        let bytes = try! Data(contentsOf: url, options: .mappedIfSafe)
        precondition(bytes.count == 16 + 6 * count, "Sculpture incompatible " + id)
        bytes.withUnsafeBytes { p in
            measures = p.loadUnaligned(as: Vector.self)
            buffer = gpu.makeBuffer(
                bytes: p.baseAddress!.advanced(by: 16), length: bytes.count - 16, options: .storageModeShared)!
        }
        current = id
    }
}
private let sculpture = Sculpture()
let shader = try! gpu.makeLibrary(
    source: """
        #include <metal_stdlib>
        using namespace metal;
        struct Vertex { packed_float3 p, n; packed_float2 uv; uchar4 j; packed_float4 w; };
        struct Out { float4 pos [[position]]; float3 n; float2 uv; float3 eye; float shorthair; float fibre; float3 flow; float3 rest; };
        vertex Out skinMesh(uint i [[vertex_id]], const device Vertex* mesh [[buffer(0)]],
                            constant float4x4* bones [[buffer(1)]], constant float4& cam [[buffer(2)]], constant int& fuzz [[buffer(3)]], constant float& floorY [[buffer(4)]], constant float4& expression [[buffer(5)]], constant float4* style [[buffer(6)]], const device packed_short3* shape [[buffer(7)]]) {
            uint endpoint = i%3; if(fuzz==2) { uint c=i%6; endpoint=c==0||c==3?0:c==1?1:c==5?2:3; }
            if(fuzz==1) i/=3; if(fuzz==2) i/=6;
            Vertex v = mesh[i];
            float4x4 m = bones[v.j.x]*v.w.x + bones[v.j.y]*v.w.y + bones[v.j.z]*v.w.z + bones[v.j.w]*v.w.w;
            float3 bind = float3(v.p) + float3(shape[i])/32767.;
            float mask = cam.z<0 ? smoothstep(.338,.495,v.p.y)*smoothstep(.202,.351,v.p.z) : smoothstep(.329,.467,v.p.y)*smoothstep(.212,.33,v.p.z);
            if(cam.z<0) {
                // Correct the chest in bind space. Carry the chin forward as the neck turns.
                float chest = smoothstep(.18,.355,bind.y)*smoothstep(.285,.51,bind.z);
                float collar = smoothstep(.29,.47,bind.y);
                bind.z -= chest*mix(.078,.039,collar)*(1.-mask);
                bind.x *= 1.-.09*smoothstep(.32,.405,bind.y)*(1.-smoothstep(.41,.488,bind.y))*smoothstep(.3,.45,bind.z);

                bind.x *= 1.-.15*chest*(1.-mask);
                bind.z -= .032*smoothstep(.13,.25,bind.y)*(1.-smoothstep(.31,.422,bind.y))*smoothstep(.28,.432,bind.z);
                bind.y -= .012*exp(-powr(abs((bind.z-.26)*7.),2.))*smoothstep(.29,.44,bind.y)*(1.-mask);
                float waist = smoothstep(-.05,.05,bind.z)*(1.-smoothstep(.05,.21,bind.z));
                bind.y += waist*(1.-smoothstep(.16,.29,bind.y))*.017;
                bind.x *= 1.-waist*.09;
            }
            float4 body = style[2];
            int coat = int(style[0].w);
            float face = mask * smoothstep(.405,.50,bind.y);

            float ear = (cam.z<0 ? smoothstep(.593,.68,bind.y) : smoothstep(.562,.648,bind.y))*mask;
            bind.z -= ear*expression.x*.052;
            bind.y -= ear*expression.x*.046;
            bind.x += ear*sign(bind.x)*expression.x*.028;
            float3 local = float3(v.p) - (cam.z<0?float3(.002,.557,.524):float3(.018,.534,.458));
            float3 lids = (float3(abs(local.x),local.yz)-float3(.035,0,.001))*float3(51.,76.,30.);
            bind.y -= .006*expression.z*tanh(135.*local.y)*exp(-dot(lids,lids));
            float jaw = smoothstep(.044,.075,-local.y)*(1.-smoothstep(.09,.13,-local.y))*smoothstep(-.052,.009,local.z);
            bind.y -= style[3].z*.021*jaw;
            bind.z -= style[3].z*.006*jaw;
            bind.x += sign(local.x)*.003*expression.z*jaw;
            if (coat==9) bind += float3(v.n)*.004*cos(285.*bind.z+74.*bind.y);
            float scruff = exp(-dot((bind-float3(0,.466,.319))*float3(15,18,16),(bind-float3(0,.466,.319))*float3(15,18,16)));
            bind.y += expression.y*.042*scruff;
            bind.z += expression.y*.019*scruff;
            float neckWeight = 1.-abs(2.*mask-1.);
            m = max(0.,1.-2.*mask)*m + neckWeight*bones[56] + max(0.,2.*mask-1.)*bones[55];
            float fibre = 0.;
            float3 restN = float3(v.n);
            float3 lay = mix(float3(0,-.55,-.84),float3(0,-1.,-.12),1.-smoothstep(.20,.34,bind.y));
            lay = mix(lay,float3(.03,.38,-.90),smoothstep(.16,.27,-bind.z));
            lay = mix(lay,float3(0,-.77,-.41),mask);
            float3 tangent = normalize(lay-restN*dot(restN,lay)+restN*.065);
            float3 groom = normalize(tangent + restN*.39);
            if (fuzz) {
                uint h = i*747796405u+2891336453u;
                h = ((h>>((h>>28u)+4u))^h)*277803737u;
                float3 random = float3(h&255u,(h>>8)&255u,(h>>16)&255u)/255.;
                float3 n = float3(v.n);
                float wave = sin(81.*bind.z+57.*bind.y+9.*sin(bind.y*18.));
                float3 flow = normalize(groom+(random-.5)*.24+float3(.15*wave,.09*wave,0.));
                float len = style[3].y*(cam.z<0?.012:.040)*(.41+.74*random.x);
                len *= (.27+.73*smoothstep(.04,.2,bind.y))*(1.-.93*mask);
                if(coat==10) {
                bind.x*=.95;
                bind.z-=.015*smoothstep(.22,.43,bind.z)*(1.-mask);
            }
            if(coat==9) len *= .8+.35*wave;
                if(coat==10) len *= .015;
                if(coat==15) len *= .32;
                fibre = (random.z-.5)*.13 + .025*wave;
                if(endpoint==2) {
                    bind += flow*len;
                    fibre += .07;
                } else {
                    bind += normalize(cross(flow,n)+float3(.01))*(endpoint==1?.0019:-.0019);
                    bind += n*.001;
                }
            }
            float3 p = (m*float4(bind,1)).xyz;
            // A swept, tapered tail keeps the radius through deep bends between joints.
            float tail = dot(float4(v.j>=uchar4(50)),float4(v.w));
            if(cam.z<0 && tail>.01) {
                float t = saturate(dot(bind.yz-float2(.375,-.09),float2(.243,-.385))/.2073);
                float r = 1.-t;
                float3 a = (bones[1]*float4(0,.363,-.111,1)).xyz;
                float3 b = (bones[50]*float4(0,.396,-.242,1)).xyz;
                float3 c = (bones[51]*float4(0,.457,-.315,1)).xyz;
                float3 d = (bones[52]*float4(0,.54,-.411,1)).xyz;
                float3 e = (bones[53]*float4(0,.618,-.485,1)).xyz;
                float3 centre = r*r*r*r*a+4.*r*r*r*t*b+6.*r*r*t*t*c+4.*r*t*t*t*d+t*t*t*t*e;
                float3 tangent = normalize(r*r*r*(b-a)+3.*r*r*t*(c-b)+3.*r*t*t*(d-c)+t*t*t*(e-d));
                float3 across = normalize(cross(tangent,float3(1.,0.,0.)));
                float radial = dot(bind.yz-float2(.375,-.09),float2(.846,.533));
                float3 ring = (bind.x-.010)*normalize(cross(across,tangent))-radial*across;
                centre += .074*t*t*t*t*tangent;
                // Keep the cross-section round between the root and the tapered tip.
                float radius = length(ring);
                float bodyRadius = (.047-.009*t);
                ring *= mix(1.,clamp(bodyRadius/max(.001,radius),.68,1.32),.62*smoothstep(.04,.22,t)*(1.-smoothstep(.85,1.,t)));
                centre += tangent*max(0.,dot(bind.yz-float2(.618,-.475),float2(.533,-.846)));
                p = mix(p,centre+ring*(.91-.22*t),tail);
            }
            if(tail>.01 && style[3].x != 1.) {
                float3 base = (bones[1]*float4(0,.35,-.127,1)).xyz;
                p = mix(p,base,(1.-style[3].x)*tail);
            }
            if(abs(cam.z)<.80 && bind.z<.05 && bind.y<.245) {
                p.z += (1.-smoothstep(.05,.255,bind.y))*.055;
            }
            float3 n = (m*float4(v.n,0)).xyz;
            float3 eye = float3(-cos(cam.x),0,sin(cam.x));
            float3 right = float3(sin(cam.x),0,cos(cam.x));
            float3 up = float3(0,1,0)*cos(cam.y) - eye*sin(cam.y);
            eye = eye*cos(cam.y) + float3(0,1,0)*sin(cam.y);
            float y = dot(p,up);
            // Compress the fur at the floor rather than suspending the body from a stray toe or hair.
            float contact = y-floorY;
            y = max(y,floorY) + log(1.+exp(-abs(contact)*31.))/31.;
            if (fuzz==2) {
                uint strand = i / 12;
                float signSide = strand<6 ? -1. : 1.;
                float row = float(strand%6);
                float u = (float(i%12)+(endpoint>=2?1.:0.))/12.;
                float outwards = signSide*(.012+(.108-.014*cos(4.4*row))*u);
                float3 root = cam.z<0 ? float3(.003,.511,.558) : float3(.018,.493,.494);
                float3 across = float3(1.,0.,0.);
                float3 muzzle = float3(0.,0.,1.);
                float3 whisk = root+outwards*across+(-.002+.021*sin(2.5*u)+row*.0014)*muzzle;
                whisk.z -= body.z + u*u*(.035*expression.x-.013*expression.w);
                whisk.y += (body.w-1.)*.21;
                whisk.y += (.003+.011*u)*(row-2.5)-u*u*(.018+.009*sin(2.4*row));
                p = (bones[55]*float4(whisk,1)).xyz;
                y = dot(p,up)+(endpoint%2==0?-1.:1.)*.00097*(1.-.84*u);
                y = max(y,floorY);
                fibre = 5.+u;
            }
            if(fuzz==4) {
                uint segment=i/6;
                uint k=i%6;
                float u=(float(segment)+(k==2||k==4||k==5?1.:0.))/8.;
                float side=(k==1||k==2||k==4?1.:-1.);
                float3 base = cam.z<0?float3(.002,.501,.551):float3(.018,.478,.489);
                base.z-=body.z;
                base.y+=(body.w-1.)*.21;
                base+=float3(side*.008*sqrt(max(.0,1.-u*u)),-.009*u,.01+.033*u*body.x);
                p=(bones[55]*float4(base,1.)).xyz;
                y=dot(p,up);
                fibre=9.+u;
            }
            if(fuzz==3) {
                uint digit=i/9;
                uint part=(i/3)%3;
                float u=(float(part)+(endpoint==2?1.:0.))/3.;
                float width=(endpoint==0?-1.:endpoint==1?1.:0.)*.0036*(1.-u);
                float3 pad = cam.z<0 ? float3(-.057,.026,.405) : float3(-.065,.019,.376);
                pad.x += (float(digit)-1.)*(.012+.006*u);
                pad.y += .004 - .019*u*u + width;
                pad.z += .007 + style[3].w*.032*u - .006*abs(float(digit)-1.);
                p = (bones[cam.z<0?26:27]*float4(pad,1.)).xyz;
                y = dot(p,up);
                fibre = 7.+u;
            }
            float4 pos = float4(dot(p,right)*abs(cam.z), (y-0.37)*cam.w, 0.5-dot(p,eye)*0.35, 1);
            return {pos, n, v.uv, eye, cam.z<0?1.:0.,fibre,normalize((m*float4(groom,0)).xyz),float3(v.p)};
        }
        fragment float4 fur(Out v [[stage_in]], texture2d<float> tex [[texture(0)]], constant float4& expression [[buffer(0)]],constant float4* style [[buffer(1)]]) {
            constexpr sampler samp(filter::linear, mip_filter::linear);
            if(v.fibre>8.5) return float4(.94,.50,.485,1.);
            if (v.fibre>6.5) return float4(.89,.84,.69,1.);
            if (v.fibre>4.) return float4(.82,.77,.64,1.);
            float3 base = tex.sample(samp,v.uv,level(1.1)).rgb;
            float3 n = normalize(v.n);
            float3 sun = normalize(float3(-0.55,0.84,0.63));
            float light = 0.745 + v.fibre + 0.24*max(dot(n,sun),0.0) + 0.08*n.y;
            float luma = dot(base, float3(0.42,0.48,0.10));
            float3 ginger = mix(float3(0.58,0.275,0.108),float3(0.91,0.555,0.26),smoothstep(0.02,0.47,luma));
            ginger = mix(ginger,float3(1.0,0.745,0.40),smoothstep(0.4,0.79,luma));
            float bib = smoothstep(0.58,0.83,luma) * (1.-smoothstep(0.07,0.185,base.r-base.b));
            ginger = mix(ginger,float3(1.,0.96,0.85),bib);
            float keep = max(1.0-smoothstep(0.038,0.153,luma),smoothstep(0.02,0.1,base.g-base.r));
            ginger = mix(ginger,base,keep*smoothstep(.44,.49,v.rest.y)*smoothstep(.425,.48,v.rest.z));
            float edge = pow(1.0-saturate(dot(n,v.eye)),3.0)*saturate(n.y+0.52);
            float3 color = mix(base * float3(1.08,1.035,0.98),ginger,v.shorthair) * light + edge * float3(0.37,0.29,0.17);
            float strand = dot(normalize(v.flow), normalize(v.eye+sun));
            float sheen = pow(saturate(1.-strand*strand),12.)*saturate(dot(n,sun)+.12);
            color += float3(1.,.86,.68)*sheen*.082;
            float3 p = v.rest;
            int pattern = int(style[0].w);
            if (pattern>0) {
                float3 pigment = style[0].rgb;
                float3 ivory = float3(.97,.942,.89);
                float belly = 1.-smoothstep(.19,.34,p.y);
                float extremity = max(1.-smoothstep(.033,.183,p.y),smoothstep(.16,.31,-p.z));
                float face = smoothstep(.33,.455,p.z)*smoothstep(.385,.496,p.y);
                float tab = saturate((luma-.09)*1.4);
                float speck = sin(93.*p.z+3.*sin(p.y*49.))*cos(79.*p.y+2.*sin(p.z*39.));
                float spots = smoothstep(.25,.62,speck);
                float body = 1.-smoothstep(.13,.272,p.z)*smoothstep(.22,.37,p.y);
                body *= smoothstep(.065,.19,p.y);
                float3 newCoat = pigment;
                switch(pattern) {
                case 2: newCoat *= .26+1.06*tab; break;
                case 3: case 4:
                    newCoat = mix(float3(.94,.858,.75),pigment,max(extremity,face));
                    if(pattern==4) newCoat = mix(newCoat,ivory,max(1.-smoothstep(.035,.07,p.y),face*(1.-smoothstep(.005,.041,abs(p.x)))*.56));
                    break;
                case 5: newCoat *= mix(.61+.53*tab,1.-.77*spots,body); break;
                case 6: newCoat = mix(pigment,ivory,max(1.-smoothstep(.06,.074,p.y),smoothstep(.34,.412,p.z)*(1.-smoothstep(.357,.47,p.y)))); break;
                case 7: newCoat = mix(ivory,pigment,max(smoothstep(.15,.21,-p.z),smoothstep(.555,.588,p.y))); break;
                case 8: newCoat *= .79+.28*tab+.08*speck; break;
                case 9: newCoat *= .76+.42*tab; break;
                case 10: newCoat *= .95+.04*sin(p.y*260.+4.*cos(p.z*30.)); break;
                case 11: newCoat *= .28+.8*smoothstep(-.74,-.35,sin(p.z*86.+2.*sin(p.y*23.)+sin(p.z*57.))); break;
                case 12: newCoat = mix(pigment,float3(.17,.145,.14),smoothstep(-.08,.08,sin(p.z*18.+cos(p.y*35.))*sin(p.y*19.))); break;
                case 13: newCoat = mix(pigment,ivory,.40*tab+.24*belly); break;
                case 14: newCoat *= mix(.55+.64*tab,1.-.86*spots+.40*smoothstep(.68,.96,speck),body); break;
                case 15: newCoat *= .61+.6*tab+.13*speck; break;
                default: break;
                }
                float3 dyed = newCoat*(.83+.28*tab)*light+edge*.15+sheen*.053;
                if(pattern==10) {
                    float wrinkles = sin(268.*p.y+2.*sin(p.z*54.))*smoothstep(.41,.5,p.y);
                    dyed = newCoat*(.99+.023*wrinkles)*light + .035*edge;
                }
                float nose = 1.-smoothstep(.004,.012,distance(p.yz,v.shorthair>.5?float2(.519,.562):float2(.493,.495)));
                dyed = mix(dyed, float3(.51,.28,.23),nose*.65);
                float features = face*smoothstep(.50,.70,luma)*.18;
                color = mix(dyed, color, features);
            }
            float x = v.shorthair > .5 ? p.x-.002 : p.x-.018;
            float z = v.shorthair > .5 ? p.z-.524 : p.z-.458;
            float2 bridge = float2(x,p.y-(v.shorthair>.5?.518:.493));
            if (z>.021) {
                float leather = max(abs(bridge.x)-bridge.y*.46,abs(bridge.y)*1.58);
                float nostril = 1.-smoothstep(.0016,.0036,length(float2(abs(x)-.008,bridge.y-.0005)));
                float nose = 1.-smoothstep(.010,.014,leather);
                color = mix(color,mix(float3(.79,.42,.35),float3(.19,.084,.064),nostril),nose);
                float pad = exp(-dot((bridge-float2(sign(x)*.025,-.009))*float2(48,76),(bridge-float2(sign(x)*.025,-.009))*float2(48,76)));
                color += pad*.062;
                float lip = bridge.y+.014+.003*cos(103.*x);
                float mouth = length(float2(x*40.,lip*110./max(.17,style[3].z)));
                float tongue = smoothstep(.002,.009,-lip)*style[3].z;
                color = mix(color,mix(float3(.16,.059,.045),float3(.82,.336,.32),tongue),1.-smoothstep(.79,1.12,mouth));
                float ivory=(1.-smoothstep(.001,.0035,abs(abs(x)-.015)+abs(lip-.003)*.29))*style[3].z;
                color=mix(color,float3(.97,.89,.73),ivory);
            }
            float2 eye = float2(abs(x)-(v.shorthair>.5?.036:.033),p.y-(v.shorthair>.5?.557:.534));
            eye.y -= .18*eye.x;
            if(z>-.014 && length(eye)<.019) {
                float d = length(eye*float2(65.,88.));
                float shut = expression.z;
                float2 iris = float2(eye.x,eye.y+shut*.004);
                float3 amber = mix(float3(.29,.23,.096),float3(.88,.79,.34),saturate(.58-iris.y*70.));
                if (pattern>0) amber = style[1].rgb*saturate(.74-iris.y*48.);
                float pupil = length(iris*float2(175.-65.*expression.w,83.));
                amber = mix(float3(.055,.041,.024),amber,smoothstep(.73,.97,pupil));
                amber += .87*(1.-smoothstep(.001,.0035,length(iris-float2(-sign(x)*.004,.003))));
                float lid = length(iris*float2(68.,96./max(.09,1.-shut)));
                float3 coat = mix(float3(.59,.47,.33),float3(.91,.57,.29),v.shorthair)*light;
                if(pattern>0) coat=color;
                float arch = eye.y+.002+eye.x*eye.x*14.;
                float eyelid = (1.-smoothstep(.0007,.0025,abs(arch)))*(1.-smoothstep(.012,.017,abs(eye.x)));
                float closed = smoothstep(.64,.94,shut);
                color = mix(color,coat,smoothstep(.05,.8,shut)*(1.-smoothstep(.75,1.45,d)));
                color = mix(color,mix(amber,float3(.14,.08,.04),saturate(smoothstep(.75,.96,lid)+shut)),1.-smoothstep(.91,1.16,lid));
                color = mix(color,coat,closed*(1.-smoothstep(.8,1.45,d)));
                color = mix(color,float3(.17,.089,.056),closed*eyelid);
            }
            return float4(saturate(color*1.04-0.024),1);
        }
        """, options: nil)
let vs = "skinMesh" as NSString
let fs = "fur" as NSString
var pipeline = FerroPipeline(
    gpu: .passUnretained(gpu), library: .passUnretained(shader), vertex: .passUnretained(vs),
    fragment: .passUnretained(fs),
    format: MTLPixelFormat.rgba8Unorm.rawValue, samples: 4, alpha: 0,
    depth: true, color: true, specialize: false, material: 0)
let program = ferro_programme(&pipeline)!
let depth = ferro_profondeur(gpu, MTLCompareFunction.less.rawValue, true)!
func buffer(_ data: Data) -> MTLBuffer {
    data.withUnsafeBytes { gpu.makeBuffer(bytes: $0.baseAddress!, length: $0.count)! }
}

struct Geometry {
    let vertices, indices: MTLBuffer
    let albedo: MTLTexture
    init(_ short: Bool) {
        func modelData(_ index: Int, _ ext: String) -> Data {
            if !short { return block(index) }
            return try! Data(contentsOf: models.appendingPathComponent("domestic." + ext))
        }
        vertices = buffer(modelData(3, "verts"))
        indices = buffer(modelData(4, "indices"))
        albedo = try! MTKTextureLoader(device: gpu).newTexture(
            data: modelData(1, "jpg"), options: [.SRGB: false, .generateMipmaps: true])
    }
}
private let domestic = Geometry(true)
private let forest = Geometry(false)
private let resolution = live ? 1 : 2
let width = 768
let height = 768
func texture(_ format: MTLPixelFormat, _ msaa: Bool) -> MTLTexture {
    if msaa {
        return ferro_cible(gpu, format.rawValue, UInt(width * resolution), UInt(height * resolution), 4, 1, 1)!
    }
    let desc = MTLTextureDescriptor.texture2DDescriptor(
        pixelFormat: format, width: width * resolution, height: height * resolution, mipmapped: false)
    desc.usage = .renderTarget
    return gpu.makeTexture(descriptor: desc)!
}
let target = texture(.rgba8Unorm, false)
let pass: MTLRenderPassDescriptor = {
    let pass = MTLRenderPassDescriptor()
    let color = pass.colorAttachments[0]!
    color.texture = texture(.rgba8Unorm, true)
    color.resolveTexture = target
    color.storeAction = .multisampleResolve
    color.loadAction = .clear
    color.clearColor = MTLClearColorMake(0, 0, 0, 0)
    pass.depthAttachment.texture = texture(.depth32Float, true)
    pass.depthAttachment.loadAction = .clear
    pass.depthAttachment.storeAction = .dontCare
    return pass
}()

func render(
    _ name: String, _ phase: Float, _ angle: Float = 0.29, style: Coat = baseStyle, motion: Motion? = nil,
    paw: ((CGPoint) -> Void)? = nil
)
    -> NSBitmapImageRep
{
    let shortHair = !style.long
    let mesh = shortHair ? domestic : forest
    let vertices = mesh.vertices
    let indices = mesh.indices
    let albedo = mesh.albedo
    let state = motion?.pose ?? posture(name, phase, shortHair)
    var bones = matrices(state, shortHair)
    sculpture.select(style.id, count: vertices.length / 52)
    Gait.place(&bones, name, phase, shortHair, angle, min(1, state.bodyOffset / 9))
    motion?.placePaw(&bones, short: shortHair, angle: angle)
    if ["idle", "look", "swat", "catch", "nuzzle", "arch", "rub", "belly"].contains(name) {
        let single = ["swat", "catch", "belly"].contains(name)
        let weight = name == "nuzzle" || name == "arch" ? Float(0.62) : 1
        let toe = shortHair ? Vector(0.064, 0.025, 0.394, 1) : Vector(0.057, 0.017, 0.352, 1)
        for foot in [20, 26] {
            if foot == 26 && single { continue }
            var tip = toe
            if foot == 26 {
                tip.x = -toe.x
                tip.z += 0.012
            }
            let p = bones[shortHair ? foot : foot + 1] * tip
            let correction =
                max(-0.083, min(0.063, 0.035 - p.y + 0.06 * (-p.x * cos(angle) + p.z * sin(angle)))) * weight
            for index in (foot - 3)...(foot + 1) {
                bones[index].columns.3.y += correction * smooth(Float(index - foot + 4) / 4)
            }
        }
    }
    if name == "launch" {
        // Keep the sole of each loaded foot on the ledge. Release the front
        // pair first, then roll off the rear toes at the end of the drive.
        let view = Projection(angle)
        let standing = matrices(posture("idle", 0, shortHair), shortHair)
        let load = smooth((phase - 0.13) / 0.56) * (1 - smooth((phase - 0.73) / 0.27))
        for (i, pad) in Gait.pads(shortHair) {
            let toe = shortHair ? i : i - 1
            let amount = smooth(phase / 0.28) * smooth(((i >= 20 ? 0.73 : 0.95) - phase) / 0.21)
            let at = view.xy(bones[i] * pad)
            let rest = view.xy(standing[i] * pad)
            let shift = view.right * (min(9, max(-9, rest.x - at.x + 3.33 * load)) * amount / 112)
            for k in (toe - 3)...(toe + 1) {
                bones[k].columns.3 += shift * smooth(Float(k - toe + 4) / 4)
            }
        }
    }
    let planted =
        motion != nil
        && ["focus", "swat", "catch", "reach", "nuzzle", "arch", "recoil", "belly", "flick"].contains(name)
    if planted {
        // Lock the loaded pads in camera space. The tail cannot lift the pelvis off the floor.
        let pads = Gait.pads(shortHair)
        let cameraUp = Vector(cos(angle) * sin(0.06), cos(0.06), -sin(angle) * sin(0.06), 0)
        for (i, pad) in pads {
            let front = i >= 20
            if front && (name == "reach" || (i >= 26 && ["swat", "catch", "belly", "recoil"].contains(name))) {
                continue
            }
            let ground = simd_dot(bones[i] * pad, cameraUp)
            let pressure: Float = front && (name == "nuzzle" || name == "arch") ? 0.88 : 1
            let correction = max(-0.102, min(0.068, 0.003 - ground)) * pressure
            let toe = shortHair ? i : i - 1
            for joint in (toe - 3)...(toe + 1) {
                bones[joint].columns.3.y += correction * smooth(Float(joint - toe + 4) / 4)
            }
        }
    }
    let commands = queue.makeCommandBuffer()!
    let enc = commands.makeRenderCommandEncoder(descriptor: pass)!
    enc.setRenderPipelineState(program)
    enc.setDepthStencilState(depth)
    enc.setVertexBuffer(vertices, offset: 0, index: 0)
    enc.setVertexBuffer(sculpture.buffer, offset: 0, index: 7)
    enc.setVertexBytes(bones, length: bones.count * 64, index: 1)
    let roll = name == "sleep" || name == "wriggle" ? Float(1) : name == "curl" ? smooth(phase) : 0
    let pivot = smooth((phase - 0.33) / 0.21) * smooth((0.75 - phase) / 0.21)
    let rotation = name == "rebound" ? pivot : name == "turn" ? 2 * smooth(phase) : 0
    let yaw = angle + (Float.pi / 2 - angle) * rotation + roll * 0.79
    let zoom: Float = 672
    var camera = Vector(yaw, 0.06 + roll * 0.09, (shortHair ? -zoom : zoom) / Float(width), zoom / Float(height))
    enc.setVertexBytes(&camera, length: 16, index: 2)
    var floorY: Float = 0.007
    if name == "sleep" || name == "wriggle" || name == "curl" { floorY = 0.005 + 0.060 * roll }
    if name == "settle" || name == "loaf" { floorY = 0.007 + 0.185 * (name == "loaf" ? 1 : smooth(phase)) }
    if name == "groom" { floorY = 0.008 + 0.209 * smooth(phase * 6) * smooth((1 - phase) * 6) }
    if [
        "sprint", "bound", "rebound", "lift", "held", "launch", "land", "jump", "fall", "run", "reach", "stalk",
        "stretch", "catch", "focus", "belly", "recoil", "arch",
    ].contains(name) {
        floorY = -0.50
    }
    if planted || name == "walk" || name == "stalk" { floorY = -0.009 }
    enc.setVertexBytes(&floorY, length: 4, index: 4)
    let envelope = smooth(phase * 4.5) * smooth((1 - phase) * 3)
    let blink = max(0, 1 - abs(phase - 0.73) * 24)
    var expression = Vector(0, 0, 0, 0)
    switch name {
    case "nuzzle", "arch": expression.z = envelope * 0.97
    case "recoil", "flick": expression.x = envelope
    case "loaf", "settle": expression.z = name == "loaf" ? 1 : smooth(phase)
    case "sleep", "curl": expression.z = roll
    case "wriggle": expression.z = 0.66
    case "idle":
        expression.z = blink
        expression.x = max(0, 1 - abs(phase - 0.3) * 10) * 0.45
    case "lift", "held":
        expression.y = name == "lift" ? smooth(phase) : 1
        expression.x = 0.48 * expression.y
    case "reach", "catch", "focus", "stalk", "swat": expression.w = 1
    default: break
    }
    expression.z = max(expression.z, state.blink)
    expression.x = max(expression.x, state.ears)
    enc.setVertexBytes(&expression, length: 16, index: 5)
    enc.setFragmentBytes(&expression, length: 16, index: 0)
    func pigment(_ c: UInt32, _ w: Int) -> Vector {
        Vector(Float(c >> 16) / 255, Float((c >> 8) & 255) / 255, Float(c & 255) / 255, Float(w))
    }
    let m = sculpture.measures
    var snarl: Float = name == "recoil" ? smooth(phase * 7) * smooth((0.82 - phase) * 4) : 0
    var tongue: Float = 0
    if name == "drink" || name == "eat" {
        let rhythm = phase * (name == "drink" ? 89 : 49)
        let f = smooth(phase / 0.17) * smooth((1 - phase) / 0.18)
        let pause = smooth((phase - 0.42) / 0.08) * smooth((0.63 - phase) / 0.104)
        let lap = max(0, sin(rhythm + 0.57 * sin(rhythm * 0.36))) * f * (1 - pause)
        snarl = 0.24 * lap
        tongue = name == "drink" ? lap : 0
    }
    if name == "eager" { snarl = sin(.pi * phase) * 0.43 }
    let claws: Float = name == "recoil" ? smooth((phase - 0.12) * 10) * smooth((0.59 - phase) * 7) : 0
    let parameters = [
        pigment(style.coat, style.pattern.rawValue), pigment(style.eyes, style.ears.rawValue),
        Vector(tongue, 1, (1 - m.z) * 0.077, m.w), Vector(m.x, m.y, snarl, claws),
    ]
    enc.setVertexBytes(parameters, length: 64, index: 6)
    enc.setFragmentBytes(parameters, length: 64, index: 1)
    enc.setFragmentTexture(albedo, index: 0)
    var fuzz: Int32 = 0
    enc.setVertexBytes(&fuzz, length: 4, index: 3)
    enc.drawIndexedPrimitives(
        type: .triangle, indexCount: indices.length / 4, indexType: .uint32,
        indexBuffer: indices, indexBufferOffset: 0)
    if style.pattern != .naked {
        fuzz = 1
        enc.setVertexBytes(&fuzz, length: 4, index: 3)
        enc.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: (vertices.length / 52) * 3)
    }
    fuzz = 2
    enc.setVertexBytes(&fuzz, length: 4, index: 3)
    enc.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 12 * 12 * 6)
    if tongue > 0.06 {
        fuzz = 4
        enc.setVertexBytes(&fuzz, length: 4, index: 3)
        enc.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 48)
    }
    if claws > 0.02 {
        fuzz = 3
        enc.setVertexBytes(&fuzz, length: 4, index: 3)
        enc.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 27)
    }
    enc.endEncoding()
    commands.commit()
    commands.waitUntilCompleted()
    precondition(commands.status == .completed)
    let src = bitmap(width, height)
    let hires = live ? src : bitmap(width * resolution, height * resolution)
    target.getBytes(
        hires.bitmapData!, bytesPerRow: width * 4 * resolution,
        from: MTLRegionMake2D(0, 0, width * resolution, height * resolution), mipmapLevel: 0)
    var input = vImage_Buffer(
        data: hires.bitmapData!, height: UInt(height * resolution), width: UInt(width * resolution), rowBytes: width * 8
    )
    var output = vImage_Buffer(data: src.bitmapData!, height: UInt(height), width: UInt(width), rowBytes: width * 4)
    if !live { vImageScale_ARGB8888(&input, &output, nil, vImage_Flags(kvImageNoFlags)) }
    let data = src.bitmapData!
    var x0 = width
    var x1 = 0
    var y0 = height
    var y1 = 0
    for i in 0..<(width * height) where data[4 * i + 3] != 0 {
        x0 = min(x0, i % width)
        x1 = max(x1, i % width)
        y0 = min(y0, i / width)
        y1 = max(y1, i / width)
    }
    if live { y0 = max(y0, y1 - 395) }
    if y1 - y0 >= 396 || x0 == 0 || x1 == width - 1 {
        print("Clipping", name, phase, x0, x1, y0, y1)
        fflush(stdout)
    }
    precondition(x0 > 0 && y0 > 0 && x1 < width - 1 && y1 < height - 1 && y1 - y0 < 396 && x0 < x1)
    let out = bitmap(576, 432)
    let body = Float(24) + state.bodyOffset
    let center = 1 - abs(1 - rotation) + roll
    var dx =
        Int(center * Float(288 - (x0 + x1) / 2) - (1 - center) * 1.5 * Float(64 + (rotation > 1 ? -body : body)))
    if name == "launch" {
        let gather = smooth((phase - 0.13) / 0.56) * (1 - smooth((phase - 0.73) / 0.27))
        dx -= Int(10 * gather)
    }
    var rise = name == "sprint" || name == "run" ? max(0, 507 - y1) : 0
    if live {
        rise = min(rise, 395 - y1 + y0)
        dx = max(-x0, min(575 - x1, dx))
    }
    if y1 - y0 + rise >= 396 || x0 + dx < 0 || x1 + dx >= 576 {
        print("crop", name, phase, x0, x1, y0, y1, dx, rise)
        fflush(stdout)
    }
    precondition(y1 - y0 + rise < 396)
    precondition(x0 + dx >= 0 && x1 + dx < 576)
    if let paw, let motion, motion.extent > 0.36 {
        let tip = shortHair ? Vector(-0.057, 0.026, 0.405, 1) : Vector(-0.065, 0.019, 0.376, 1)
        let at = bones[shortHair ? 26 : 27] * tip
        let horizontal = at.x * sin(yaw) + at.z * cos(yaw)
        let vertical = at.y * cos(camera.y) - (-at.x * cos(yaw) + at.z * sin(yaw)) * sin(camera.y)
        let x = (Float(96 + dx) + 336 * horizontal) / 3
        let y = (Float(y1 - 384 + rise) + 336 * (vertical - 0.37)) / 3
        paw(CGPoint(x: CGFloat(x), y: CGFloat(y)))
    }
    for y in y0...y1 {
        let dst = out.bitmapData! + ((395 - y1 + y - rise) * 576 + x0 + dx) * 4
        memcpy(dst, data + (y * width + x0) * 4, (x1 - x0 + 1) * 4)
    }
    if !live && (name == "held" || name == "lift") {
        // Project the scruff joint into the same cropped coordinate system as the paws.
        let nape = bones[15] * Vector(0, 0.491, 0.316, 1)
        let side = nape.x * sin(yaw) + nape.z * cos(yaw)
        let up = nape.y * cos(camera.y) - (-nape.x * cos(yaw) + nape.z * sin(yaw)) * sin(camera.y)
        let gripX = (Float(96 + dx) + 336 * side) / 3 + 4
        let gripY = (Float(y1 - 384) + 336 * (up - 0.37)) / 3
        grips[name, default: []].append([gripX, gripY])
    }
    return out
}
func bitmap(_ w: Int, _ h: Int) -> NSBitmapImageRep {
    NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: w, pixelsHigh: h, bitsPerSample: 8, samplesPerPixel: 4,
        hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: w * 4, bitsPerPixel: 32)!
}
func save(_ rep: NSBitmapImageRep, _ path: String) throws {
    try rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: path))
}
var grips = [String: [[Float]]]()
let clips = [
    "eager": 32, "eat": 96, "drink": 100, "wriggle": 60,
    "rub": 64, "loaf": 36, "settle": 58, "sprint": 32, "bound": 42, "idle": 40, "walk": 32, "run": 24, "sleep": 20,
    "jump": 45,
    "launch": 36, "land": 26, "fall": 30, "swat": 30,
    "rebound": 43, "held": 48, "lift": 18, "focus": 34, "stalk": 42, "reach": 54, "catch": 28, "sniff": 44,
    "stretch": 58, "arch": 38, "nuzzle": 40, "recoil": 44, "flick": 28, "belly": 32,
    "groom": 138, "look": 24, "curl": 50, "turn": 36,
]
#if BAKE
    @main struct Bake {
        static func main() throws {
            if CommandLine.arguments.contains("--poses") {
                for style in [Coat.ginger, Coat.maine] {
                    for clip in [
                        "idle", "nuzzle", "reach", "swat", "walk", "rub", "loaf", "jump", "look", "turn", "arch",
                        "groom",
                    ] {
                        if clip == "rub" {
                            for n in 2...8 {
                                try save(
                                    render(clip, Float(n) / 10, style: style),
                                    "work/" + style.body + "-rub" + String(n) + ".png")
                            }
                        }
                        var animator = Animator()
                        let rep = render(
                            clip, 0.44, style: style,
                            motion: animator.sample(
                                clip, phase: 0.44, short: !style.long, point: [53, 46], rubbing: true, now: 2.4))
                        try save(rep, "work/" + style.body + "-" + clip + ".png")
                    }
                }
                return
            }
            if live {
                let before = ProcessInfo.processInfo.systemUptime
                for style in Coat.allCases {
                    try autoreleasepool {
                        let rep = render("idle", 0.15, style: style)
                        try save(rep, "Portraits/" + style.rawValue + ".png")
                    }
                }
                print(Coat.allCases.count, "portraits", ProcessInfo.processInfo.systemUptime - before)
                return
            }
            try JSONEncoder().encode(clips).write(to: URL(fileURLWithPath: "Frames/\(breed)/clips.json"))
            for name in clips.keys.sorted() {
                let count = clips[name]!
                var actor = Animator()
                for i in 0..<count {
                    try autoreleasepool {
                        let cyclic = ["loaf", "sprint", "idle", "sleep", "walk", "stalk", "run", "held"]
                            .contains(name)
                        let t = Float(i) / Float(cyclic ? count : count - 1)
                        let track = ["swat", "reach", "catch", "recoil"].contains(name)
                        let y: Float = name == "reach" ? 92 : name == "catch" ? 15 : 39
                        let action =
                            track
                            ? actor.sample(
                                name, phase: t, short: breed == "Roux", point: [48, y], rubbing: false,
                                now: Double(i) / 60) : nil
                        let rep = render(name, t, style: baseStyle, motion: action)
                        try save(rep, "Frames/\(breed)/\(name)-\(i).png")
                    }
                }
                print(name, count)
            }
            try JSONEncoder().encode(grips).write(to: URL(fileURLWithPath: "Frames/\(breed)/grip.json"))
        }
    }
#endif
