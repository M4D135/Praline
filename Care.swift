import AppKit

enum Treat: String, CaseIterable {
    case food = "repas"
    case water = "eau"
    case mint = "cataire"
    var cue: Cue { self == .food ? .food : self == .water ? .water : .mint }
}

enum Cue: String, Codable, CaseIterable {
    case head, back, belly, tail, pointer, laser, yarn, feather, food, water, mint
    var name: String {
        switch self {
        case .head: return "les caresses sur la tête"
        case .back: return "les caresses sur le dos"
        case .belly: return "les caresses sur le ventre"
        case .tail: return "les caresses sur la queue"
        case .pointer: return "le jeu au pointeur"
        case .laser: return "le laser"
        case .yarn: return "la pelote"
        case .feather: return "la plume"
        case .food: return "les repas"
        case .water: return "la gamelle d’eau"
        case .mint: return "le jeu avec la cataire"
        }
    }
}

// Sparse cue units plus three recurrent context units. The output is the expected
// reward of approaching the cue. Train on outcomes, never on a render tick.
struct Memory: Codable {
    private var weights = [String: Double]()
    private var context = [Double](repeating: 0, count: 3)
    private var readout = [Double](repeating: 0, count: 3)
    private(set) var count = 0
    private(set) var last: Cue?
    private(set) var change = 0.0
    private(set) var contacts = 0
    private(set) var attempts = 0
    var strongest: Cue? {
        Cue.allCases.filter { weights[$0.rawValue] != nil }.max { abs(affinity($0)) < abs(affinity($1)) }
    }
    func affinity(_ cue: Cue) -> Double { tanh(weights[cue.rawValue, default: 0]) }
    private func hidden(_ energy: CGFloat, _ irritation: CGFloat, _ need: CGFloat) -> [Double] {
        let input = [Double(energy - 0.5), Double(min(1, irritation)), Double(need)]
        return input.indices.map { tanh(0.82 * input[$0] + 0.35 * context[$0] - 0.12 * context[($0 + 1) % 3]) }
    }
    private func value(_ cue: Cue, _ h: [Double]) -> Double {
        tanh(weights[cue.rawValue, default: 0] + zip(h, readout).reduce(0) { $0 + $1.0 * $1.1 })
    }
    func predict(_ cue: Cue, _ energy: CGFloat, _ irritation: CGFloat, _ need: CGFloat = 0) -> CGFloat {
        CGFloat(value(cue, hidden(energy, irritation, need)))
    }
    mutating func learn(_ cue: Cue, reward: Double, energy: CGFloat, irritation: CGFloat, need: CGFloat = 0) {
        let before = affinity(cue)
        let h = hidden(energy, irritation, need)
        let prediction = value(cue, h)
        let error = (reward - prediction) * (1 - prediction * prediction)
        let w = weights[cue.rawValue, default: 0] + 0.33 * error
        weights[cue.rawValue] = min(1.35, max(-1.35, w))
        for i in h.indices { readout[i] = min(0.15, max(-0.15, readout[i] + 0.035 * error * h[i])) }
        context = h
        last = cue
        change = affinity(cue) - before
        count += 1
        if [.pointer, .laser, .feather, .yarn].contains(cue) {
            attempts += 1
            if reward > 0 { contacts += 1 }
        }
    }
}

struct Needs: Codable {
    var food: CGFloat = 0.55
    var water: CGFloat = 0.64
    var cooldown: CGFloat = 0
    var memory = Memory()
    var lastMeal: TimeInterval?
    var lastDrink: TimeInterval?
    mutating func advance(_ dt: CGFloat, effort: CGFloat = 1) {
        let time = max(0, min(dt, 8 * 3600))
        food = max(0, food - time * effort / 21600)
        water = max(0, water - time * effort / 14400)
        cooldown = max(0, cooldown - time)
    }
}

struct Diary: Codable {
    let needs: Needs
    let energy, trust, stimulation: CGFloat
    let date: TimeInterval
    let paused: Bool
}

