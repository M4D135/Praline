import AppKit
import CoreGraphics

let gravityValue: CGFloat = 2340

func clampValue(_ v: CGFloat, _ lo: CGFloat, _ hi: CGFloat) -> CGFloat {
    return min(max(v, lo), hi)
}

func normPhase(_ v: CGFloat) -> CGFloat {
    let r = v.truncatingRemainder(dividingBy: 1)
    return r < 0 ? r + 1 : r
}

func panelOrigin(pos: CGPoint, scale: CGFloat) -> CGPoint {
    return CGPoint(x: pos.x - 96 * scale, y: pos.y - 12 * scale)
}

func approachSpeed(_ cur: CGFloat, _ target: CGFloat, _ dt: CGFloat, _ accel: CGFloat) -> CGFloat {
    if cur < target {
        return min(target, cur + accel * dt)
    } else if cur > target {
        return max(target, cur - accel * dt)
    } else {
        return cur
    }
}

enum Action: String {
    case care, request
    case idle, walk, run, turn, jump, held, groom, curl, sleep, wake, look, land, swat
    case rub, focus, stalk, reachUp, catchLow, stretch, sniff, nuzzle, arch, belly, flick, recoil, rebound
}

struct Cat {
    var needs = Needs()
    var serving: Serving?
    var ordered: Treat?
    var toyCue = Cue.pointer
    var pawContact = false
    var nextRequest: CGFloat = 18
    var activity: CGFloat = 1
    var affection: CGFloat = 1
    var playfulness: CGFloat = 1
    var stimulation: CGFloat = 0
    var trust: CGFloat = 0.3
    var fullWidthFloor = false
    var nextBounce: CGFloat = 26
    var lastPerch: CGRect?
    var hunt: CGPoint?
    var wasReaching = false
    var variety = 0
    var nap = false
    var dash = false
    var bound = false
    var strikes = 0
    var gesture = Gesture.scoop
    private var recent = [Action: [Gesture]]()

    mutating func chooseGesture(_ intent: Action) {
        let last = recent[intent] ?? []
        let choices = Gesture.allCases.filter { !last.contains($0) }
        gesture = choices.randomElement() ?? .scoop
        recent[intent] = Array((last + [gesture]).suffix(3))
    }
    var floor: CGRect
    var ceiling: CGFloat
    var icons = [CGRect]()
    var pos: CGPoint
    var ground: CGRect
    var scale: CGFloat = 1
    var dir: CGFloat = 1
    var action = Action.idle
    var elapsed: CGFloat = 0
    var duration: CGFloat = 1
    var speed: CGFloat = 0
    var distance: CGFloat = 0
    var target = CGPoint.zero
    var start = CGPoint.zero
    var destination = CGRect.zero
    var height: CGFloat = 0
    var released = false
    var afterTurn = Action.idle
    var attention: CGFloat = 0
    var rest = false
    var visits = 0
    var life: CGFloat = 0
    var energy: CGFloat = 0.94
    var marked = [(edge: CGRect, time: CGFloat)]()
    var inspecting: CGRect?
    var nextMark: CGFloat = 0

    func familiar(_ edge: CGRect) -> Bool {
        marked.contains {
            abs($0.edge.midX - edge.midX) < 36 && abs($0.edge.maxY - edge.maxY) < 19 && life - $0.time < 118
        }
    }
    var pending: CGRect?
    var call: CGPoint?
    var approach: CGPoint?
    var apexPhase: CGFloat = 0.5
    var preparation: CGFloat = 0.38

    init(_ dock: CGRect, ceiling: CGFloat = 1100) {
        self.ceiling = ceiling
        floor = dock
        ground = dock
        pos = CGPoint(x: dock.midX, y: dock.maxY)
    }

    mutating func begin(_ next: Action, for seconds: CGFloat = 0) {
        action = next
        elapsed = 0
        duration = seconds
        distance = 0
        speed = 0
    }

    var onFeet: Bool {
        ![.held, .rebound, .jump, .land].contains(action)
    }

    mutating func clearPlans() {
        serving = nil
        ordered = nil
        inspecting = nil
        pending = nil
        approach = nil
        call = nil
        hunt = nil
        wasReaching = false
        rest = false
    }

    enum Spot { case head, back, belly, tail }
    func spot(_ point: CGPoint) -> Spot {
        let x = dir * (point.x - pos.x) / scale
        let y = (point.y - pos.y) / scale
        if x > 17 && y > 35 { return .head }
        if x < -31 { return .tail }
        if y < 33 { return .belly }
        return .back
    }

