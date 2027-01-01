# Praline

Un chat de bureau pour macOS 14 ou plus récent sur Mac Apple Silicon. Il explore les surfaces du bureau, réagit aux gestes de la souris et peut jouer tout seul. La patte de la barre des menus ouvre le panneau de Praline. Un premier portage Windows x64 est également disponible.

<img src="Portraits/Roux.png" width="270" alt="Gouttière roux"> <img src="Portraits/Maine.png" width="270" alt="Maine Coon">

## Prise en main

- **L’appeler** — fais deux allers-retours horizontaux rapides avec le pointeur. Praline observe, approche et tente d’attraper la cible. Un passage près de ses pattes peut aussi déclencher une réaction spontanée.
- **Le caresser** — clique sur la tête, le dos, le ventre ou la queue, ou glisse doucement dans la direction de ton choix. Une fois la caresse amorcée, le geste continue jusqu’au relâchement, même au cou. Les caresses répétées modifient sa tolérance. Il peut fermer les yeux, se frotter, s’arquer, agiter la queue, feuler et prendre ses distances.
- **Le porter** — maintiens le clic droit sur le chat et déplace la souris. Sur Mac, Option + clic gauche permet aussi de le porter. La prise du personnage s’ancre à la nuque. Relâche au-dessus d’un appui pour le reposer.
- **Le laisser jouer** — choisis le laser, la plume ou la pelote. Attrape la pelote à la souris et relâche-la en mouvement pour la lancer. Elle roule, rebondit et repart au contact de la patte. La plume oscille au bout du fil et le chat peut la retenir un instant. Le laser suit les gestes rapides. Le réglage « Aucun » laisse le chat libre. « Pause » suspend ses déplacements. Le son possède son propre interrupteur.
- **Choisir un chat** — clique sur le portrait. La recherche et les pages de neuf portraits donnent accès à 90 profils, dont des variantes de longueur de poil et des chats de gouttière. Dans Réglages, les trois tailles utilisent des facteurs de 1, 1,6 et 2,25. Le chat conserve sa ligne d’appui au changement de taille.

## Mon chat

Le panneau affiche l’humeur, la satiété, l’hydratation, l’énergie et la confiance. Les boutons servent les croquettes, l’eau et la cataire. La satiété et l’hydratation augmentent pendant les bouchées et les gorgées. Interrompre le repas laisse la part déjà consommée. Sur Mac, un chat qui a faim ou soif peut réclamer brièvement. La cataire déclenche une séquence joueuse ou calme, puis reste indisponible environ 90 secondes. Les rythmes sont des choix de jeu.

Chaque profil garde ses valeurs sur la machine. Hors de l’app, la perte de satiété et d’hydratation est limitée à huit heures. Le chat ne meurt pas. Une absence n’entraîne aucune perte de confiance.

### Apprentissage

Le réseau associatif local reçoit un indice par situation et trois valeurs de contexte liées à l’énergie, à l’agacement et au besoin. Trois unités récurrentes retiennent une trace courte du contexte. Une sortie prédit l’intérêt de la situation. Après une interaction, l’écart entre l’effet observé dans le jeu et la prédiction ajuste les poids. Le réseau utilise des récompenses choisies dans le code. Il ne consulte aucun modèle distant.

Sur Mac, la durée de la caresse, la tolérance au contact, le délai de poursuite, l’empressement au repas et la réaction à la cataire dépendent de ces poids. Mémoire indique le nombre d’expériences, l’association la plus marquée, la variation de la dernière affinité et les touches de la patte. Ces nombres décrivent le personnage virtuel. Aucun historique de déplacements de souris ni contenu de fenêtre n’est enregistré.

## Surfaces et confidentialité

Les rebords des fenêtres sont calculés à partir de leur géométrie visible. Si le Dock disparaît, le bas de l’écran sert de sol. Le chat n’escalade pas les côtés de l’écran. En pleine course, un appui bref peut lui permettre de rebondir une fois avant de retomber au sol. Il évalue la distance jusqu’aux rebords et peut passer par un appui plus bas pour approcher une hauteur. Sans appui accessible, il reste au niveau du sol.

Les icônes du Bureau, les rebords de fenêtres, les sons et les interactions spontanées sont actifs au premier lancement. L’exploration intérieure est désactivée par défaut. Les jouets se choisissent séparément.

