import SwiftUI

enum Toy: String, CaseIterable {
    case none = "Aucun"
    case laser = "Laser"
    case yarn = "Pelote"
    case feather = "Plume"
}

struct Controls: View {
    let owner: PralineController
    @State private var choosing = false
    @State var settings = false
    @State var inside: Bool
    @State var sound: Bool
    @State var coat: Coat
    @State var icons: Bool
    @State var windows: Bool
    @State var size: Int
    @State var toy: Toy
    @State var paused: Bool

    init(_ c: PralineController) {
        owner = c
        _inside = State(initialValue: c.interior.enabled)
        _sound = State(initialValue: c.voice.enabled)
        _coat = State(initialValue: c.view.art.coat)
        _icons = State(initialValue: c.desktop.enabled)
        _windows = State(initialValue: c.windowsEnabled)
        _size = State(initialValue: Int(c.cat.scale * 100))
        _toy = State(initialValue: c.toy)
        _paused = State(initialValue: c.paused)
    }

    private func setting(_ label: String, _ enabled: Binding<Bool>, _ symbol: String) -> some View {
        HStack(spacing: 10) {
            Image(systemName: symbol).frame(width: 19).foregroundStyle(.secondary)
            Text(label)
            Spacer()
            Toggle(label, isOn: enabled).labelsHidden()
        }
        .frame(minHeight: 25)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 11) {
            HStack {
                Label("Praline", systemImage: "pawprint.fill").font(.title2.bold()).foregroundStyle(.primary)
                Spacer()
                Button(paused ? "Reprendre" : "Pause", systemImage: paused ? "play.fill" : "pause.fill") {
                    paused.toggle()
                    owner.paused = paused
                    owner.save()
                    if paused {
                        owner.effect.orderOut(nil)
                        owner.voice.stop()
                    }
                }
                Button {
                    owner.controls.orderOut(nil)
                } label: {
                    Image(systemName: "xmark.circle.fill").font(.title3).foregroundStyle(.secondary)
                }.buttonStyle(.plain).accessibilityLabel("Fermer")
            }
            if !choosing {
                Picker("Vue", selection: $settings) {
                    Text("Mon chat").tag(false)
                    Text("Réglages").tag(true)
                }.labelsHidden().pickerStyle(.segmented).frame(maxWidth: .infinity)
            }
            if choosing {
                Catalogue(coat: coat) { next in
                    if let next {
                        coat = next
                        owner.changeCoat(next)
                    }
                    choosing = false
                }
            } else {
                if !settings {
                    Button {
                        choosing = true
                    } label: {
                        HStack(spacing: 8) {
                            Portrait(kind: coat, width: 146)
                            VStack(alignment: .leading, spacing: 4) {
                                Text(coat.title).font(.headline).fixedSize(horizontal: false, vertical: true)
                                Text(coat.traits.rawValue).font(.callout).foregroundStyle(.secondary)
                                Label("Choisir un chat", systemImage: "square.grid.2x2").foregroundStyle(
                                    Color.accentColor
                                )
                                .font(.callout.weight(.medium)).padding(.top, 3)
                            }
                            Spacer()
                            Image(systemName: "chevron.right").foregroundStyle(.secondary).padding(.trailing, 12)
                        }.frame(maxWidth: .infinity, minHeight: 106).background(
                            .primary.opacity(0.055), in: RoundedRectangle(cornerRadius: 16))
                    }.buttonStyle(.plain)
                    TimelineView(.periodic(from: .now, by: 0.4)) { _ in
                        CareView(owner: owner, cat: owner.cat)
                    }
                } else {
                    Picker("Taille", selection: $size) {
                        Text("Petit").tag(100)
                        Text("Moyen").tag(160)
                        Text("Grand").tag(225)
                    }.pickerStyle(.segmented).onChange(of: size) { _, value in owner.resize(value) }
                    Divider()
                    setting("Icônes du Bureau", $icons, "square.grid.2x2")
                        .onChange(of: icons) { _, value in owner.setIcons(value) }
                    setting("Rebords des fenêtres", $windows, "macwindow")
                        .onChange(of: windows) { _, value in owner.windowsEnabled = value }
                    setting("Explorer les éléments des apps", $inside, "rectangle.on.rectangle")
                        .disabled(!windows).onChange(of: inside) {
                            _, value in
                            owner.interior.enabled = value
                            if value && !AXIsProcessTrusted() { owner.interior.request() }
                            owner.refresh()
                        }
                    if inside && windows {
                        TimelineView(.periodic(from: .now, by: 1)) { _ in
                            if AXIsProcessTrusted() {
                                let count = owner.interior.surfaces.count
                                Text(
                                    count == 0
                                        ? "Accès autorisé · Aucun rebord repéré"
                                        : count == 1
                                            ? "Accès autorisé · 1 rebord repéré"
                                            : "Accès autorisé · \(count) rebords repérés"
                                )
                                .font(.callout).foregroundStyle(.secondary)
                            } else {
                                Button("Autoriser Praline dans Accessibilité…") {
                                    owner.controls.orderOut(nil)
                                    owner.interior.request()
                                }.buttonStyle(
                                    .link)
                            }
                        }
                    }
                    setting("Sons du chat", $sound, "speaker.wave.2").onChange(of: sound) { _, value in
                        owner.voice.enabled = value
                    }
                    Divider()
                    Picker("Jouets", selection: $toy) {
                        ForEach(Toy.allCases, id: \.self) { Text($0.rawValue).tag($0) }
                    }.pickerStyle(.segmented).onChange(of: toy) { _, value in owner.toy = value }
                    VStack(alignment: .leading, spacing: 5) {
                        Label("Clic gauche pour le caresser", systemImage: "hand.raised")
                        Label("Clic droit maintenu pour le porter", systemImage: "hand.draw")
                        Label("Deux allers-retours pour l’appeler", systemImage: "cursorarrow.motionlines")
                    }
                    .font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                }
                Spacer(minLength: 0)
                Divider()
                HStack {
                    Button("Rappeler au Dock", systemImage: "arrow.down.to.line") { owner.recall() }
                    Spacer()
                    Button("Quitter") { NSApplication.shared.terminate(nil) }
                }
            }
        }
        .toggleStyle(.switch).controlSize(.regular).padding(22).frame(width: 436, height: 570, alignment: .top)
        .background(Color(nsColor: .windowBackgroundColor), in: RoundedRectangle(cornerRadius: 22))
        .overlay(RoundedRectangle(cornerRadius: 22).stroke(.primary.opacity(0.13), lineWidth: 1))
        .clipShape(RoundedRectangle(cornerRadius: 22))
    }
}