    mutating func stroke(_ whereTouched: Spot, force: CGFloat = 1) {
        guard onFeet, !busy else { return }
        let sleeping = [.sleep, .curl, .wake].contains(action)
        let reaction: Action =
            whereTouched == .head ? .nuzzle : whereTouched == .back ? .arch : whereTouched == .tail ? .flick : .belly
        if action != reaction { chooseGesture(reaction) }
        clearPlans()
        let irritation: CGFloat
        switch whereTouched {
        case .head: irritation = 0.145
        case .back: irritation = 0.23
        case .belly: irritation = 0.5
        case .tail: irritation = 0.66
        }
        let cue: Cue =
            whereTouched == .head ? .head : whereTouched == .back ? .back : whereTouched == .tail ? .tail : .belly
        let recalled = needs.memory.predict(cue, energy, stimulation)
        let cost = irritation * force / affection * (1 - 0.42 * recalled)
        stimulation = min(2, stimulation + cost + 0.068 * stimulation + (sleeping ? 0.21 : 0))
        let uncomfortable = sleeping || stimulation > 1 + 0.38 * trust || (whereTouched == .tail && force > 1.6)
        let reward: Double = uncomfortable ? -0.91 : (cue == .head || cue == .back ? 0.89 : -0.37)
        needs.memory.learn(cue, reward: reward, energy: energy, irritation: stimulation)
        if stimulation > 1 + 0.38 * trust || (whereTouched == .tail && force > 1.6) {
            trust = max(0, trust - 0.18)
            if action != .recoil { chooseGesture(.recoil) }
            begin(.recoil, for: 0.74)
        } else if sleeping {
            begin(.wake, for: 1.04)
        } else {
            switch whereTouched {
            case .tail: begin(.flick, for: 0.93)
            case .belly: begin(.belly, for: 0.98)
            case .head, .back:
                trust = min(1, trust + 0.09)
                begin(whereTouched == .head ? .nuzzle : .arch, for: 1.21 + 0.38 * trust + 0.32 * recalled)
            }
        }
    }

    func safeX(_ x: CGFloat, on surface: CGRect) -> CGFloat {
        let inset = min(36 * scale, surface.width / 2)
        return clampValue(x, surface.minX + inset, surface.maxX - inset)
    }

    mutating func walk(to x: CGFloat, run: Bool) {
        target.x = safeX(x, on: ground)
        dash = run && (abs(pos.x - target.x) > 390 * scale || variety % 2 == 1)
        let next: Action = run ? .run : .walk
        if (target.x - pos.x) * dir < -3 {
            afterTurn = next
            begin(.turn, for: 0.46)
        } else {
            begin(next)
        }
    }

    mutating func leap(to surface: CGRect, x: CGFloat, drop: Bool = false) {
        bound = !drop && (surface == ground || abs(surface.maxY - pos.y) < 95 * scale)
        destination = surface
        target = CGPoint(x: safeX(x, on: surface), y: surface.maxY)
        start = pos
        released = drop
        let dx = target.x - pos.x
        let effort = min(1, (abs(dx) * 0.43 + max(0, target.y - pos.y)) / (214 * scale))
        if !drop { chooseGesture(.jump) }
        preparation = drop ? 0 : (0.32 + effort * 0.273 + CGFloat.random(in: 0...0.084)) / sqrt(activity)
        let headroom = max(0, ceiling - max(start.y, target.y) - 100 * scale)
        height = drop ? 0 : min(headroom, bound ? max(31, min(80, abs(dx) * 0.19)) : max(49, min(105, abs(dx) * 0.22)))
        let apex = max(start.y, target.y) + height
        let rise = sqrt(2 * max(0, apex - start.y) / gravityValue)
        let fall = sqrt(2 * max(0, apex - target.y) / gravityValue)
        let time = max(drop ? 0.17 : 0.40, rise + fall, abs(dx) / 790)
        apexPhase = rise / max(0.001, rise + fall)
        flight = time
        if !drop && dx * dir < -12 {
            afterTurn = .jump
            begin(.turn, for: 0.46)
        } else {
            begin(.jump, for: time + (drop ? 0 : preparation))
        }
    }
    var flight: CGFloat = 0.6