La fonction « Explorer les éléments des apps » utilise l’autorisation **Réglages Système → Confidentialité et sécurité → Accessibilité → Praline**. La permission macOS est large. Le code se limite à repérer des éléments et leurs parents dans la fenêtre active et à demander leur rôle, leur position et leur taille. Il ne consulte ni contenu textuel, ni titre, ni URL et ne déclenche aucune action d’accessibilité. Le panneau Réglages signale si macOS autorise effectivement l’accès et indique le nombre de rebords trouvés. Après un changement de signature, il peut être nécessaire de retirer l’ancienne entrée et d’ajouter la copie installée. Une app qui expose peu d’éléments peut ne fournir aucun appui. Les contours de groupes sans bord visible, les changements rapides de fenêtre ou le défilement peuvent rendre une position approximative.

L’option du Bureau utilise l’autorisation d’automatisation du Finder pour récupérer les positions des icônes. Elle ne modifie ni les fichiers ni leur classement. Certaines configurations du Dock n’exposent pas sa largeur exacte. Praline l’estime alors d’après sa hauteur et le nombre d’éléments. Le traitement se fait sur le Mac. L’app ne nécessite aucun accès réseau à l’exécution.

## Compilation et vérification

Utiliser Xcode avec ses outils en ligne de commande, Rust avec Cargo, uv et une copie de FERRO. La révision utilisée est `ccae9c61ddc89282ed6a51975be68ee4af51bba0`. Par défaut, le chemin de FERRO est `~/Projects/ferro`. Il peut être redéfini avec la variable `FERRO`. Ce moteur est une dépendance séparée.

```sh
./build.sh
open .build/Praline.app
```

Le script vérifie les empreintes des modèles, prépare le gouttière avec Blender via le module Python `bpy` 5.3.1 et NumPy sous Python 3.13, construit la bibliothèque statique de FERRO, compile le programme, signe localement l’app et exécute ses tests. Les tests peuvent aussi se lancer avec `.build/Praline.app/Contents/MacOS/Praline --test`. La signature locale peut nécessiter de renouveler une autorisation après une reconstruction. Le paquet n’est pas notarié.

`./render.sh` régénère les portraits, les deux collections de poses et les 48 vues de chaque accessoire en relief avec Metal. Après modification du squelette ou des matériaux, exécuter ce script puis `./build.sh`. Le dossier `work` contient les fichiers de travail hors Git. Le script `Sculpt.py`, appelé par `Rig.py`, produit le fichier éditable `work/Praline.blend` avec le maillage, la texture et les clés de forme du gouttière. Le contrôle automatique vérifie que chaque arête du maillage de 765 010 triangles relie exactement deux faces.

Après `./prepare.sh`, cette commande exporte les fichiers de travail Blender dans `work/Chats/`. Donne un ou plusieurs identifiants en fin de commande pour limiter l’export, ou enlève les identifiants pour les 90 profils (environ 4 Go).

```sh
uv run --no-project --python 3.13 --with bpy==5.3.1 --with numpy==2.6.0 python Atelier.py --save Roux Maine
```

`Morphology.tsv` contient dans l’ordre l’identifiant, la largeur du crâne, la hauteur et l’inclinaison des oreilles, la projection du museau, les joues, le cou, le volume et la longueur du tronc, la hauteur des membres, la taille des pieds, la longueur de queue et celle du poil. Les fichiers Blender contiennent les sommets soudés, les UV, la texture source, une armature de 55 os et sept clés d’expression. Les fibres, la coloration finale et les mouvements sont calculés dans le moteur. Les formes exportées en `.form` sont directement utilisées par Metal. Les paramètres du catalogue sont des approximations artistiques.

### Windows x64

Décompresser toute l’archive et lancer `Praline/Praline.exe`. Une icône près de l’horloge ouvre les commandes. Le programme WPF autonome utilise les poses précalculées du roux et du Maine Coon, les gamelles, la cataire, les jouets et une mémoire locale par chat dans `%LOCALAPPDATA%/Praline`. Les clics gauche et droit servent à caresser et à porter. Le portage gère le bas de l’écran principal et le rebord de la fenêtre active. Les autres profils, la visée articulaire en temps réel, les icônes et les éléments internes des apps restent propres au Mac.

Pour reconstruire le paquet depuis macOS avec le SDK .NET 10 et les cibles de publication Windows x64, lancer `Windows/build.sh`. Le résultat se trouve dans `work/Praline-Windows-x64.zip`. Sous Windows, `Praline.exe --test` vérifie la présence des images nécessaires.

## Rendu et tempérament