struct Portrait: View {
    let kind: Coat
    let width: CGFloat
    var body: some View {
        if let root = Bundle.main.resourceURL,
            let photo = NSImage(contentsOf: root.appendingPathComponent("Portraits/" + kind.rawValue + ".png"))
        {
            Image(nsImage: photo).resizable().scaledToFit().frame(width: width, height: width * 0.75)
                .offset(y: -0.085 * width).frame(height: width * 0.59).clipped().accessibilityHidden(true)
        }
    }
}

struct Catalogue: View {
    let coat: Coat
    let select: (Coat?) -> Void
    @State private var query = ""
    @State private var page = 0

    var matches: [Coat] {
        let q = query.trimmingCharacters(in: .whitespacesAndNewlines)
        return Coat.allCases.filter {
            q.isEmpty || $0.title.localizedStandardContains(q) || $0.rawValue.localizedCaseInsensitiveContains(q)
        }
    }
    var body: some View {
        let results = matches
        let n = max(1, (results.count + 8) / 9)
        VStack(spacing: 10) {
            HStack {
                Button {
                    select(nil)
                } label: {
                    Image(systemName: "chevron.left")
                }.accessibilityLabel("Retour")
                TextField("Rechercher parmi les " + String(Coat.allCases.count) + " chats", text: $query)
                    .textFieldStyle(.roundedBorder)
                    .onChange(of: query) { _, _ in page = 0 }
            }
            if results.isEmpty { Text("Aucun chat trouvé").foregroundStyle(.secondary).padding() }
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 8), count: 3), spacing: 9) {
                ForEach(Array(results.dropFirst(page * 9).prefix(9))) { kind in
                    Button {
                        select(kind)
                    } label: {
                        VStack(spacing: 1) {
                            Portrait(kind: kind, width: 115)
                            Text(kind.title).font(.system(size: 12, weight: .medium)).multilineTextAlignment(.center)
                                .lineLimit(2).minimumScaleFactor(0.82).frame(height: 32)
                        }.frame(maxWidth: .infinity, minHeight: 112)
                            .background(
                                kind == coat ? Color.accentColor.opacity(0.14) : Color.primary.opacity(0.053),
                                in: RoundedRectangle(cornerRadius: 13)
                            )
                            .overlay(
                                RoundedRectangle(cornerRadius: 13).stroke(
                                    kind == coat ? Color.accentColor : Color.clear, lineWidth: 1.6))
                    }.buttonStyle(.plain).help(kind.traits.rawValue)
                }
            }
            Spacer(minLength: 0)
            HStack {
                Button("Précédent") { page -= 1 }.disabled(page == 0)
                Spacer()
                Text(String(page + 1) + " / " + String(n)).monospacedDigit().foregroundStyle(.secondary)
                Spacer()
                Button("Suivant") { page += 1 }.disabled(page + 1 >= n)
            }
        }
    }
}