    mutating func drop(at pointer: CGPoint? = nil) {
        clearPlans()
        let point = pointer ?? pos
        let margin: CGFloat = pointer == nil ? 0 : 22
        let below = icons.filter {
            $0.minX - margin <= point.x && $0.maxX + margin >= point.x && $0.maxY <= point.y + margin
        }
        let surface = below.filter { $0.maxY >= floor.maxY }.max { $0.maxY < $1.maxY } ?? floor
        pos.y = max(pos.y, surface.maxY)
        leap(to: surface, x: point.x, drop: true)
    }

    mutating func reach(_ surface: CGRect) {
        guard reachable(surface) else {
            pending = nil
            approach = nil
            begin(.look, for: 0.85)
            return
        }
        let x = safeX(pos.x, on: surface)
        let stride = abs(x - pos.x)
        let runway = safeX(x + (pos.x < x ? -104 : 104) * scale, on: ground)
        let limit = 365 * scale - max(0, surface.maxY - pos.y) * 0.46
        if stride > min(218 * scale, limit) && abs(runway - pos.x) > 6 && abs(runway - x) < stride {
            pending = surface
            walk(to: runway, run: true)
        } else {
            pending = nil
            let side: CGFloat = pos.x < surface.midX ? 1 : -1
            let aim =
                approach.map { $0.x - ($0.x < pos.x ? -1 : 1) * 43 * scale }
                ?? (x + side * min(110 * scale, surface.width / 3))
            leap(to: surface, x: clampValue(aim, pos.x - limit, pos.x + limit))
        }
    }

    mutating func respond(to point: CGPoint) {
        guard onFeet else {
            call = point
            return
        }
        clearPlans()
        hunt = point
        variety += 1
        if (point.x - pos.x) * dir < -12 {
            afterTurn = .focus
            begin(.turn, for: 0.42)
        } else {
            begin(.focus, for: (0.65 - 0.22 * needs.memory.predict(toyCue, energy, stimulation)) / activity)
        }
    }

    mutating func pursue(_ p: CGPoint) {
        hunt = nil
        let dx = p.x - pos.x
        let dy = (p.y - pos.y) / scale
        let landing = safeX(p.x - dir * 42 * scale, on: ground)
        let gap = abs(landing - pos.x) / scale
        let radius: CGFloat = dy < 27 ? 55 : dy < 78 ? 63 : 50
        if abs(dx) <= radius * scale && dy < 117 && dy > -12 {
            strike(p)
        } else if gap > 8 && abs(dx) > radius * scale {
            approach = p
            if gap < 155 {
                target.x = landing
                begin(.stalk)
            } else {
                walk(to: landing, run: true)
            }
        } else if dy >= 117 && !wasReaching {
            wasReaching = true
            approach = p
            chooseGesture(.reachUp)
            begin(.reachUp, for: 1.14 * gesture.rate)
        } else {
            let closest =
                ([ground, floor] + icons.filter { reachable($0) }).min { a, b in
                    hypot(safeX(p.x, on: a) - p.x, a.maxY + 50 * scale - p.y)
                        < hypot(safeX(p.x, on: b) - p.x, b.maxY + 50 * scale - p.y)
                } ?? floor
            if closest != ground {
                approach = p
                reach(closest)
            } else if dy > 118 && dy < 320 && abs(dx) < 173 * scale && ceiling - pos.y > 140 * scale {
                approach = p
                leap(to: ground, x: landing)
                height = min(
                    172 * scale, max(43 * scale, p.y - pos.y - 71 * scale), max(0, ceiling - pos.y - 112 * scale))
                flight = max(0.39, sqrt(8 * height / gravityValue))
                apexPhase = 0.5
                if action == .jump { duration = flight + preparation }
            } else if abs(dx) <= 86 * scale && dy > -14 && dy < 117 {
                strike(p)
            } else {
                approach = nil
                attention = clampValue(dy / 120, 0, 1)
                begin(.look, for: 0.93)
            }
            wasReaching = false
        }
    }

    mutating func strike(_ point: CGPoint) {
        clearPlans()
        wasReaching = false
        strikes += 1
        pawContact = false
        let y = (point.y - pos.y) / scale
        let motion: Action = y < 28 ? .catchLow : y > 61 && ceiling - pos.y > 127 * scale ? .reachUp : .swat
        chooseGesture(motion)
        if (point.x - pos.x) * dir < -8 {
            afterTurn = motion
            begin(.turn, for: 0.39)
        } else {
            begin(motion, for: (motion == .reachUp ? 1.12 : motion == .swat ? 0.54 : 0.68) * gesture.rate)
        }
    }