Le Maine Coon et le gouttière roux utilisent deux maillages différents. Le squelette partagé comporte 55 articulations. FERRO crée les passes Metal de rendu, avec profondeur et anticrénelage. Les deux chats principaux disposent chacun de 1 602 images précalculées à 576 × 432 pixels. Pour les transitions, la marche, la chasse et les caresses, Praline recalcule les poses sur le maillage complet. Les autres profils utilisent le même moteur à la demande, avec un cache. Les rotations sont interpolées articulation par articulation. Le geste de frappe utilise la position et la vitesse du pointeur, puis la cible se fixe au moment de la frappe. Le contact avec le jouet se mesure dans le repère du bureau, après projection de la patte. Les matériaux et les paramètres de morphologie modifient la robe, le volume, la longueur des membres, le museau, les oreilles et la queue selon le profil.

Le catalogue s’appuie sur les nomenclatures [FIFé](https://fifeweb.org/cats/breeds/), [TICA](https://tica.org/browse-all-breeds/) et [CFA](https://cfa.org/breeds/). Il comprend des variantes qui ne constituent pas des races distinctes. Les morphologies sont approximatives, en particulier les profils nus, les museaux plats, les oreilles repliées et les queues très courtes. Le profil polydactyle ne simule pas de doigts supplémentaires. Un tempérament pilote le rythme, l’intérêt pour le jeu et la sensibilité aux caresses. Ces réglages interprètent des tendances et laissent de la place aux réactions individuelles. Voir le [cours de l’université d’Helsinki](https://courses.mooc.fi/org/uh-veterinary-biosciences/courses/me-and-my-cat/chapter-3/feline-personality) et le [portrait du Maine Coon par la CFA](https://cfa.org/breed/maine-coon-cat/).

Praline peut flairer un appui et y frotter sa joue. Il garde au maximum seize repères géométriques en mémoire pendant la session. Leur familiarité s’estompe après environ deux minutes de simulation. Ces durées sont des choix d’animation. Le comportement s’inspire du [marquage facial décrit par VCA](https://vcahospitals.com/resources/behavior-cat/why-do-cats-rub-their-faces-on-you-and-objects) et des [interactions sociales décrites par le manuel vétérinaire Merck](https://www.merckvetmanual.com/behavior/behavior-of-cats/social-behavior-of-cats).

## Crédits et références

- Les deux maillages de [Maine Coon](https://grab3d.com/models/animals/maine-coon-cat/) et de [chat domestique](https://grab3d.com/models/animals/cat/) proviennent de Grab3D. Leurs métadonnées indiquent CC0-1.0. Rig.py adapte le second au squelette et aux animations de base du premier. Les poses supplémentaires, matières et mouvements du bureau sont propres à Praline.
- La [démonstration de Kinako](https://x.com/kinakodev/status/2138908153605710279) sert de référence pour les interactions. Aucun extrait ni élément graphique de la vidéo n’est inclus.
- Étude des mouvements à partir des [séquences de marche](https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0003808), du [trot et galop de Muybridge](https://commons.wikimedia.org/wiki/File:Cat_trotting,_changing_to_a_gallop.gif), du [saut au ralenti](https://commons.wikimedia.org/wiki/File:Katzensprung_in_Zeitlupe.webm), de la [toilette](https://commons.wikimedia.org/wiki/File:Housecat_Grooming_Itself.webm) et des travaux sur [l’amortissement à la réception](https://pmc.ncbi.nlm.nih.gov/articles/PMC6721424/).
- Pour les caresses, voir [l’influence de la zone touchée](https://www.sciencedirect.com/science/article/pii/S0168159114002779) et [les signes de confort et d’évitement](https://pmc.ncbi.nlm.nih.gov/articles/PMC8381768/). Le miaulement, le ronronnement et le feulement ont été générés pour Praline avec Sound.
- Les animations de repas et de cataire s’inspirent de l’[activité avant le repas](https://pubmed.ncbi.nlm.nih.gov/26020354/), des [réponses actives et passives à la cataire](https://www.sciencedirect.com/science/article/pii/S0376635717301766) et de l’[observation des frottements et roulades](https://pmc.ncbi.nlm.nih.gov/articles/PMC7817105/).
- Le portage du personnage s’inspire de [la posture d’un chaton porté par sa mère](https://commons.wikimedia.org/wiki/File:Cat_carrying_kitten.jpg). [Cats Protection déconseille de saisir un vrai chat par la peau du cou](https://www.cats.org.uk/media/3ewentik/beh_25_542-behaviour-guide-2025_w83400_lr.pdf#page=43).