struct CallGesture {
    var previous: CGFloat?
    var sign: CGFloat = 0
    var turns = 0
    var last = 0.0

    mutating func sample(_ x: CGFloat, _ now: Double) -> Bool {
        guard let old = previous, now - last < 0.36 else {
            previous = x
            last = now
            turns = 0
            sign = 0
            return false
        }
        let dx = x - old
        if abs(dx) < 17 { return false }
        let heading: CGFloat = dx > 0 ? 1 : -1
        if sign != 0 && sign != heading { turns += 1 }
        sign = heading
        previous = x
        last = now
        if turns < 3 { return false }
        previous = nil
        return true
    }
}

final class ToyView: NSView {
    weak var owner: PralineController?
    var string = CGPoint.zero
    var beam = CGPoint.zero
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func mouseDown(with event: NSEvent) {
        owner?.moveBall(NSEvent.mouseLocation, at: event.timestamp, phase: event.type)
    }
    override func mouseDragged(with event: NSEvent) {
        owner?.moveBall(NSEvent.mouseLocation, at: event.timestamp, phase: event.type)
    }
    override func mouseUp(with event: NSEvent) {
        owner?.moveBall(NSEvent.mouseLocation, at: event.timestamp, phase: event.type)
    }
    func reset() {
        sway = 0
        speed = 0
        wing = 0
        beam = .zero
        yarn = nil
    }
    func lightTrail(from start: CGPoint, to end: CGPoint, dt: Double) {
        let amount = 1 - exp(-dt * 37)
        let x = start.x - end.x
        let y = start.y - end.y
        let ratio = min(1, 47 / max(1, hypot(x, y)))
        beam.x += (x * ratio - beam.x) * amount
        beam.y += (y * ratio - beam.y) * amount
    }
    private let images = NSCache<NSString, NSImage>()
    private var sway: CGFloat = 0
    private var speed: CGFloat = 0
    var wing: CGFloat = 0
    var toyScale: CGFloat = 1

    func flutter(delta: CGFloat, dt: CGFloat, now: TimeInterval) {
        let drag = clampValue(delta / max(0.001, dt) / 700, -1, 1)
        let h = min(dt, 0.04)
        speed += ((drag - sway) * 105 - speed * 14) * h
        sway += speed * h
        wing = 0.49 * sin(now * 5.7) + sway * 1.6
    }
    func prop(_ name: String, _ angle: CGFloat, _ radius: CGFloat) {
        let i = Int(48 * normPhase(angle / (2 * CGFloat.pi))) % 48
        let key = name + "-" + String(i)
        var image = images.object(forKey: key as NSString)
        if image == nil, let url = Bundle.main.url(forResource: key, withExtension: "png", subdirectory: "Jouets"),
            let loaded = NSImage(contentsOf: url)
        {
            images.setObject(loaded, forKey: key as NSString)
            image = loaded
        }
        image?.draw(in: CGRect(x: 72 - radius, y: 72 - radius, width: radius * 2, height: radius * 2))
    }
    var yarn: Yarn?
    var toy = Toy.none
    var pulse: CGFloat = 1