struct Serving {
    let kind: Treat
    let position: CGPoint
    let stop: CGFloat
    let start: CGFloat
    let direction: CGFloat
    let turn, alert, travel, consume: CGFloat
    let lively: Bool
    let need: CGFloat
    var arrival: CGFloat { turn + alert + travel }
    func fraction(_ t: CGFloat) -> CGFloat { clampValue((t - arrival) / consume, 0, 1) }
    func progress(_ t: CGFloat) -> CGFloat {
        let raw = clampValue((fraction(t) - 0.16) / 0.67, 0, 1)
        return raw * raw * (3 - 2 * raw)
    }
    func frame(_ t: CGFloat, scale: CGFloat, dir: CGFloat) -> (String, CGFloat, CGFloat) {
        if t < turn { return ("turn", t / turn, dir) }
        let s = t - turn
        if s < alert { return (kind == .food ? "eager" : "look", s / alert, direction) }
        if t < arrival {
            let film = kind == .food ? "run" : "walk"
            let u = (s - alert) / travel
            let distance = abs(stop - start) * u * u * (3 - 2 * u) / scale
            return (film, normPhase(distance / CGFloat(Gait.stride(film))), direction)
        }
        let f = fraction(t)
        if kind != .mint { return (kind == .food ? "eat" : "drink", f, direction) }
        if f < 0.17 { return ("sniff", f / 0.17, direction) }
        if f < 0.42 { return ("rub", (f - 0.17) / 0.25, direction) }
        if lively {
            if f < 0.57 { return ("curl", (f - 0.42) / 0.15, direction) }
            if f < 0.80 { return ("wriggle", (f - 0.57) / 0.23, direction) }
            return ("curl", (1 - f) / 0.20, direction)
        }
        if f < 0.63 { return ("settle", (f - 0.42) / 0.21, direction) }
        if f < 0.82 { return ("loaf", (f - 0.63) / 0.19, direction) }
        return ("settle", (1 - f) / 0.18, direction)
    }
}

extension Cat {
    var busy: Bool { serving != nil || ordered != nil }
    var mood: String {
        if let s = serving {
            switch s.kind {
            case .food: return elapsed < s.arrival ? "Impatient" : "À table"
            case .water: return elapsed < s.arrival ? "En route vers l’eau" : "En train de boire"
            case .mint: return s.lively ? "Joueur" : "Détendu"
            }
        }
        if ordered != nil { return "En route" }
        if action == .request { return needs.water < needs.food ? "Il réclame de l’eau" : "Il réclame son repas" }
        if action == .sleep || action == .curl { return "Endormi" }
        if stimulation > 0.86 || action == .recoil { return "Agacé" }
        if needs.water < 0.22 { return "Assoiffé" }
        if needs.food < 0.22 { return "Affamé" }
        if energy < 0.29 { return "Fatigué" }
        if [.nuzzle, .arch].contains(action) { return "Câlin" }
        if [.swat, .catchLow, .reachUp, .stalk, .run].contains(action) { return "Joueur" }
        return trust > 0.55 ? "En confiance" : "Curieux"
    }
    func saveDiary(
        _ id: String, paused: Bool, at time: TimeInterval = Date().timeIntervalSince1970,
        store: UserDefaults = .standard
    ) {
        let record = Diary(
            needs: needs, energy: energy, trust: trust, stimulation: stimulation, date: time, paused: paused)
        if let data = try? JSONEncoder().encode(record) { store.set(data, forKey: "Chat.v1." + id) }
    }
    mutating func restoreDiary(
        _ id: String, at time: TimeInterval = Date().timeIntervalSince1970, store: UserDefaults = .standard
    ) {
        let d = store.data(forKey: "Chat.v1." + id).flatMap { try? JSONDecoder().decode(Diary.self, from: $0) }
        let absent: CGFloat = (d?.paused ?? false) ? 0 : max(0, time - (d?.date ?? time))
        needs = d?.needs ?? Needs()
        needs.advance(absent)
        energy = min(1, (d?.energy ?? 0.94) + absent / 3600)
        trust = d?.trust ?? 0.3
        stimulation = max(0, (d?.stimulation ?? 0) - absent * 0.062)
    }
    mutating func order(_ kind: Treat) {
        guard !busy, kind != .mint || needs.cooldown <= 0 else { return }
        ordered = kind
        if onFeet { serve() }
    }
    mutating func serve() {
        guard let kind = ordered else { return }
        clearPlans()
        if ground != floor && ground.width < 170 * scale {
            leap(to: floor, x: pos.x, drop: true)
            ordered = kind
            return
        }
        let sign: CGFloat = pos.x < ground.midX ? 1 : -1
        let space = max(0, (sign > 0 ? ground.maxX - pos.x : pos.x - ground.minX) / scale)
        let need = kind == .food ? 1 - needs.food : kind == .water ? 1 - needs.water : 1 - energy
        let response = needs.memory.predict(kind.cue, energy, stimulation, need)
        let lively =
            CGFloat.random(in: 0...1)
            < clampValue(0.21 + 0.38 * energy + 0.25 * response + 0.22 * (playfulness - 1), 0.17, 0.87)
        let reach: CGFloat = kind == .mint ? 37 : 49
        let route = max(0, min(space - reach - 18, kind == .food ? 156 : 102))
        let stop = pos.x + sign * route * scale
        let turn: CGFloat = sign == dir ? 0 : 0.44
        let urgency = clampValue(0.6 + 0.66 * need + 0.35 * response, 0.51, 1.56)
        let s = Serving(
            kind: kind, position: CGPoint(x: stop + sign * reach * scale, y: ground.maxY),
            stop: stop, start: pos.x, direction: sign, turn: turn,
            alert: kind == .food ? 0.48 / urgency : 0.37,
            travel: route < 1 ? 0 : max(0.21, route / (kind == .food ? 232 * urgency : 101)),
            consume: kind == .food ? 4.65 : kind == .water ? 4.1 : lively ? 7.9 : 9.3,
            lively: lively, need: need)
        serving = s
        begin(.care, for: s.arrival + s.consume)
    }
    mutating func attend(_ dt: CGFloat) {
        guard let s = serving else {
            begin(.idle, for: 0.6)
            return
        }
        if elapsed >= s.turn { dir = s.direction }
        let u = s.travel > 0 ? clampValue((elapsed - s.turn - s.alert) / s.travel, 0, 1) : 1
        pos.x = s.start + (s.stop - s.start) * u * u * (3 - 2 * u)
        let part = s.progress(elapsed) - s.progress(elapsed - dt)
        switch s.kind {
        case .food: needs.food = min(1, needs.food + part * 0.56)
        case .water: needs.water = min(1, needs.water + part * 0.68)
        case .mint:
            if part > 0 { needs.cooldown = 90 }
            stimulation = max(0, stimulation - 0.7 * part)
            energy = clampValue(energy + part * (s.lively ? -0.07 : 0.28), 0, 1)
        }
        if elapsed >= duration {
            if s.kind == .food { needs.lastMeal = Date().timeIntervalSince1970 }
            if s.kind == .water { needs.lastDrink = Date().timeIntervalSince1970 }
            let reward = s.kind == .mint ? (s.lively ? 0.78 : -0.31) : min(1, 0.24 + s.need * 1.1)
            needs.memory.learn(s.kind.cue, reward: reward, energy: energy, irritation: stimulation, need: s.need)
            trust = min(1, trust + 0.036)
            serving = nil
            begin(.idle, for: 1.55)
        }
    }
}