    // One bank during a sprint. The edge is an impact point, never a support.
    mutating func bounce() {
        let edge = dir < 0 ? floor.minX : floor.maxX
        guard fullWidthFloor, ground == floor, floor.width > 440 * scale,
            ceiling - pos.y > 223 * scale, life >= nextBounce,
            action == .run, speed > 185 * scale, pending == nil, approach == nil,
            (edge - pos.x) * dir > 128 * scale, (edge - pos.x) * dir <= 151 * scale
        else { return }
        nextBounce = life + CGFloat.random(in: 52...110)
        start = pos
        target = CGPoint(x: edge - dir * 222 * scale, y: floor.maxY)
        height = 87 * scale
        flight = sqrt(8 * height / gravityValue)
        begin(.rebound, for: flight + 0.13)
    }

    // Only jump between real supports. Walk to the nearest take-off point first.
    func reachable(_ r: CGRect) -> Bool {
        let dy = (r.maxY - ground.maxY) / scale
        let gap = abs(safeX(safeX(pos.x, on: r), on: ground) - safeX(pos.x, on: r)) / scale
        return r.maxY >= floor.maxY && r.maxY + 85 * scale <= ceiling && dy <= 302
            && gap <= 365 - max(0, dy) * 0.46
    }

    mutating func decide() {
        if let point = call {
            respond(to: point)
            return
        }
        if let p = pending, icons.contains(p) {
            reach(p)
            return
        }
        pending = nil
        if let point = approach {
            if wasReaching {
                pursue(point)
            } else if abs(point.x - pos.x) > 90 * scale && abs(safeX(point.x, on: ground) - pos.x) > 56 * scale {
                pursue(point)
            } else if abs(point.y - pos.y) > 117 * scale && ground == floor {
                pursue(point)
            } else {
                strike(point)
            }
            return
        }
        // An association affects whether the cat takes the initiative, not just
        // how quickly it responds. Keep unsolicited requests infrequent.
        let deficit = 1 - min(needs.food, needs.water)
        let preference = needs.memory.predict(needs.food < needs.water ? .food : .water, energy, stimulation, deficit)
        if life >= nextRequest && deficit > 0.79 - 0.09 * preference && energy > 0.21 {
            nextRequest = life + 420 - 118 * preference
            begin(.request, for: 1.04)
            return
        }
        visits += 1
        variety += 1
        if rest {
            rest = false
            begin(.groom, for: 5.7)
            return
        }
        if ground != floor, life >= nextMark, !familiar(ground), visits > 1, ground.width > 62 * scale {
            inspecting = ground
            begin(.sniff, for: CGFloat.random(in: 1.04...1.57))
            return
        }
        let nearby = icons.filter { $0 != ground && $0.maxY > floor.maxY + 15 && reachable($0) }
        func score(_ r: CGRect) -> CGFloat {
            let dx = abs(safeX(pos.x, on: r) - pos.x)
            let dy = r.maxY - pos.y
            return dx * 0.66 + abs(dy - 134 * scale) + (r == lastPerch ? 510 : 0) + (familiar(r) ? 148 : 0)
        }
        let choices = nearby.sorted { score($0) < score($1) }
        let fresh = choices.filter { $0 != lastPerch && $0.maxY > pos.y + 26 && $0.maxY - pos.y < 365 * scale }
        let impulse = CGFloat.random(in: 0...1)
        if ground != floor {
            if energy < 0.27 || (energy < 0.56 && impulse < 0.09) {
                begin(.groom, for: CGFloat.random(in: 4.7...5.8))
            } else if let other = fresh.first, impulse < 0.68 {
                reach(other)
            } else if ground.width > 145 * scale && impulse < (choices.isEmpty ? 0.62 : 0.39) {
                let sign: CGFloat = pos.x > ground.midX ? -1 : 1
                let length = min(ground.width - 80 * scale, CGFloat.random(in: 110...362) * scale)
                walk(to: pos.x + sign * length, run: length > 290 * scale && impulse < 0.21)
            } else if let next = choices.prefix(3).randomElement(), impulse < 0.76 && next != lastPerch {
                reach(next)
            } else if impulse > 0.86 {
                begin(Bool.random() ? .stretch : .sniff, for: CGFloat.random(in: 1.65...2.46))
            } else {
                let edge = pos.x + dir * CGFloat.random(in: 110...214) * scale
                leap(to: floor, x: edge)
            }
        } else if let next = fresh.first ?? choices.first, visits == 1 || impulse < 0.81 {
            reach(next)
        } else if visits > 1 && energy > 0.40 && impulse > 0.82 {
            begin(variety % 2 == 0 ? .sniff : .stretch, for: CGFloat.random(in: 1.75...2.7))
        } else if energy < 0.28 {
            begin(.groom, for: 5.7)
        } else {
            let sign: CGFloat = pos.x > floor.midX ? -1 : 1
            walk(to: pos.x + sign * CGFloat.random(in: 120...430) * scale, run: impulse < 0.56)
        }
    }