    override func draw(_ dirty: NSRect) {
        NSColor.clear.setFill()
        bounds.fill(using: .copy)
        if pulse < 1 {
            let r = 9 + 52 * pulse
            let ring = NSBezierPath(ovalIn: CGRect(x: 72 - r, y: 72 - r, width: r * 2, height: r * 2))
            NSColor.systemTeal.withAlphaComponent(0.16 * (1 - pulse)).setFill()
            ring.fill()
            NSColor.systemTeal.withAlphaComponent(1 - pulse).setStroke()
            ring.lineWidth = 3
            ring.stroke()
        }
        if toy == .yarn, let ball = yarn {
            let r = ball.radius
            let tail = NSBezierPath()
            let side: CGFloat = ball.trail
            if ball.floorGap < r && ball.grip == nil {
                let shadow = NSGradient(
                    starting: NSColor.black.withAlphaComponent(0.35 * (1 - ball.floorGap / r)), ending: .clear)!
                shadow.draw(
                    in: NSRect(x: 72 - r * 1.35, y: 72 - r * 1.19 - ball.floorGap, width: r * 2.7, height: r * 0.36),
                    relativeCenterPosition: .zero)
            }
            tail.move(to: CGPoint(x: 72 - side * r * 0.42, y: 72 - r * 0.5))
            tail.curve(
                to: CGPoint(x: 72 + (side * 1.8 - 0.98) * r, y: 72 - r * (0.83 + 0.38 * ball.swing)),
                controlPoint1: CGPoint(x: 72 + side * r, y: 72 - r * 1.45),
                controlPoint2: CGPoint(x: 72 + side * r * 2, y: 72 - r * (0.6 + 0.25 * sin(ball.angle))))
            tail.lineWidth = max(1, r * 0.12)
            tail.lineCapStyle = .round
            NSColor(calibratedRed: 0.73, green: 0.12, blue: 0.24, alpha: 1).setStroke()
            tail.stroke()
            NSGraphicsContext.saveGraphicsState()
            if let g = NSGraphicsContext.current?.cgContext {
                g.translateBy(x: 72, y: 72 - r * ball.compression)
                g.scaleBy(x: 1 + ball.compression * 0.57, y: 1 - ball.compression)
                g.translateBy(x: -72, y: -72)
            }
            prop("laine", ball.angle, r * 1.10)
            NSGraphicsContext.restoreGraphicsState()
        } else if toy == .laser {
            if hypot(beam.x, beam.y) > 1 {
                for i in 1...8 {
                    let k = CGFloat(i) / 8
                    NSColor.systemRed.withAlphaComponent(0.28 * (1 - k)).setFill()
                    let radius = 3.2 - 2.6 * k
                    NSBezierPath(
                        ovalIn: CGRect(
                            x: 72 + k * beam.x - radius, y: 72 + k * beam.y - radius, width: radius * 2,
                            height: radius * 2)
                    ).fill()
                }
            }
            let glow = NSGradient(colors: [
                .white, .systemRed, NSColor.systemRed.withAlphaComponent(0.32), NSColor.systemRed.withAlphaComponent(0),
            ])!
            glow.draw(in: NSRect(x: 61, y: 61, width: 22, height: 22), relativeCenterPosition: .zero)
            NSColor.white.setFill()
            NSBezierPath(ovalIn: NSRect(x: 70.5, y: 70.5, width: 3, height: 3)).fill()
        } else if toy == .feather {
            let r = max(17, 21 * toyScale)
            let tilt = -0.39 + 0.32 * sin(wing)
            let foot = CGPoint(x: 72 + sin(tilt) * r * 0.875, y: 72 - cos(tilt) * r * 0.875)
            let cord = NSBezierPath()
            cord.move(to: CGPoint(x: 72 + string.x, y: 72 + string.y))
            cord.curve(
                to: foot, controlPoint1: CGPoint(x: 72 + string.x * 0.72, y: 72 + string.y * 0.62),
                controlPoint2: CGPoint(x: foot.x - 4 * sway, y: foot.y + 8))
            cord.lineWidth = 1.5
            NSColor.white.withAlphaComponent(0.64).setStroke()
            cord.stroke()
            cord.lineWidth = 0.85
            NSColor(calibratedRed: 0.14, green: 0.29, blue: 0.34, alpha: 0.91).setStroke()
            cord.stroke()
            prop("plume", wing, r)
            NSColor(calibratedRed: 0.9, green: 0.59, blue: 0.2, alpha: 1).setFill()
            NSBezierPath(ovalIn: CGRect(x: foot.x - 2.2, y: foot.y - 2.2, width: 4.4, height: 4.4)).fill()
        }
    }
}

