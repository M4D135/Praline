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
        _inside = State(initialValue: c.interior.enabled && AXIsProcessTrusted())
        _sound = State(initialValue: c.voice.enabled)
        _coat = State(initialValue: c.view.art.coat)
        _icons = State(initialValue: c.desktop.enabled)
        _windows = State(initialValue: c.windowsEnabled)
        _size = State(initialValue: Int(c.cat.scale * 100))
        _toy = State(initialValue: c.toy)
        _paused = State(initialValue: c.paused)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 11) {
            HStack {
                Label("Praline", systemImage: "pawprint.fill").font(.title2.bold())
                Spacer()
                Button(paused ? "Reprendre" : "Pause", systemImage: paused ? "play.fill" : "pause.fill") {
                    paused.toggle()
                    owner.paused = paused
                    if paused {
                        owner.effect.orderOut(nil)
                        owner.voice.stop()
                    }
                }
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
                Button {
                    choosing = true
                } label: {
                    HStack(spacing: 8) {
                        Portrait(kind: coat, width: 146)
                        VStack(alignment: .leading, spacing: 4) {
                            Text(coat.title).font(.headline).fixedSize(horizontal: false, vertical: true)
                            Text(coat.traits.rawValue).font(.callout).foregroundStyle(.secondary)
                            Label("Choisir un chat", systemImage: "square.grid.2x2").foregroundStyle(Color.accentColor)
                                .font(.callout.weight(.medium)).padding(.top, 3)
                        }
                        Spacer()
                        Image(systemName: "chevron.right").foregroundStyle(.secondary).padding(.trailing, 12)
                    }.frame(maxWidth: .infinity, minHeight: 106).background(
                        .primary.opacity(0.055), in: RoundedRectangle(cornerRadius: 16))
                }.buttonStyle(.plain)
                Picker("Taille", selection: $size) {
                    Text("Petit").tag(60)
                    Text("Moyen").tag(100)
                    Text("Grand").tag(160)
                }.pickerStyle(.segmented).onChange(of: size) { _, value in owner.resize(value) }
                Divider()
                Toggle("Sauter sur les icônes du Bureau", isOn: $icons).frame(maxWidth: .infinity, alignment: .leading)
                    .onChange(of: icons) { _, value in owner.setIcons(value) }
                Toggle("Grimper sur les fenêtres", isOn: $windows).frame(maxWidth: .infinity, alignment: .leading)
                    .onChange(of: windows) { _, value in owner.windowsEnabled = value }
                Toggle("Explorer les éléments des apps", isOn: $inside).disabled(!windows).onChange(of: inside) {
                    _, value in
                    owner.interior.enabled = value
                    if value && !AXIsProcessTrusted() { owner.interior.request() }
                    owner.refresh()
                }
                Toggle("Ronronnements et feulements", isOn: $sound).onChange(of: sound) { _, value in
                    owner.voice.enabled = value
                }
                Picker("Jouets", selection: $toy) {
                    ForEach(Toy.allCases, id: \.self) { Text($0.rawValue).tag($0) }
                }.pickerStyle(.segmented).onChange(of: toy) { _, value in owner.toy = value }
                Label(
                    "Deux allers-retours pour l’appeler. Clique ou caresse à l’horizontale. Glisse vers le haut pour le porter.",
                    systemImage: "cursorarrow.motionlines"
                )
                .font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                Divider()
                HStack {
                    Button("Rappeler au Dock", systemImage: "arrow.down.to.line") { owner.recall() }
                    Spacer()
                    Button("Quitter") { NSApplication.shared.terminate(nil) }
                }
            }
        }
        .toggleStyle(.switch).controlSize(.regular).padding(20).frame(width: 422, height: 564, alignment: .top)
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
        if toy == .yarn, let ctx = NSGraphicsContext.current?.cgContext {
            yarn?.draw(ctx)
        } else if toy == .laser {
            let glow = NSGradient(colors: [.white, .systemRed, .systemRed.withAlphaComponent(0)])!
            glow.draw(in: NSRect(x: 62, y: 62, width: 20, height: 20), relativeCenterPosition: .zero)
            NSColor.red.setFill()
            NSBezierPath(ovalIn: NSRect(x: 69, y: 69, width: 6, height: 6)).fill()
        } else if toy == .feather {
            let feather =
                NSImage(systemSymbolName: "feather.fill", accessibilityDescription: nil)
                ?? NSImage(systemSymbolName: "leaf.fill", accessibilityDescription: nil)
            let config = NSImage.SymbolConfiguration(paletteColors: [.systemPink, .systemOrange])
            feather?.withSymbolConfiguration(config)?.draw(in: NSRect(x: 51, y: 51, width: 31, height: 31))
        }
    }
}