    mutating func update(_ dt: CGFloat) {
        elapsed += dt
        life += dt
        if ordered != nil && onFeet && action != .care {
            serve()
            return
        }
        needs.advance(dt, effort: action == .run || action == .jump ? 1.6 : 1)
        switch action {
        case .sleep: energy = min(1, energy + dt * 0.16)
        case .run, .jump, .rebound: energy = max(0, energy - dt * 0.032)
        case .walk, .stalk, .swat, .catchLow, .reachUp: energy = max(0, energy - dt * 0.014)
        default: energy = max(0, energy - dt * 0.003)
        }
        stimulation = max(0, stimulation - dt * 0.062)
        switch action {
        case .care: attend(dt)
        case .request:
            if elapsed >= duration { begin(.sniff, for: 1.45) }
        case .idle:
            if elapsed >= duration { decide() }
        case .focus:
            if elapsed >= duration {
                if let p = hunt { pursue(p) } else { begin(.idle, for: 0.38) }
            }
        case .reachUp, .catchLow, .swat:
            if elapsed >= duration {
                needs.memory.learn(toyCue, reward: pawContact ? 0.94 : -0.34, energy: energy, irritation: stimulation)
                begin(.idle, for: approach == nil ? 0.95 : 0.18)
            }
        case .sniff:
            if elapsed >= duration {
                if inspecting == ground && call == nil {
                    begin(.rub, for: CGFloat.random(in: 1.54...2.06))
                } else {
                    inspecting = nil
                    begin(.idle, for: 0.36)
                }
            }
        case .rub:
            if elapsed >= duration {
                if inspecting == ground {
                    marked.removeAll { life - $0.time > 118 || $0.edge == ground }
                    marked.append((ground, life))
                    if marked.count > 16 { marked.removeFirst() }
                    nextMark = life + CGFloat.random(in: 12...23)
                }
                inspecting = nil
                begin(.idle, for: 0.44)
            }
        case .flick, .nuzzle, .arch, .belly, .stretch:
            if elapsed >= duration { begin(.idle, for: 0.56) }
        case .recoil:
            if elapsed >= duration {
                if ground.width > 145 * scale {
                    walk(to: pos.x + (pos.x < ground.midX ? 145 : -145) * scale, run: false)
                } else {
                    begin(.flick, for: 1.13)
                }
            }
        case .rebound:
            let f = clampValue(1 - (duration - elapsed) / flight, 0, 1)
            let edge = dir < 0 ? floor.minX : floor.maxX
            let hit = edge - dir * 60 * scale
            let takeoff = start.x + dir * 29 * scale
            if !fullWidthFloor || floor != ground {
                drop()
            } else if elapsed < 0.13 {
                pos.x = start.x + (takeoff - start.x) * elapsed / 0.13
            } else {
                // Impulse reverses horizontal velocity once. Gravity continues throughout.
                let approach = min(1, f / 0.33)
                let away = max(0, (f - 0.33) / 0.67)
                pos.x = takeoff + (hit - takeoff) * approach + (target.x - hit) * away
                pos.y = start.y + 4 * height * f * (1 - f)
                if f >= 1 {
                    dir = -dir
                    pos = target
                    begin(.land, for: 0.32)
                }
            }
        case .walk, .run, .stalk:
            let delta = target.x - pos.x
            let cruise = (action == .run ? (dash ? 337.0 : 250.0) : action == .stalk ? 65 : 106) * scale * activity
            let accel = (action == .run ? 1010.0 : 467.0) * scale
            speed = approachSpeed(speed, min(cruise, sqrt(2 * accel * abs(delta))), dt, accel)
            let step = min(abs(delta), speed * dt)
            pos.x += delta < 0 ? -step : step
            distance += step
            if action == .run && abs(target.x - (dir < 0 ? floor.minX : floor.maxX)) < 90 * scale {
                bounce()
            }
            if action != .rebound && abs(delta) < step + 0.4 {
                begin(.idle, for: pending == nil && approach == nil ? 0.87 / activity : 0.08)
            }
        case .turn:
            if elapsed >= duration {
                dir = -dir
                begin(
                    afterTurn,
                    for: afterTurn == .jump
                        ? flight + preparation
                        : (afterTurn == .swat ? 0.54 : afterTurn == .reachUp ? 1.12 : 0.68) * gesture.rate)
            }
        case .jump:
            let t = clampValue(1 - (duration - elapsed) / flight, 0, 1)
            let dy = target.y - start.y
            let a = sqrt(max(0, dy) + height)
            let b = sqrt(max(0, -dy) + height)
            pos.x = start.x + (target.x - start.x) * t
            pos.y = start.y + dy * t + (a + b) * (a + b) * t * (1 - t)
            if t >= 1 {
                pos = target
                if ground != destination { lastPerch = ground }
                ground = destination
                rest = ground != floor && released && approach == nil
                if ground != floor && !icons.contains(ground) {
                    drop()
                } else {
                    begin(.land, for: 0.335 + min(0.15, abs(dy) / 2300))
                }
            }
        case .land:
            if elapsed >= duration {
                if let p = approach, pending == nil {
                    strike(CGPoint(x: p.x, y: min(pos.y + 65 * scale, p.y)))
                } else {
                    begin(.idle, for: rest ? 0.6 : 0.72)
                }
            }
        case .groom:
            if elapsed >= duration {
                if call != nil {
                    decide()
                } else {
                    nap.toggle()
                    begin(.curl, for: 1.55)
                }
            }
        case .curl:
            if elapsed >= duration {
                if call != nil {
                    begin(.wake, for: 0.72)
                } else {
                    begin(.sleep, for: Double.random(in: 5...11) / activity)
                }
            }
        case .sleep:
            if elapsed >= duration { begin(.wake, for: 0.95) }
        case .wake:
            if elapsed >= duration { if call != nil { decide() } else { begin(.stretch, for: 2.12) } }
        case .look:
            if elapsed > duration { begin(.idle, for: 0.6) }
        case .held: break
        }
    }

