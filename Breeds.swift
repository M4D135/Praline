import Foundation

// Each entry describes one representative coat. Traits are animation controls, not scores for real cats.
struct Coat: Hashable, Identifiable {
    let rawValue: String
    let title: String
    let long: Bool
    let coat: UInt32
    let eyes: UInt32
    let pattern: Pattern
    let shape: Shape
    let ears: Ears
    let tail: Float
    let traits: Traits
    var id: String { rawValue }
    var body: String { long ? "Maine" : "Roux" }
    var baked: Bool { rawValue == body }

    enum Pattern: Int { case natural, solid, tabby, pointed, mittens, spotted, tuxedo, van, ticked, wavy, naked, tiger, tortie, shaded, rosettes, wolf }
    enum Shape: Int { case medium, slender, round, flat, shortLegs, tall, compact, miniature }
    enum Ears: Int { case classic, wide, curl, fold, tuft }
    enum Traits: String {
        case gentle = "Doux et sociable", hunter = "Chasseur agile", lively = "Vif et curieux", patient = "Calme et patient"
        case close = "Très câlin", explorer = "Explorateur", playful = "Joueur et sociable", quiet = "Discret et observateur"
        var settings: (activity: CGFloat, affection: CGFloat, playfulness: CGFloat) {
            switch self {
            case .gentle: (0.92,1.21,1.14)
            case .hunter: (1.22,0.93,1.37)
            case .lively: (1.13,1.04,1.23)
            case .patient: (0.86,1.14,0.84)
            case .close: (0.92,1.36,1.04)
            case .explorer: (1.14,0.95,1.05)
            case .playful: (1.07,1.22,1.32)
            case .quiet: (0.94,1.02,0.92)
            }
        }
    }