final class Dish: NSPanel {
    let picture = NSImageView()
    private var images = [String: NSImage]()
    init() {
        super.init(contentRect: .zero, styleMask: [.nonactivatingPanel, .borderless], backing: .buffered, defer: false)
        contentView = picture
        picture.imageScaling = .scaleProportionallyUpOrDown
        isOpaque = false
        backgroundColor = .clear
        isReleasedWhenClosed = false
        hasShadow = false
        ignoresMouseEvents = true
        hidesOnDeactivate = false
        level = NSWindow.Level(rawValue: NSWindow.Level.floating.rawValue + 1)
        collectionBehavior = [.canJoinAllSpaces, .stationary, .ignoresCycle, .fullScreenAuxiliary]
    }
    func show(_ cat: Cat) {
        guard let s = cat.serving else {
            if isVisible { orderOut(nil) }
            return
        }
        let k = s.kind == .mint ? 0 : Int(12 * s.progress(cat.elapsed))
        let key = s.kind.rawValue + "-" + String(k)
        if images[key] == nil, let u = Bundle.main.url(forResource: key, withExtension: "png", subdirectory: "Jouets") {
            images[key] = NSImage(contentsOf: u)
        }
        picture.image = images[key]
        let w = (s.kind == .mint ? 32.0 : 38.0) * cat.scale
        let bounds = CGRect(
            x: s.position.x - w / 2, y: s.position.y - w * (s.kind == .mint ? 0.36 : 0.25), width: w, height: w)
        if frame != bounds { setFrame(bounds, display: true) }
        alphaValue = clampValue(min(cat.elapsed / 0.14, (cat.duration - cat.elapsed) / 0.37), 0, 1)
        if !isVisible { orderFrontRegardless() }
    }
    override func constrainFrameRect(_ frameRect: NSRect, to screen: NSScreen?) -> NSRect { frameRect }
}