private struct CareView: View {
    let owner: PralineController
    let cat: Cat
    private func meter(_ name: String, _ value: CGFloat, _ color: Color) -> some View {
        VStack(spacing: 4) {
            HStack {
                Text(name)
                Spacer()
                Text(value, format: .percent.precision(.fractionLength(0))).monospacedDigit().foregroundStyle(
                    .secondary)
            }
            GeometryReader { proxy in
                Capsule().fill(.primary.opacity(0.07)).overlay(alignment: .leading) {
                    Capsule().fill(value < 0.20 ? Color.red : color).frame(width: proxy.size.width * value)
                }
            }.frame(height: 6).accessibilityLabel(name).accessibilityValue(Text(value, format: .percent))
        }.font(.callout)
    }
    private func serve(_ kind: Treat, _ name: String, _ symbol: String, _ color: Color) -> some View {
        let wait = kind == .mint && cat.needs.cooldown > 0
        let full = (kind == .food && cat.needs.food > 0.996) || (kind == .water && cat.needs.water > 0.996)
        return Button {
            owner.offer(kind)
        } label: {
            VStack(spacing: 5) {
                Image(systemName: symbol).font(.system(size: 19, weight: .medium)).foregroundStyle(color)
                Text(
                    wait
                        ? String(Int(ceil(cat.needs.cooldown))) + " s"
                        : full ? (kind == .food ? "Rassasié" : "Désaltéré") : name
                )
                .font(.callout.weight(.medium))
            }.frame(maxWidth: .infinity, minHeight: 56).background(
                color.opacity(0.10), in: RoundedRectangle(cornerRadius: 12))
        }.buttonStyle(.plain).disabled(wait || full || cat.busy).help(kind == .mint ? "Herbe-aux-chats" : name)
    }
    var body: some View {
        let n = cat.needs
        let m = n.memory
        VStack(alignment: .leading, spacing: 11) {
            HStack {
                Text("Humeur").font(.headline)
                Spacer()
                Text(cat.mood).foregroundStyle(.secondary)
            }
            HStack(spacing: 22) {
                meter("Satiété", n.food, .orange)
                meter("Hydratation", n.water, .blue)
            }
            HStack(spacing: 22) {
                meter("Énergie", cat.energy, .green)
                meter("Confiance", cat.trust, .purple)
            }
            HStack(spacing: 8) {
                serve(.food, "Nourrir", "fork.knife", .orange)
                serve(.water, "Faire boire", "drop.fill", .blue)
                serve(.mint, "Cataire", "leaf.fill", .green)
            }
            Divider()
            HStack {
                Label("Mémoire", systemImage: "brain.head.profile").font(.headline)
                Spacer()
                Text(m.count == 1 ? "1 expérience" : "\(m.count) expériences").monospacedDigit().foregroundStyle(
                    .secondary)
            }
            VStack(alignment: .leading, spacing: 5) {
                if let cue = m.strongest, let last = m.last {
                    let liked = m.affinity(cue) >= 0
                    Text((liked ? "Il apprécie " : "Il évite ") + cue.name).fontWeight(.medium)
                    let gain = Int((m.change * 100).rounded())
                    Text(
                        last.name.prefix(1).uppercased() + String(last.name.dropFirst()) + "  " + (gain > 0 ? "+" : "")
                            + "\(gain) pts d’affinité"
                    )
                    .foregroundStyle(.secondary)
                    if m.attempts > 0 {
                        Text("Cibles touchées   \(m.contacts) sur \(m.attempts)").foregroundStyle(.secondary)
                    }
                } else {
                    Text("Il apprend à te connaître.").fontWeight(.medium)
                    Text("Essaie une caresse ou propose-lui un jeu.").foregroundStyle(.secondary)
                }
            }.font(.callout)
        }
    }
}