    init(_ id: String, _ name: String, _ long: Bool, _ color: UInt32, _ pattern: Pattern, _ shape: Shape,
         _ traits: Traits, _ eyes: UInt32 = 0xe7b943, _ ears: Ears = .classic, _ tail: Float = 1) {
        rawValue=id; title=name; self.long=long; coat=color; self.pattern=pattern; self.shape=shape
        self.traits=traits; self.eyes=eyes; self.ears=ears; self.tail=tail
    }
    static let maine = Coat("Maine","Maine Coon",true,0x765034,.natural,.medium,.gentle)
    static let ginger = Coat("Roux","Chat de gouttière roux",false,0xda8337,.natural,.medium,.explorer)
    static let allCases: [Coat] = [.maine,.ginger] + catalogue.sorted { $0.title.localizedStandardCompare($1.title) == .orderedAscending }
    static let catalogue: [Coat] = [
        .init("ABY","Abyssin",false,0xbd6b35,.ticked,.slender,.lively,0x99b442,.wide),
        .init("ABT","American Bobtail",true,0x936a45,.tabby,.compact,.playful,0xc0ad57,.tuft,0.37),
        .init("ABS","American Bobtail à poil court",false,0x8e8477,.tabby,.compact,.playful,0x9ca558,.classic,0.34),
        .init("ACL","American Curl à poil long",true,0xc5ac93,.shaded,.medium,.playful,0x95b66d,.curl),
        .init("ACS","American Curl à poil court",false,0xb18a6a,.tabby,.medium,.playful,0x94b662,.curl),
        .init("ASH","American Shorthair",false,0xb8b8ba,.tabby,.round,.patient),
        .init("AWH","American Wirehair",false,0xbf7547,.wavy,.compact,.patient),
        .init("AUM","Australian Mist",false,0xd8b794,.spotted,.round,.gentle,0x92be68),
        .init("BAL","Balinais",true,0x5c4337,.pointed,.slender,.close,0x51aff1,.wide),
        .init("BEN","Bengal",false,0xe29d4c,.rosettes,.tall,.hunter,0xa9c75f),
        .init("BEL","Bengal à poil long",true,0xdeac6e,.rosettes,.tall,.hunter,0xc69d32),
        .init("RUS","Bleu russe",false,0x738399,.solid,.slender,.quiet,0x58c263,.wide),
        .init("JBS","Bobtail japonais",false,0xbb5827,.van,.slender,.playful,0xe6b956,.classic,0.26),
        .init("JBL","Bobtail japonais à poil long",true,0x4d423a,.van,.medium,.lively,0xc5bc46,.classic,0.25),
        .init("KBS","Bobtail des Kouriles",false,0x935434,.tabby,.compact,.hunter,0xdcb764,.classic,0.22),
        .init("KBL","Bobtail des Kouriles à poil long",true,0x9a8b7b,.tabby,.compact,.hunter,0xb98d43,.tuft,0.22),
        .init("BOM","Bombay",false,0x222020,.solid,.round,.close,0xff8f18),
        .init("BLH","British Longhair",true,0x9396a4,.solid,.round,.patient,0xeb962f),
        .init("BSH","British Shorthair",false,0x858d9a,.solid,.round,.patient,0xff9f33),
        .init("BUR","Burmese",false,0x6a4839,.solid,.round,.playful),
        .init("EUB","Burmese européen",false,0x987363,.solid,.medium,.close),
        .init("BML","Burmilla",false,0xb7b5b2,.shaded,.medium,.gentle,0x93d868),
        .init("BUL","Burmilla à poil long",true,0xb1a8ac,.shaded,.medium,.gentle,0x99cc6c),
        .init("CHA","Chartreux",false,0x697381,.solid,.compact,.quiet,0xfa9928),
        .init("CHS","Chausie",false,0xa78862,.ticked,.tall,.hunter,0xd7b751,.wide),
        .init("CHB","Cherubim",true,0x9a7564,.mittens,.round,.gentle,0x83c1e1),
        .init("CPS","Colorpoint Shorthair",false,0xbf7546,.pointed,.slender,.lively,0x51a5eb,.wide),
        .init("CRX","Cornish Rex",false,0xe3aa70,.wavy,.slender,.hunter,0x92b949,.wide),
        .init("CYM","Cymric",true,0x96806e,.tabby,.compact,.gentle,0xecab45,.classic,0.06),
        .init("CYT","Cymric avec queue",true,0x635247,.tuxedo,.compact,.gentle),
        .init("DRX","Devon Rex",false,0xae9584,.wavy,.miniature,.playful,0xadd36c,.wide),
        .init("DSP","Donskoy",false,0xc69985,.naked,.medium,.close,0x8cbb64,.wide),
        .init("EUR","Européen",false,0x967964,.tabby,.medium,.explorer,0x96be62),
        .init("EXO","Exotic Shorthair",false,0xe0b68a,.tuxedo,.flat,.patient,0xe79b39),
        .init("GRX","German Rex",false,0x9c806e,.wavy,.medium,.lively,0x94b260),
        .init("HAV","Havana Brown",false,0x53302a,.solid,.slender,.close,0x83bf5b,.wide),
        .init("HGL","Highlander",true,0xa38358,.spotted,.tall,.playful,0xd39b39,.curl,0.36),
        .init("HGS","Highlander à poil court",false,0xb08e67,.spotted,.tall,.playful,0xc8bc4e,.curl,0.31),
        .init("HIM","Himalayen",true,0x4f3932,.pointed,.flat,.patient,0x5fbdff),
        .init("KHA","Khao Manee",false,0xf5f2e9,.solid,.medium,.playful,0x70bfeb),
        .init("KOR","Korat",false,0x606d7a,.shaded,.medium,.close,0x76bd4b),
        .init("LPL","LaPerm à poil long",true,0xc88658,.wavy,.medium,.close,0xdad36d),
        .init("LPS","LaPerm à poil court",false,0x9c9b95,.wavy,.medium,.close,0xe2bf67),
        .init("LYO","Lykoi",false,0x564f4b,.wolf,.medium,.hunter,0xffcd38,.wide),
        .init("MCP","Maine Coon polydactyle",true,0x957052,.tabby,.tall,.gentle,0xc3b955,.tuft),
        .init("MAN","Manx",false,0x494447,.tuxedo,.compact,.playful,0xf8c24d,.classic,0.045),
        .init("MAT","Manx avec queue",false,0xbb7137,.tuxedo,.compact,.playful),
        .init("MAU","Mau égyptien",false,0xbcbab1,.spotted,.slender,.hunter,0xb6d168),
        .init("MNS","Minuet",false,0xe4b794,.tuxedo,.shortLegs,.gentle),
        .init("MNL","Minuet à poil long",true,0xbcb6aa,.shaded,.shortLegs,.gentle),
        .init("MTS","Minuet haut sur pattes",false,0xdcc4af,.shaded,.round,.gentle),
        .init("MTL","Minuet haut sur pattes à poil long",true,0x987363,.pointed,.round,.gentle,0x63b2e8),
        .init("MKS","Munchkin",false,0xae6b45,.tabby,.shortLegs,.lively),
        .init("MKL","Munchkin à poil long",true,0x585453,.tuxedo,.shortLegs,.lively),
        .init("NEB","Nebelung",true,0x758299,.solid,.slender,.quiet,0x81b96b),
        .init("NEM","Neva Masquerade",true,0x786057,.pointed,.compact,.playful,0x65bafa),
        .init("NFO","Norvégien",true,0x7d695b,.tabby,.tall,.explorer,0xb3ba63,.tuft),
        .init("OCI","Ocicat",false,0xc19d79,.spotted,.tall,.playful),
        .init("OLH","Oriental Longhair",true,0xb5a28a,.shaded,.slender,.lively,0x99c155,.wide),
        .init("OSH","Oriental Shorthair",false,0x393435,.solid,.slender,.lively,0x91ce50,.wide),
        .init("PER","Persan",true,0xe9e1d3,.solid,.flat,.patient,0xeb922a),
        .init("PEB","Peterbald",false,0xdeb1a0,.naked,.slender,.close,0x8fbd60,.wide),
        .init("PXS","Pixiebob",false,0xb29876,.spotted,.compact,.playful,0xacae54,.tuft,0.33),
        .init("PXL","Pixiebob à poil long",true,0x9c7557,.spotted,.compact,.playful,0xb3c675,.tuft,0.30),
        .init("RGM","RagaMuffin",true,0x6f655e,.tuxedo,.round,.close,0x99c361),
        .init("RAG","Ragdoll",true,0x6c594f,.mittens,.medium,.close,0x4d9dd9),
        .init("SBI","Sacré de Birmanie",true,0x47312f,.mittens,.compact,.gentle,0x598ede),
        .init("SAV","Savannah",false,0xcfa665,.spotted,.tall,.hunter,0xd1bb59,.wide),
        .init("SFS","Scottish Fold",false,0xaa9b85,.tabby,.round,.gentle,0xf9bc46,.fold),
        .init("SFL","Scottish Fold à poil long",true,0x797b89,.solid,.round,.gentle,0xfab03b,.fold),
        .init("SCS","Scottish Straight",false,0xd6aa82,.shaded,.round,.gentle),
        .init("SCL","Scottish Straight à poil long",true,0x9b816c,.shaded,.round,.gentle),
        .init("SRL","Selkirk Rex à poil long",true,0xb8afa5,.wavy,.round,.patient),
        .init("SRS","Selkirk Rex à poil court",false,0xa8927c,.wavy,.round,.patient),
        .init("SIA","Siamois",false,0x4b3430,.pointed,.slender,.playful,0x46b1ff,.wide),
        .init("SIB","Sibérien",true,0x97795c,.tabby,.compact,.playful,0xaab352),
        .init("SIN","Singapura",false,0xd3b797,.ticked,.miniature,.lively,0x9ebd58,.wide),
        .init("SNO","Snowshoe",false,0x574039,.mittens,.medium,.playful,0x6db8ee),
        .init("SOK","Sokoké",false,0xa3673d,.tabby,.slender,.explorer,0xacbf63),
        .init("SOM","Somali",true,0xbe6932,.ticked,.slender,.lively,0xa9ce57,.tuft),
        .init("SPH","Sphynx",false,0xd2a69a,.naked,.slender,.close,0x92bf59,.wide),
        .init("TRX","Tennessee Rex",true,0xc8773f,.wavy,.tall,.gentle),
        .init("THA","Thaï",false,0x776157,.pointed,.medium,.playful,0x6dbded),
        .init("TON","Tonkinois",false,0x8d665a,.pointed,.medium,.close,0x62cbc7),
        .init("TOY","Toyger",false,0xd37f38,.tiger,.tall,.hunter),
        .init("TUA","Angora turc",true,0xfaf5ef,.solid,.slender,.lively,0x74c7ed,.wide),
        .init("TUV","Turc de Van",true,0xbe652f,.van,.tall,.explorer,0xe0b448),
        .init("HCL","Chat de gouttière à poil long",true,0xa86535,.tortie,.medium,.quiet,0xb6cb43),
    ]
}