    var frame: (String, CGFloat, CGFloat) {
        let t = clampValue(elapsed / max(0.001, duration), 0, 1)
        switch action {
        case .request: return ("eager", t, dir)
        case .care: return serving?.frame(elapsed, scale: scale, dir: dir) ?? ("idle", 0, dir)
        case .rebound:
            if elapsed < 0.13 { return ("launch", elapsed / 0.13, dir) }
            let f = clampValue((elapsed - 0.13) / flight, 0, 1)
            return ("rebound", f, f < 0.54 ? dir : -dir)
        case .reachUp: return ("reach", t, dir)
        case .catchLow: return ("catch", t, dir)
        case .rub, .focus, .stretch, .sniff, .nuzzle, .arch, .flick, .recoil, .belly: return (action.rawValue, t, dir)
        case .walk, .run, .stalk:
            let clip = action == .run && dash ? "sprint" : action.rawValue
            return (clip, normPhase(distance / (CGFloat(Gait.stride(clip)) * scale)), dir)
        case .turn: return ("turn", t, dir)
        case .held:
            return elapsed < 0.30 ? ("lift", elapsed / 0.30, dir) : ("held", normPhase((elapsed - 0.30) / 1.4), dir)
        case .look: return ("look", attention, dir)
        case .jump:
            let u = 1 - (duration - elapsed) / flight
            if u < 0 { return ("launch", elapsed / preparation, dir) }
            if released { return ("fall", u, dir) }
            let apex = clampValue(apexPhase, 0.2, 0.8)
            let f = u < apex ? 0.5 * u / apex : 0.5 + 0.5 * (u - apex) / (1 - apex)
            return (bound ? "bound" : "jump", f, dir)
        case .land, .swat: return (action.rawValue, t, dir)
        case .sleep: return (nap ? "loaf" : "sleep", normPhase(elapsed / 2.5), dir)
        case .wake: return (nap ? "settle" : "curl", 1 - t, dir)
        case .idle: return ("idle", normPhase(elapsed / 1.65), dir)
        case .groom, .curl: return (action == .curl && nap ? "settle" : action.rawValue, t, dir)
        }
    }
}
