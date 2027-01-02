//! Translate at the display boundary. Saved decisions and catalogue IDs stay stable.
use std::sync::OnceLock;

pub fn english() -> bool {
    static EN: OnceLock<bool> = OnceLock::new();
    *EN.get_or_init(crate::platform::english)
}

#[cfg(any(test, target_os = "macos"))]
pub fn french(tag: &str) -> bool {
    tag.split(['-', '_'])
        .next()
        .is_some_and(|s| s.eq_ignore_ascii_case("fr"))
}

pub fn tr(label: &str) -> &str {
    if english() {
        translate(label)
    } else {
        label
    }
}

fn translate(label: &str) -> &str {
    match label {
        "Bureaux" => "Desktops",
        "Tous" => "All",
        "Celui-ci" => "This desktop",
        "Faire venir ici" => "Bring here",
        "Mon chat" => "My cat",
        "Envies" => "Wants",
        "Émotions" => "Emotions",
        "Cerveau" => "Brain",
        "Caractère" => "Personality",
        "Réglages" => "Settings",
        "Manger" => "Eat",
        "Boire" => "Drink",
        "Dormir" => "Sleep",
        "Être caressé" => "Get petted",
        "Jouer" => "Play",
        "Se balader" => "Roam",
        "Explorer" => "Explore",
        "Marquer" => "Mark territory",
        "Roue de Plutchik" => "Plutchik’s wheel",
        "Voir les envies ›" => "Show wants ›",
        "Lâcher de haut" => "Dropped from a height",
        "Appui disparu" => "Lost footing",
        "Effet direct sur le score" => "Direct effect on score",
        "Cerveau ›" => "Brain ›",
        "Envies du moment" => "Current wants",
        "Émotions ›" => "Emotions ›",
        "ENVIE" => "WANT",
        "INTENSITÉ" => "INTENSITY",
        "EFFET DE L’HUMEUR" => "MOOD EFFECT",
        "Cette émotion n’a pas d’effet direct sur cette envie." => {
            "This emotion has no direct effect on this want."
        }
        "Il attend un appui à portée pour explorer." => "Waiting for a ledge within reach.",
        "Émotion sélectionnée dans la roue. Clique pour la retrouver." => {
            "Selected on the wheel. Click to return to this emotion."
        }
        "Les points indiquent de combien l’humeur modifie le score." => {
            "Points show how much mood changes each score."
        }
        "Rattacher" => "Reattach",
        "Détacher    " => "Detach    ",
        "Échec de sauvegarde" => "Save failed",
        "En pause" => "Paused",
        "Roulade dans l’herbe" => "Rolling in catnip",
        "Découvre la cataire" => "Sniffing catnip",
        "Aux aguets" => "Watching",
        "Quart d’heure de folie" => "Zoomies",
        "Retour au calme" => "Winding down",
        "Lave son museau" => "Washing face",
        "Nettoie ses oreilles" => "Cleaning ears",
        "Lèche son poitrail" => "Grooming chest",
        "Lèche son flanc" => "Grooming flank",
        "Grande toilette" => "Deep grooming",
        "Méfiant" => "Wary",
        "Reprendre" => "Resume",
        "Mâle" => "Male",
        "Femelle" => "Female",
        "Satiété" => "Fullness",
        "Hydratation" => "Hydration",
        "Énergie" => "Energy",
        "Lien avec toi" => "Bond with you",
        "Servir un repas" => "Serve food",
        "Donner à boire" => "Give water",
        "Cataire" => "Catnip",
        "En cours" => "In progress",
        "JOUET" => "TOY",
        "Aucun" => "None",
        "Pelote" => "Yarn",
        "Plume" => "Feather",
        "Onglets détachés" => "Detached tabs",
        "Clique sur un onglet pour afficher sa fenêtre." => "Click a tab to show its window.",
        "Tout rattacher" => "Reattach all",
        "Activité neuronale" => "Neural activity",
        "ENTRÉES" => "INPUTS",
        "1 280 NEURONES" => "1,280 NEURONS",
        "Dernier choix" => "Last choice",
        "Observation" => "Watching",
        "Apprentissage" => "Learning",
        "Dernier effet" => "Last effect",
        "En attente d’une expérience" => "Waiting for an experience",
        "1 024 rapides et 256 lents. Vert positif, ambre négatif." => {
            "1,024 fast and 256 slow. Green is positive, amber negative."
        }
        "Courbe d’apprentissage ›" => "Learning curve ›",
        "Gestes de chasse ›" => "Hunting skills ›",
        "Gestes de chasse" => "Hunting skills",
        "‹ Activité" => "‹ Activity",
        "Mouvement" => "Movement",
        "Au sol" => "Ground",
        "À mi-hauteur" => "Mid-height",
        "En hauteur" => "High",
        "Retardé" => "Delayed",
        "Balayé" => "Sweep",
        "Rapide" => "Quick",
        "Contacts / essais depuis le début du suivi des gestes" => {
            "Hits / attempts since tracking began"
        }
        "Le chat privilégie les gestes qui ont réussi dans une" => {
            "Your cat favours moves that worked in similar"
        }
        "situation similaire et continue à en essayer d’autres." => {
            "situations and keeps trying new ones."
        }
        "Tempérament individuel" => "Individual temperament",
        "Vécu et silhouette ›" => "Life and build ›",
        "Cherche des appuis inexplorés" => "Looks for new places to perch",
        "Recherche le contact et les caresses" => "Seeks company and petting",
        "Poursuit plus volontiers les jouets" => "More likely to chase toys",
        "Tolère mieux les gestes répétés" => "More tolerant of repeated gestures",
        "S’élance plus vite vers une cible" => "Quicker to pounce on a target",
        "Réagit plus vivement au repas" => "Gets more excited at mealtimes",
        "PRÉFÉRENCES APPRISES" => "LEARNED PREFERENCES",
        "Voir l’évolution ›" => "See progress ›",
        "Elles apparaîtront après les premières expériences." => {
            "Preferences appear after the first few experiences."
        }
        "Vécu et silhouette" => "Life and build",
        "‹ Caractère" => "‹ Personality",
        "Sécurité" => "Safety",
        "Besoin de lien" => "Need for affection",
        "Le lien va de solitaire à très dépendant." => {
            "Attachment ranges from solitary to very dependent."
        }
        "Très maigre" => "Very thin",
        "Équilibré" => "Balanced",
        "Obèse" => "Obese",
        "Mémoire à long terme" => "Long-term memory",
        "Lien" => "Bond",
        "Corpulence" => "Build",
        "La courbe se dessinera au fil des expériences." => {
            "The chart will fill in as your cat learns."
        }
        "TAILLE DU CHAT" => "CAT SIZE",
        "Petit" => "Small",
        "Moyen" => "Medium",
        "Grand" => "Large",
        "Icônes du Bureau" => "Desktop icons",
        "Rebords des fenêtres" => "Window edges",
        "Éléments dans les apps" => "Items inside apps",
        "Sons du chat" => "Cat sounds",
        "Mouvements à proximité" => "Nearby movement",
        "Garder le Mac éveillé" => "Keep Mac awake",
        "Garder le PC éveillé" => "Keep PC awake",
        "Activé" => "On",
        "Désactivé" => "Off",
        "L’écran peut s’éteindre et la session se verrouiller." => {
            "Your display can turn off and your session can lock."
        }
        "Quitter Praline rétablit la veille automatique." => {
            "Quitting Praline restores automatic sleep."
        }
        "Ouvrir Accessibilité" => "Open Accessibility",
        "Exploration interne désactivée" => "In-app exploration is off",
        "Analyse locale de l’écran, sans lecture du texte." => {
            "Local screen analysis. Text is never read."
        }
        "Accès à l’écran requis dans Réglages Système." => {
            "Allow screen access in System Settings."
        }
        "Vérifier au démarrage" => "Check at startup",
        "Vérification manuelle" => "Manual check",
        "Préférences apprises" => "Learned preferences",
        "‹ Apprentissage" => "‹ Learning",
        "Pas encore d’historique pour cette situation." => "No history for this situation yet.",
        "Sa prochaine expérience ajoutera un point." => "The next experience will add a point.",
        "Préférences ›" => "Preferences ›",
        "Erreur absolue de prédiction" => "Absolute prediction error",
        "Chaque nouvelle expérience crée un point ici." => {
            "Every new experience adds a point here."
        }
        "Les anciens compteurs sont conservés." => "Previous counts are preserved.",
        "La courbe commence à la première observation enregistrée." => {
            "The curve starts with the first recorded observation."
        }
        "Erreur observée" => "Observed error",
        "Moyenne sur 8" => "8-point average",
        "Associations récentes" => "Recent associations",
        "‹ Avant" => "‹ Earlier",
        "Après ›" => "Later ›",
        "Une erreur faible indique un résultat proche de la prédiction." => {
            "A small error means the outcome was close to the prediction."
        }
        "‹ Précédent" => "‹ Previous",
        "Suivant ›" => "Next ›",
        "Rappeler au sol" => "Back to floor",
        "Appeler" => "Call",
        "Son actif" => "Sound on",
        "Son coupé" => "Muted",
        "Tout voir" => "Show all",
        "Grouper" => "Group",
        "Fermer" => "Close",
        "Quitter" => "Quit",
        "En balade" => "Roaming",
        "En exploration" => "Exploring",
        "Au repos" => "Resting",
        "Toilette" => "Grooming",
        "Demande un câlin" => "Wants a cuddle",
        "Se blottit" => "Snuggling",
        "Marque son territoire" => "Marking territory",
        "En chasse" => "Hunting",
        "À table" => "Eating",
        "Se désaltère" => "Drinking",
        "Câlin" => "Cuddling",
        "Dans les bras" => "Being held",
        "Agacé" => "Annoyed",
        "En course" => "Running",
        "Impatient" => "Excited",
        "En plein jeu" => "Playing",
        "Éveillé" => "Awake",
        "Marcher" => "Walk",
        "Observer" => "Watch",
        "Se reposer" => "Rest",
        "Se blottir" => "Snuggle",
        "S’écarter" => "Move away",
        "Protester" => "Protest",
        "Se rouler" => "Roll over",
        "Se frotter" => "Rub",
        "Réclamer" => "Ask for attention",
        "Faire sa toilette" => "Groom",
        "Curiosité" => "Curiosity",
        "Sociabilité" => "Sociability",
        "Instinct de jeu" => "Playfulness",
        "Audace" => "Boldness",
        "Gourmandise" => "Appetite",
        "Faim" => "Hunger",
        "Soif" => "Thirst",
        "Confiance" => "Trust",
        "Agacement" => "Irritation",
        "Nouveauté" => "Novelty",
        "Proximité" => "Proximity",
        "Intérêt appris" => "Learned interest",
        "Tête" => "Head",
        "Dos" => "Back",
        "Ventre" => "Belly",
        "Queue" => "Tail",
        "Pointeur" => "Pointer",
        "Appels" => "Calls",
        "Repas" => "Food",
        "Eau" => "Water",
        "Rebords" => "Ledges",
        "Repos" => "Rest",
        "Portage" => "Being held",
        "Écran" => "Screen",
        "Lâcher" => "Drop",
        "Appui perdu" => "Lost footing",
        "Besoin de contact" => "Need for touch",
        "Envie de jouer" => "Urge to play",
        "Envie de marcher" => "Urge to walk",
        "Envie de marquer" => "Urge to mark",
        "Promenade" => "Walk",
        "Joie" => "Joy",
        "Peur" => "Fear",
        "Tristesse" => "Sadness",
        "Dégoût" => "Disgust",
        "Colère" => "Anger",
        "Il joue plus volontiers après une réussite." => "Success makes your cat more playful.",
        "Il accepte plus facilement les caresses." => "Your cat is more receptive to petting.",
        "Il hésite avant de jouer ou de revenir." => "Your cat hesitates to play or come back.",
        "Il observe davantage ce qui vient de changer." => {
            "Your cat pays attention to what just changed."
        }
        "Il privilégie les moments de repos." => "Your cat prefers to rest.",
        "Il évite un contact qui l’a dérangé." => "Your cat avoids unwelcome contact.",
        "Il peut protester ou prendre ses distances." => "Your cat may protest or step away.",
        "Il guette la cible et prépare son geste." => {
            "Your cat watches the target and prepares to pounce."
        }
        "Mince" => "Slim",
        "Rond" => "Chubby",
        "Sauvage et fuyant" => "Feral and elusive",
        "Sur ses gardes" => "On guard",
        "Très dépendant" => "Very dependent",
        "Solitaire" => "Solitary",
        "Doux et avenant" => "Gentle and friendly",
        "En confiance" => "At ease",
        "Installer et relancer" => "Install and restart",
        "Rechercher" => "Check for updates",
        "Préparation et vérification de la signature…" => "Verifying signature…",
        "Recherche en cours…" => "Checking for updates…",
        "Vérification interrompue" => "Check interrupted",
        "Aucune version plus récente disponible." => "Up to date.",
        "Connexion impossible" => "Connection failed",
        "Téléchargement impossible" => "Download failed",
        "Version installée inconnue" => "Unknown installed version",
        "GitHub indisponible. Réessayer plus tard." => "GitHub unavailable. Try again later.",
        "Création du dossier impossible" => "Could not create folder",
        "Signature de Praline refusée." => "Invalid Praline signature.",
        "Version du paquet incorrecte." => "Incorrect package version.",
        "Vérification de FERRO impossible." => "Could not verify FERRO.",
        "Empreinte de FERRO absente." => "Missing FERRO checksum.",
        "Bibliothèque FERRO incorrecte." => "Incorrect FERRO library.",
        "Test de rendu FERRO en échec." => "FERRO render test failed.",
        "Application introuvable" => "App not found",
        "Lancer Praline depuis Applications." => "Open Praline from Applications.",
        "Espace disque insuffisant." => "Not enough disk space.",
        "Paquet incomplet ou illisible." => "Invalid or incomplete package.",
        "Impossible de remplacer Praline." => "Failed to replace Praline.",
        "Restauration incomplète. Copie conservée." => "Restore incomplete. Backup kept.",
        "Échec du lancement. Version précédente restaurée." => {
            "Launch failed. Previous version restored."
        }
        "Sauvegarde impossible. Installation annulée." => "Save failed. Installation cancelled.",
        "Impossible de garder l’ordinateur éveillé." => "Could not keep your computer awake.",
        "Impossible de libérer la demande de veille. Quitte Praline pour la libérer." => {
            "Could not release the sleep request. Quit Praline to release it."
        }
        "Praline - Garder le Mac éveillé" => "Praline - Keep Mac awake",
        "Catalogue invalide" => "Invalid cat catalogue",
        "Squelette invalide" => "Invalid skeleton",
        "Profil incomplet" => "Incomplete profile",
        "Initialisation de FERRO impossible" => "Could not start FERRO",
        "Chat de gouttière roux" => "Ginger domestic shorthair",
        "Abyssin" => "Abyssinian",
        "Angora turc" => "Turkish Angora",
        "Balinais" => "Balinese",
        "Bleu russe" => "Russian Blue",
        "Bobtail des Kouriles" => "Kurilian Bobtail",
        "Bobtail japonais" => "Japanese Bobtail",
        "Burmese européen" => "European Burmese",
        "Chat de gouttière à poil long" => "Chat de gouttière Longhair",
        "Cymric avec queue" => "Tailed Cymric",
        "Européen" => "European Shorthair",
        "Himalayen" => "Himalayan",
        "Maine Coon polydactyle" => "Polydactyl Maine Coon",
        "Manx avec queue" => "Tailed Manx",
        "Mau égyptien" => "Egyptian Mau",
        "Minuet haut sur pattes" => "Long-legged Minuet",
        "Norvégien" => "Norwegian Forest Cat",
        "Persan" => "Persian",
        "Sacré de Birmanie" => "Birman",
        "Siamois" => "Siamese",
        "Sibérien" => "Siberian",
        "Sokoké" => "Sokoke",
        "Thaï" => "Thai",
        "Tonkinois" => "Tonkinese",
        "Turc de Van" => "Turkish Van",
        "Doux et sociable" => "Gentle and sociable",
        "Explorateur" => "Explorer",
        "Vif et curieux" => "Lively and curious",
        "Joueur et sociable" => "Playful and sociable",
        "Calme et patient" => "Calm and patient",
        "Très câlin" => "Loves cuddles",
        "Chasseur agile" => "Agile hunter",
        "Discret et observateur" => "Quiet and observant",
        "American Bobtail à poil court" => "American Bobtail Shorthair",
        "American Curl à poil court" => "American Curl Shorthair",
        "American Curl à poil long" => "American Curl Longhair",
        "Bengal à poil long" => "Bengal Longhair",
        "Bobtail des Kouriles à poil long" => "Kurilian Bobtail Longhair",
        "Bobtail japonais à poil long" => "Japanese Bobtail Longhair",
        "Burmilla à poil long" => "Burmilla Longhair",
        "Highlander à poil court" => "Highlander Shorthair",
        "LaPerm à poil court" => "LaPerm Shorthair",
        "LaPerm à poil long" => "LaPerm Longhair",
        "Minuet à poil long" => "Minuet Longhair",
        "Minuet haut sur pattes à poil long" => "Long-legged Minuet Longhair",
        "Munchkin à poil long" => "Munchkin Longhair",
        "Pixiebob à poil long" => "Pixiebob Longhair",
        "Scottish Fold à poil long" => "Scottish Fold Longhair",
        "Scottish Straight à poil long" => "Scottish Straight Longhair",
        "Selkirk Rex à poil court" => "Selkirk Rex Shorthair",
        "Selkirk Rex à poil long" => "Selkirk Rex Longhair",
        "Sauvegarde inaccessible." => "Could not access the save file.",
        "Sauvegarde illisible, conservée intacte." => {
            "The unreadable save file has been left intact."
        }
        "Paquet invalide" => "Invalid package",
        "Rendu vide" => "Empty render",
        "Données manquantes. Installe le dossier data dans Praline/Ferro." => {
            "Missing files. Place the data folder in Praline/Ferro."
        }
        "Bibliothèque manquante. Vérifie le dossier Ferro." => {
            "Missing library. Check the Ferro folder."
        }
        "0,00" => "0.00",
        _ => label,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn regional_languages() {
        for tag in ["fr", "fr-CA", "FR_BE", "fr-Latn-FR"] {
            assert!(french(tag));
        }
        for tag in ["en", "en-FR", "fi", "de", "fra", ""] {
            assert!(!french(tag));
        }
    }
    #[test]
    fn navigation_and_identity() {
        for (_, tab) in crate::ui::TABS {
            assert_ne!(translate(tab), tab);
        }
        assert_eq!(
            translate("Chat de gouttière roux"),
            "Ginger domestic shorthair"
        );
        assert_eq!(translate("Maine Coon"), "Maine Coon");
        assert_eq!(translate("Garder le PC éveillé"), "Keep PC awake");
    }
}
