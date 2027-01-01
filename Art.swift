import AppKit

final class Art {
    private var animator = Animator()
    private(set) var paw: CGPoint?
    private let cache = NSCache<NSString, NSImage>()
    private let root: URL
    private var grips = [String: [[CGFloat]]]()
    private var clips: [String: Int] = [:]
    var coat: Coat {
        didSet {
            UserDefaults.standard.set(coat.rawValue, forKey: "Pelage")
            animator = Animator()
            cache.removeAllObjects()
            load()
        }
    }

    init() {
        root = Bundle.main.resourceURL!.appendingPathComponent("Frames")
        let chosen = UserDefaults.standard.string(forKey: "Pelage")
        coat = Coat.allCases.first { $0.rawValue == chosen } ?? .maine
        cache.countLimit = 64
        load()
    }

    private func load() {
        let data = try? Data(contentsOf: root.appendingPathComponent(coat.body + "/clips.json"))
        if let file = try? Data(contentsOf: root.appendingPathComponent(coat.body + "/grip.json")) {
            grips = (try? JSONDecoder().decode([String: [[CGFloat]]].self, from: file)) ?? [:]
        }
        clips = data.flatMap { try? JSONDecoder().decode([String: Int].self, from: $0) } ?? [:]
    }

    func grip(_ clip: String, _ phase: CGFloat) -> CGPoint {
        guard let list = grips[clip], !list.isEmpty else { return CGPoint(x: 0, y: 95) }
        let pair = list[max(0, min(list.count - 1, Int(phase * CGFloat(list.count))))]
        return CGPoint(x: pair[0], y: pair[1])
    }
    func animate(_ cat: Cat, point: CGPoint, rubbing: Bool, now: Double) -> NSImage {
        paw = nil
        let (clip, phase, direction) = cat.frame
        let relative = SIMD2<Float>(
            Float((point.x - cat.pos.x) * direction / cat.scale), Float((point.y - cat.pos.y) / cat.scale))
        let dx = abs(cat.target.x - cat.start.x)
        let dy = cat.target.y - cat.start.y
        let slope = Float(atan2(dy, max(88 * cat.scale, dx)))
        let spring = Float(min(1, (cat.height + abs(dy)) / (240 * cat.scale)))
        if let motion = animator.sample(
            clip, phase: Float(phase), short: !coat.long, point: relative, rubbing: rubbing, now: now,
            gesture: cat.gesture, slope: slope, spring: spring)
        {
            let frame = render(clip, Float(phase), style: coat, motion: motion) { tip in
                self.paw = CGPoint(x: cat.pos.x + direction * tip.x * cat.scale, y: cat.pos.y + tip.y * cat.scale)
            }
            let image = NSImage(size: NSSize(width: 192, height: 144))
            image.addRepresentation(frame)
            return image
        }
        animator.remember(clip, Float(phase), short: !coat.long)
        return frame(clip, phase)
    }
    func frame(_ clip: String, _ phase: CGFloat) -> NSImage {
        guard let count = clips[clip], count > 0 else { fatalError("Animation absente — " + clip) }
        let index = min(count - 1, max(0, Int(phase * CGFloat(count))))
        let key = "\(clip)-\(index)"
        if let hit = cache.object(forKey: key as NSString) { return hit }
        let image: NSImage
        if coat.baked {
            let url = root.appendingPathComponent(coat.rawValue + "/" + key + ".png")
            guard let loaded = NSImage(contentsOf: url) else { fatalError("Rendu absent — " + key) }
            image = loaded
        } else {
            let rep = render(clip, Float(index) / Float(max(1, count - 1)), style: coat)
            image = NSImage(size: NSSize(width: 192, height: 144))
            image.addRepresentation(rep)
        }
        image.size = NSSize(width: 192, height: 144)
        cache.setObject(image, forKey: key as NSString)
        return image
    }
}
