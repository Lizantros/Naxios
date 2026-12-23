use crate::Language;

pub struct TutorialStep {
    pub title: &'static str,
    pub body: &'static str,
    pub tip: &'static str,
}

pub struct DocSection {
    pub heading: &'static str,
    pub body: &'static str,
}

pub struct DocChapter {
    pub id: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub sections: &'static [DocSection],
}

pub fn tutorial_steps(lang: Language) -> &'static [TutorialStep] {
    match lang {
        Language::Fr => &TUTORIAL_FR,
        Language::De => &TUTORIAL_DE,
        Language::En => &TUTORIAL_EN,
    }
}

pub fn doc_chapters(lang: Language) -> &'static [DocChapter] {
    match lang {
        Language::Fr => &DOCS_FR,
        Language::De => &DOCS_DE,
        Language::En => &DOCS_EN,
    }
}

static TUTORIAL_FR: [TutorialStep; 10] = [
    TutorialStep {
        title: "1. Bienvenue dans Naxios",
        body: "Naxios réunit au même endroit la gestion de vos projets (comme Jira ou Linear), vos dépôts Git locaux (changements, diffs, branches, conflits) et un serveur MCP local pour vos agents IA. Toutes vos données restent sur votre ordinateur dans une base SQLite.",
        tip: "Navigation : le rail gauche gère l'espace global (Projets, Boîte, MCP, Guide, Paramètres) ; la barre du haut gère le projet actif.",
    },
    TutorialStep {
        title: "2. Créer et changer de projet",
        body: "Vous êtes sur l'écran Projets. Cliquez sur « + New project » pour créer un projet : donnez-lui un nom, un préfixe court pour ses tâches (ex. PF pour Panier Futé → PF-001, PF-002), et le chemin vers votre dossier Git local.",
        tip: "En haut à gauche, le bouton « PF · Panier Futé ⌄ » vous permet de revenir ici à tout moment pour changer de projet.",
    },
    TutorialStep {
        title: "3. Comprendre l'Aperçu du projet",
        body: "L'Aperçu synthétise votre sprint actif : l'anneau animé à gauche affiche le pourcentage de tâches terminées, et les 4 cartes à droite résument les heures restantes, vos tâches en cours, vos fichiers modifiés dans Git et l'état du serveur MCP.",
        tip: "Chaque carte vous permet de sauter directement vers le Tableau, Git ou MCP en un clic.",
    },
    TutorialStep {
        title: "4. Qu'est-ce qu'un Sprint et comment le créer ?",
        body: "Un Sprint est une période de travail courte (souvent 1 à 2 semaines) avec un objectif précis (ex. « Comparateur de prix »). Ici, saisissez un nom (ex. Sprint 04) et un objectif, cliquez sur « + Create sprint », puis sur « Set active » pour en faire votre sprint courant.",
        tip: "Les tâches créées pendant un sprint actif lui sont automatiquement rattachées.",
    },
    TutorialStep {
        title: "5. Organiser ses tâches sur le Tableau Kanban",
        body: "Le Tableau classe vos tâches en 5 colonnes : Backlog (idées en attente), To do (à faire), In progress (en cours), In review (en relecture) et Done (terminé). Cliquez sur « + New issue » pour créer une tâche, sur « → » pour la faire avancer, ou sur « Sync GitHub » pour importer/synchroniser vos issues GitHub.",
        tip: "Si votre projet est lié à un repo GitHub, créer une tâche la crée aussi sur GitHub, et la passer à Done la ferme automatiquement.",
    },
    TutorialStep {
        title: "6. À quoi servent les Acceptance Criteria, Labels & Commentaires ?",
        body: "Les Acceptance Criteria (critères d'acceptation) sont la checklist concrète qui définit QUAND une tâche est vraiment terminée (ex. « Récupérer les prix API », « Afficher les erreurs »). Les Labels (api, bug, ux) servent à catégoriser vos tâches, et les Commentaires à noter vos décisions ou avancées.",
        tip: "Cliquez sur chaque critère pour le cocher en direct, ou utilisez « Edit issue » en haut à droite pour modifier le titre, la description ou l'estimation.",
    },
    TutorialStep {
        title: "7. Travailler sans distraction avec le Mode Focus",
        body: "Sur n'importe quelle tâche, le bouton « Focus » masque les menus et affiche uniquement votre tâche en cours, sa checklist de critères d'acceptation, sa branche Git et un bouton « Mark Done ». Idéal quand vous codez.",
        tip: "Appuyez sur la touche Échap à tout moment pour quitter le Mode Focus ou fermer une fenêtre.",
    },
    TutorialStep {
        title: "8. Piloter vos vrais dépôts Git & Diffs",
        body: "Dans Git → Changes, liez n'importe quel dossier Git local pour voir vos fichiers modifiés en temps réel (surveillance automatique). Cliquez sur un fichier pour lire son diff (vert = ajouté, rouge = supprimé), cliquez sur « + » pour le stager, puis saisissez un message et cliquez sur Commit.",
        tip: "Les sous-onglets History, Branches et Pull Requests affichent votre git log, vos branches (checkout/création) et vos PRs GitHub.",
    },
    TutorialStep {
        title: "9. Résoudre les conflits & Vérifications pré-push",
        body: "Dans Git → Conflicts, Naxios détecte les conflits de merge et vous permet de choisir « Keep Ours », « Keep Theirs » ou « Keep Both » en 1 clic. Dans Git → Checks, ajoutez vos propres commandes de vérification (ex. cargo test ou test de boot) : si une règle « Blocks Push » échoue, Naxios bloque le Push !",
        tip: "Utilisez les presets rapides (+ Cargo Check, + Cargo Test, + Build Desktop UI) ou créez votre propre commande shell.",
    },
    TutorialStep {
        title: "10. Serveur MCP Local, Permissions & Raccourcis",
        body: "Naxios expose toutes ses fonctions aux agents externes (Claude Code, Codex, Gemini CLI) via MCP en local (stdio). Vous décidez pour chaque client ce qui est Allowed (autorisé), Approval (demande validation humaine) ou Blocked (interdit), avec journal d'audit complet.",
        tip: "Raccourci ultime : appuyez sur Ctrl+K partout pour ouvrir la Command Palette et naviguer au clavier. Vous pouvez relancer ce tutoriel ou consulter le Guide complet à tout moment.",
    },
];

static TUTORIAL_EN: [TutorialStep; 10] = [
    TutorialStep {
        title: "1. Welcome to Naxios",
        body: "Naxios combines agile project management (like Linear or Jira), real local Git tooling (diffs, branches, conflict resolution, pre-push checks), and a local MCP server in one calm desktop app. Everything is stored locally on your machine in SQLite.",
        tip: "Navigation: the left rail holds Workspace destinations (Projects, Inbox, MCP, Guide, Settings); the top bar holds Active Project views.",
    },
    TutorialStep {
        title: "2. Create & Switch Projects",
        body: "You are on the Projects screen. Click '+ New project' to create a project with a name, a short issue key prefix (e.g. PF → PF-001, PF-002), and an optional path to your local Git repository.",
        tip: "Click the 'PF · Panier Futé ⌄' button at the top-left anytime to switch projects.",
    },
    TutorialStep {
        title: "3. Read the Project Overview",
        body: "Overview gives you a calm snapshot of your active sprint: the animated progress ring on the left shows completion percentage, while the 4 bento cards on the right summarize remaining hours, active issues, local Git changes, and MCP server health.",
        tip: "Every card links straight into Board, Issues, Git, or MCP.",
    },
    TutorialStep {
        title: "4. What is a Sprint & How to Create One?",
        body: "A Sprint is a focused timebox (usually 1–2 weeks) with a concrete goal. Type a sprint name (e.g. Sprint 04) and goal, click '+ Create sprint', then click 'Set active' to make it your current sprint.",
        tip: "New issues created while a sprint is active are automatically linked to it.",
    },
    TutorialStep {
        title: "5. Organize Work on the Kanban Board",
        body: "The Board groups issues into 5 stages: Backlog, To do, In progress, In review, and Done. Click '+ New issue' to create a task, '→' on a card to advance its status, filter by keyword/priority, or click 'Sync GitHub' to import GitHub issues.",
        tip: "When linked to a GitHub repo, creating an issue also creates it on GitHub, and moving it to Done closes it automatically.",
    },
    TutorialStep {
        title: "6. What are Acceptance Criteria, Labels & Comments?",
        body: "Acceptance Criteria are the concrete 'Definition of Done' checklist for an issue (e.g. 'Fetch prices from API', 'Handle loading & error states'). Labels (api, bug, ux) categorize work, and Comments capture decisions and notes.",
        tip: "Click any criterion to check it off live, or click 'Edit issue' to update the title, description, or hour estimate.",
    },
    TutorialStep {
        title: "7. Distraction-Free Focus Mode",
        body: "Click 'Focus' on any issue to hide all chrome and view only the active task, its acceptance criteria checklist, its Git branch, and a 'Mark Done' button.",
        tip: "Press Escape anytime to exit Focus Mode or close any modal.",
    },
    TutorialStep {
        title: "8. Real Git Workspace & Diffs",
        body: "In Git → Changes, attach any local Git folder to inspect live file edits (powered by an automatic file watcher). Click a file to view its unified diff, click '+' to stage it, write a commit message, and commit.",
        tip: "Use the History, Branches, and Pull Requests sub-tabs to browse git log, create/checkout branches, and inspect GitHub PRs.",
    },
    TutorialStep {
        title: "9. Merge Conflicts & Custom Pre-Push Checks",
        body: "In Git → Conflicts, Naxios detects unmerged files and lets you resolve Ours vs Theirs in 1 click. In Git → Checks, add custom verification commands (like cargo test or an app boot test): any 'Blocks Push' check runs before git push and stops the push if it fails.",
        tip: "Use the quick presets or add any custom shell command for your stack.",
    },
    TutorialStep {
        title: "10. Local MCP Server, Permissions & Shortcuts",
        body: "External AI tools (Claude Code, Codex, Gemini CLI) connect to Naxios locally over stdio MCP. You control every capability per client (Allowed / Approval / Blocked) and inspect every call in the Audit Log.",
        tip: "Press Ctrl+K anywhere to open the Command Palette. Replay this tour or read the full Guide anytime.",
    },
];

static TUTORIAL_DE: [TutorialStep; 10] = [
    TutorialStep {
        title: "1. Willkommen bei Naxios",
        body: "Naxios vereint agile Projektplanung (wie Linear oder Jira), echte lokale Git-Werkzeuge (Diffs, Branches, Konfliktlösung, Pre-Push-Checks) und einen lokalen MCP-Server in einer ruhigen Desktop-App. Alles bleibt lokal in SQLite.",
        tip: "Navigation: Die linke Leiste steuert den Workspace (Projekte, Posteingang, MCP, Anleitung, Einstellungen); die obere Leiste steuert das aktive Projekt.",
    },
    TutorialStep {
        title: "2. Projekte erstellen & wechseln",
        body: "Auf der Projektseite klickst du auf '+ New project', wählst einen Namen, ein Aufgaben-Präfix (z. B. PF → PF-001) und optional den Pfad zu deinem lokalen Git-Repository.",
        tip: "Über 'PF · Panier Futé ⌄' oben links kannst du jederzeit das Projekt wechseln.",
    },
    TutorialStep {
        title: "3. Projektübersicht verstehen",
        body: "Die Übersicht zeigt links den animierten Sprint-Fortschrittsring und rechts 4 kompakte Karten für verbleibende Stunden, aktive Aufgaben, Git-Änderungen und den lokalen MCP-Status.",
        tip: "Jede Karte führt direkt zu Board, Aufgaben, Git oder MCP.",
    },
    TutorialStep {
        title: "4. Was ist ein Sprint & wie erstelle ich einen?",
        body: "Ein Sprint ist ein fokussierter Zeitraum (meist 1–2 Wochen) mit klarem Ziel. Gib Name und Ziel ein, klicke auf '+ Create sprint' und dann auf 'Set active'.",
        tip: "Neue Aufgaben werden automatisch dem aktiven Sprint zugeordnet.",
    },
    TutorialStep {
        title: "5. Aufgaben im Kanban-Board organisieren",
        body: "Das Board teilt Aufgaben in 5 Spalten: Backlog, Offen, In Arbeit, In Prüfung und Erledigt. Mit '+ New issue' erstellst du Aufgaben, mit '→' schiebst du sie weiter und mit 'Sync GitHub' importierst du GitHub-Issues.",
        tip: "Bei verknüpften GitHub-Repos werden neue Aufgaben auch auf GitHub erstellt und bei 'Done' automatisch geschlossen.",
    },
    TutorialStep {
        title: "6. Wofür sind Akzeptanzkriterien, Labels & Kommentare?",
        body: "Akzeptanzkriterien (Acceptance Criteria) sind die konkrete Checkliste dafür, WANN eine Aufgabe wirklich fertig ist. Labels kategorisieren Aufgaben, und Kommentare halten Entscheidungen fest.",
        tip: "Hake Kriterien direkt per Klick ab oder nutze 'Edit issue' zum Bearbeiten.",
    },
    TutorialStep {
        title: "7. Ablenkungsfreier Fokus-Modus",
        body: "Mit 'Focus' blendest du alle Menüs aus und siehst nur deine aktuelle Aufgabe, ihre Akzeptanzkriterien und den zugehörigen Git-Branch.",
        tip: "Drücke jederzeit Esc, um den Fokus-Modus oder ein Fenster zu schließen.",
    },
    TutorialStep {
        title: "8. Echtes Git & Diffs",
        body: "Unter Git → Changes verbindest du jeden lokalen Git-Ordner für Live-Diffs, Staging, Commits, Commit-Verlauf (History), Branches und GitHub Pull Requests.",
        tip: "Änderungen im Ordner werden automatisch im Hintergrund erkannt.",
    },
    TutorialStep {
        title: "9. Merge-Konflikte & eigene Pre-Push-Checks",
        body: "Unter Git → Conflicts löst du Merge-Konflikte per Klick (Keep Ours / Theirs / Both). Unter Git → Checks definierst du eigene Prüfkommandos (z. B. Tests oder Boot-Check), die bei Fehlern den Push blockieren.",
        tip: "Nutze die Schnellvorlagen oder füge beliebige eigene Shell-Befehle hinzu.",
    },
    TutorialStep {
        title: "10. Lokaler MCP-Server & Tastenkürzel",
        body: "Externe Agenten (Claude Code, Codex, Gemini CLI) verbinden sich lokal über stdio. Du steuerst jede Berechtigung (Allowed / Approval / Blocked) mit vollständigem Audit-Log.",
        tip: "Drücke überall Strg+K für die Command Palette.",
    },
];

static DOCS_FR: [DocChapter; 6] = [
    DocChapter {
        id: "quickstart",
        title: "Démarrage rapide",
        subtitle: "Prendre en main Naxios de A à Z : philosophie, workflow complet et raccourcis.",
        sections: &[
            DocSection {
                heading: "1. Qu'est-ce que Naxios et pourquoi Local-First ?",
                body: "Naxios est une application desktop native écrite en Rust qui réunit trois outils essentiels du développeur au même endroit :\n• Un gestionnaire de projet agile (inspiré de Linear et Jira) : projets, sprints, tableau Kanban avec drag-and-drop, tâches, critères d'acceptation, labels et commentaires.\n• Un vrai client Git intégré : détection en direct de vos fichiers modifiés, diffs colorés, staging, commits, branches, historique, résolution visuelle des conflits de merge et vérifications automatiques avant push.\n• Un serveur MCP local (Model Context Protocol) permettant de connecter vos agents IA (Claude Code, Codex, Gemini CLI) sans jamais ouvrir de port réseau.\n\nToutes vos données sont stockées localement sur votre ordinateur dans une base SQLite : démarrage instantané, confidentialité totale et fonctionnement 100 % hors ligne.",
            },
            DocSection {
                heading: "2. Playbook complet : livrer une fonctionnalité de A à Z",
                body: "Voici le cycle de travail recommandé dans Naxios :\n1) Créez un projet (rail gauche → Projets → + New project) avec un préfixe court (ex. NX) et le chemin de votre dossier Git local.\n2) Créez et activez un Sprint (onglet Sprints → + Create sprint → Set active) pour fixer votre objectif de la semaine.\n3) Créez une tâche (Tableau → + New issue) avec un titre clair, une priorité, une estimation en heures (boutons − / +) et 3 à 5 Acceptance Criteria concrets.\n4) Créez une branche dédiée (Git → Branches → Create branch, ex. feat/12-login) et glissez votre tâche dans « In progress ».\n5) Codez en Mode Focus (bouton Focus dans la tâche) et cochez chaque Acceptance Criterion au fur et à mesure.\n6) Vérifiez vos diffs (Git → Changes), stagez vos fichiers (+), lancez vos vérifications pré-push (Git → Checks), commitez puis poussez (Push).\n7) Glissez la tâche dans « Done » : si GitHub est lié, l'Issue GitHub correspondante est automatiquement fermée !",
            },
            DocSection {
                heading: "3. Comprendre la navigation sans jamais se perdre",
                body: "• Rail gauche (Espace global — commun à tous vos projets) :\n  - Projets : créer, ouvrir ou supprimer un projet.\n  - Boîte (Inbox) : fil d'activité global et notifications.\n  - MCP & Agents : configurer Claude Code / Codex / Gemini CLI, permissions et journal d'audit.\n  - Guide : ce centre de documentation complet + lancement du tutoriel interactif.\n  - Paramètres : langue (Français / English / Deutsch) et thème (Clair / Sombre).\n\n• Barre supérieure (Projet actif uniquement) :\n  - Menu déroulant à gauche (ex. PF · Panier Futé) : basculer en 1 clic vers un autre projet.\n  - 5 onglets du projet : Aperçu, Tableau, Tâches, Sprints et Git.",
            },
            DocSection {
                heading: "4. Raccourcis clavier & astuces de productivité",
                body: "• Ctrl + K (ou Cmd + K) : ouvre la Command Palette pour rechercher instantanément une tâche ou naviguer au clavier.\n• Échap (Esc) : ferme la fenêtre modale active, le menu projet ou quitte le Mode Focus.\n• Entrée (Enter) : valide directement l'ajout d'un critère d'acceptation, d'un label ou d'un commentaire.\n• Glisser-déposer (Drag & Drop) : maintenez le clic sur une carte Kanban et déposez-la dans une autre colonne pour changer son statut.\n• Bouton « ? » (en haut à droite) : relance le tutoriel guidé interactif en 10 étapes à tout moment.",
            },
        ],
    },
    DocChapter {
        id: "projects",
        title: "Projets & Sprints",
        subtitle: "Structurer vos projets, isoler vos dépôts Git et piloter vos sprints.",
        sections: &[
            DocSection {
                heading: "1. Créer un projet et choisir son préfixe",
                body: "Ouvrez le menu projet en haut à gauche ou cliquez sur Projets dans le rail gauche, puis cliquez sur « + New project » :\n• Nom du projet : nom lisible affiché dans l'interface (ex. « Panier Futé », « API Paiements »).\n• Clé / Préfixe (2 à 4 lettres) : sert à générer automatiquement des identifiants uniques pour chaque tâche (ex. PF → PF-001, PF-002).\n• Dossier Git local (optionnel) : chemin absolu vers votre dossier contenant .git (ex. C:\\Users\\Moi\\code\\mon-app). Vous pouvez aussi l'attacher plus tard dans l'onglet Git.",
            },
            DocSection {
                heading: "2. Isolation stricte des dépôts Git & GitHub par projet",
                body: "Chaque projet dans Naxios possède son propre dossier Git local indépendant.\n• Si vous créez un nouveau projet sans renseigner de dossier Git, l'onglet Git reste propre et vide (aucun fichier d'un autre projet ne s'y mélange).\n• De la même manière, la synchronisation GitHub utilise uniquement le dépôt lié au projet actif : vos tâches ne risquent jamais d'être envoyées vers le mauvais dépôt GitHub.\n• Si vous souhaitez supprimer un projet de test, utilisez le bouton supprimer (corbeille) sur la page Projets.",
            },
            DocSection {
                heading: "3. Concevoir et activer un Sprint efficace",
                body: "Un Sprint est une période courte (souvent 1 à 2 semaines) dédiée à un objectif mesurable.\n• Ouvrez l'onglet Sprints dans la barre du haut.\n• Saisissez un nom clair (ex. « Sprint 04 — Authentification ») et un objectif précis (ex. « Connexion OAuth + tests E2E »).\n• Cliquez sur « + Create sprint », puis cliquez sur « Set active » pour en faire votre sprint courant.\n• Bonne pratique : gardez un sprint réaliste (ex. 20 à 40 heures estimées) afin de livrer régulièrement des incréments terminés.",
            },
            DocSection {
                heading: "4. Exploiter l'écran Aperçu (Overview)",
                body: "L'Aperçu vous donne un diagnostic instantané de votre sprint :\n• Anneau de progression animé : pourcentage de tâches au statut Done.\n• Grille Bento (4 cartes) : heures estimées restantes, tâches actuellement en cours, nombre de fichiers modifiés dans Git et statut du serveur MCP.\n• Panneau bas : accès direct à la liste des tâches du sprint (cliquables) et au journal d'activité récente.",
            },
        ],
    },
    DocChapter {
        id: "issues",
        title: "Tâches, Critères & Focus",
        subtitle: "Maîtriser le Kanban, les Acceptance Criteria, les Labels, le Focus et GitHub.",
        sections: &[
            DocSection {
                heading: "1. Cycle de vie d'une tâche & Tableau Kanban",
                body: "Chaque tâche traverse 5 statuts clairs :\n• Backlog : idée ou besoin identifié pour plus tard.\n• To do : tâche prête à être démarrée dans le sprint actif.\n• In progress : vous travaillez activement dessus (limitez-vous à 1 ou 2 tâches simultanées).\n• In review : code terminé, en attente de relecture / PR / tests.\n• Done : tous les critères d'acceptation sont validés et le code est mergé.\n\nSur le Tableau, vous pouvez déplacer une carte par glisser-déposer (Drag & Drop), cliquer sur sa flèche rapide, ou basculer en vue Liste pour filtrer par mot-clé et priorité.",
            },
            DocSection {
                heading: "2. Écrire d'excellents Acceptance Criteria",
                body: "Les Acceptance Criteria (critères d'acceptation) forment le contrat objectif qui prouve qu'une tâche est réellement terminée.\n• Exemple faible (trop vague) : « Faire marcher le login ».\n• Exemple excellent (vérifiable) :\n  1) Le formulaire valide le format d'email et affiche une erreur claire si invalide.\n  2) Un mot de passe incorrect renvoie une erreur 401 sans fuiter l'existence du compte.\n  3) Après connexion réussie, le token JWT est stocké et l'utilisateur est redirigé vers /dashboard.\n  4) Les tests unitaires d'authentification passent à 100 %.\n\nAjoutez vos critères directement dans la fiche tâche (tapez puis Entrée ou cliquez sur la flèche) et cochez-les un par un.",
            },
            DocSection {
                heading: "3. Labels, Estimations, Commentaires & Mode Focus",
                body: "• Labels rapides avec icônes vectorielles : cliquez sur bug, feat, ui, perf ou security, ou créez vos propres tags personnalisés (ex. backend, hotfix).\n• Estimation en heures : ajustez rapidement la durée grâce aux boutons − et + dans la création ou l'édition de tâche.\n• Commentaires : consignez vos décisions techniques, liens de PR ou blocages rencontrés.\n• Mode Focus : cliquez sur « Focus » en haut à droite d'une tâche pour masquer toute l'interface et afficher uniquement la tâche active, sa checklist et sa branche Git.",
            },
            DocSection {
                heading: "4. Synchronisation bidirectionnelle avec GitHub Issues",
                body: "Prérequis : votre projet doit pointer vers un dossier Git ayant un remote GitHub, et GitHub CLI (gh) doit être connecté (vérifiable avec « gh auth status »).\n• Création automatique : créer une tâche dans Naxios crée immédiatement l'Issue correspondante sur GitHub et affiche le badge vert « GH #N ».\n• Fermeture / Réouverture auto : déplacer une tâche vers « Done » ferme l'Issue sur GitHub ; la ressortir de « Done » la rouvre.\n• Import sans doublons : cliquez sur « Sync GitHub » sur le Tableau pour importer les Issues GitHub déjà ouvertes sur le dépôt du projet actif. Si des tâches n'existent que dans Naxios, il propose ensuite de les envoyer sur GitHub, après votre confirmation.",
            },
        ],
    },
    DocChapter {
        id: "git",
        title: "Git, Conflits & Checks",
        subtitle: "Diffs en temps réel, branches, résolution de conflits et vérifications pré-push.",
        sections: &[
            DocSection {
                heading: "1. Changes, Staging & Diffs en temps réel",
                body: "Dans Git → Changes, Naxios surveille votre dossier local en continu :\n• Chaque fichier modifié, ajouté ou supprimé apparaît automatiquement dans la liste.\n• Cliquez sur un fichier pour lire son diff unifié (vert = lignes ajoutées, rouge = lignes supprimées).\n• Cliquez sur « + » pour stager un fichier (l'inclure dans le prochain commit) ou « − » pour le retirer du staging.\n• Rédigez un message de commit clair (ou cliquez sur la suggestion automatique), puis cliquez sur Commit, Fetch ou Push.",
            },
            DocSection {
                heading: "2. Historique, Branches & Pull Requests",
                body: "• History : consulte les derniers commits du dépôt (hash court, message, auteur et date).\n• Branches : liste toutes vos branches locales, permet de basculer en 1 clic (Checkout) ou de créer une nouvelle branche (ex. feat/42-export-csv).\n• Pull Requests : affiche les Pull Requests GitHub du dépôt (OPEN, MERGED, CLOSED) via GitHub CLI.",
            },
            DocSection {
                heading: "3. Résoudre un conflit de merge étape par étape",
                body: "Lorsqu'un merge ou un rebase modifie les mêmes lignes sur deux branches, Git insère des marqueurs de conflit (<<<<<<< / ======= / >>>>>>>). Dans Git → Conflicts :\n1) Naxios détecte automatiquement chaque fichier en conflit et chaque bloc concerné.\n2) Comparez votre version locale (Ours) avec la version entrante (Theirs).\n3) Choisissez en un clic :\n   - Keep Ours : conserve uniquement votre version.\n   - Keep Theirs : adopte uniquement la version entrante.\n   - Keep Both : conserve les deux blocs l'un à la suite de l'autre.\n4) Naxios réécrit proprement le fichier et le stage automatiquement : vous n'avez plus qu'à commiter !",
            },
            DocSection {
                heading: "4. Vérifications personnalisées pré-push (Git → Checks)",
                body: "Les Pre-Push Checks empêchent de pousser du code cassé sur GitHub. Toute règle activée et marquée « Blocks Push » s'exécute avant git push et annule l'envoi si la commande échoue.\n\nExemples de commandes prêtes à l'emploi selon votre stack :\n• Rust : cargo check --workspace  |  cargo test --workspace  |  cargo clippy -- -D warnings\n• Node / TypeScript : npm run build  |  npm test  |  npx tsc --noEmit\n• Python : pytest  |  ruff check .\n• Test de démarrage (boot check) : lancez un script qui démarre votre serveur ou binaire pendant 3 secondes et vérifie qu'il répond 200 OK avant de le fermer.\n\nVous pouvez tester chaque règle individuellement (Run) ou toutes ensemble (Run all checks).",
            },
        ],
    },
    DocChapter {
        id: "mcp",
        title: "MCP, Agents & Sécurité",
        subtitle: "Connecter Claude Code, Codex ou Gemini CLI en local avec contrôle total.",
        sections: &[
            DocSection {
                heading: "1. Architecture du serveur MCP local (naxios-mcp)",
                body: "Naxios embarque un véritable serveur MCP JSON-RPC 2.0 (binaire naxios-mcp) qui communique exclusivement via stdio (entrée/sortie standard) :\n• Aucun serveur HTTP exposé sur le réseau.\n• Partage en direct de la même base SQLite que l'application desktop : quand un agent crée une tâche ou lit un sprint, l'interface se met à jour automatiquement.",
            },
            DocSection {
                heading: "2. Connecter Claude Code, Codex ou Gemini CLI",
                body: "1) Compilez ou localisez le binaire naxios-mcp (généré dans target/debug/naxios-mcp.exe ou target/release/naxios-mcp.exe).\n2) Ouvrez l'écran MCP & Agents dans le rail gauche de Naxios.\n3) Copiez le bloc de configuration JSON affiché dans le panneau de droite et collez-le dans le fichier de configuration MCP de votre outil (Claude Code, Codex ou Gemini CLI).\n4) Outils exposés par Naxios : lecture des projets/sprints/tâches, création/mise à jour de tâches, inspection du statut Git et journalisation d'activité.",
            },
            DocSection {
                heading: "3. Permissions granulaires, File d'approbation & Audit Log",
                body: "Dans MCP & Agents, cliquez sur un client connecté puis sur chaque capacité pour choisir sa politique :\n• Allowed (vert) : exécution immédiate autorisée.\n• Approval (ambre) : l'action est mise en pause dans la file « Pending Approvals » jusqu'à ce que vous cliquiez sur Approve ou Reject.\n• Blocked (rouge) : action strictement interdite et refusée.\n\nChaque appel d'outil (autorisé, en attente ou refusé) est enregistré avec son horodatage dans l'Audit Log pour une traçabilité complète.",
            },
        ],
    },
    DocChapter {
        id: "glossary",
        title: "Glossaire (Agile, Git & MCP)",
        subtitle: "Définitions claires et concrètes de tous les termes utilisés dans Naxios.",
        sections: &[
            DocSection {
                heading: "Gestion de projet (Agile / Linear / Jira)",
                body: "• Issue / Tâche : unité de travail concrète (fonctionnalité, correction de bug ou refactoring) identifiée par une clé unique (ex. PF-024).\n• Backlog : réservoir ordonné des tâches prévues pour plus tard mais pas encore commencées.\n• Sprint : période fixe (1 à 2 semaines) avec un objectif clair et une capacité estimée en heures.\n• Epic : grand chantier regroupant plusieurs tâches liées autour d'un même objectif produit.\n• Acceptance Criteria : checklist objective de conditions vérifiables prouvant qu'une tâche est finie.\n• Priority vs Difficulty : la Priorité mesure l'urgence métier (Low → Urgent) ; la Difficulté mesure la complexité technique.\n• Kanban : tableau visuel en colonnes permettant de suivre le flux de travail et d'éviter les goulots d'étranglement.",
            },
            DocSection {
                heading: "Git & Qualité logicielle",
                body: "• Working Tree : ensemble des fichiers modifiés sur votre disque mais pas encore commités.\n• Staging Area (Staged) : sélection précise des fichiers (« + ») qui composeront le prochain commit.\n• Unified Diff : comparaison ligne par ligne montrant les ajouts (+) et suppressions (−).\n• Branch : ligne de développement isolée permettant de coder une fonctionnalité sans casser main.\n• Fetch vs Push : Fetch télécharge l'état du serveur sans toucher vos fichiers ; Push envoie vos commits locaux vers GitHub.\n• Merge Conflict : deux branches ont modifié les mêmes lignes ; vous devez choisir la version finale dans Git → Conflicts.\n• Pre-Push Check : vérification automatisée (compilation, tests, lint, boot) exécutée avant d'autoriser git push.",
            },
            DocSection {
                heading: "MCP & Architecture",
                body: "• MCP (Model Context Protocol) : protocole ouvert standard permettant à un agent IA d'interagir avec vos outils locaux.\n• stdio : mode de communication local par flux d'entrée/sortie standard (zéro port TCP ouvert).\n• Approval Queue : file de validation humaine pour les actions sensibles demandées par un agent.\n• Audit Log : historique immuable de chaque outil appelé par chaque agent, avec son résultat (Allowed / Denied).",
            },
        ],
    },
];

static DOCS_EN: [DocChapter; 6] = [
    DocChapter {
        id: "quickstart",
        title: "Quick Start",
        subtitle: "Master Naxios from A to Z: local-first architecture, full playbook, and shortcuts.",
        sections: &[
            DocSection {
                heading: "1. What is Naxios & Why Local-First?",
                body: "Naxios is a native Rust desktop application unifying three core developer workflows in one calm workspace:\n• Agile project tracking (inspired by Linear & Jira): projects, sprints, drag-and-drop Kanban board, issues, acceptance criteria, SVG labels, and comments.\n• Real Git tooling: live file watcher, syntax-colored unified diffs, staging, commits, branches, commit history, visual merge conflict resolver, and custom pre-push verification gates.\n• A local MCP server (Model Context Protocol) letting AI tools (Claude Code, Codex, Gemini CLI) connect securely over stdio with zero exposed network ports.\n\nEverything is stored locally on your machine in SQLite: instant startup, full privacy, and 100% offline support.",
            },
            DocSection {
                heading: "2. End-to-End Feature Playbook",
                body: "Recommended workflow for shipping any feature in Naxios:\n1) Create a Project (Left Rail → Projects → + New project) with a short key prefix (e.g. NX) and your local Git folder path.\n2) Create and activate a Sprint (Sprints tab → + Create sprint → Set active) with a clear weekly goal.\n3) Create an Issue (Board → + New issue) with priority, hour estimate (− / + stepper), and 3–5 verifiable Acceptance Criteria.\n4) Create a feature branch (Git → Branches → Create branch, e.g. feat/12-login) and drag the issue into 'In progress'.\n5) Switch on Focus Mode while coding and check off each Acceptance Criterion as you complete it.\n6) Review diffs (Git → Changes), stage files (+), run your Pre-Push Checks (Git → Checks), commit, and push.\n7) Drag the issue to 'Done' — if linked to GitHub, the corresponding GitHub Issue closes automatically!",
            },
            DocSection {
                heading: "3. Navigation Mental Model",
                body: "• Left Rail (Workspace — shared across all projects): Projects, Inbox, MCP & Agents, Guide (this documentation), and Settings (EN/FR/DE language & Light/Dark Glass theme).\n• Top Bar (Active Project only): Project Switcher dropdown on the left, followed by the 5 active project views: Overview, Board, Issues, Sprints, and Git.",
            },
            DocSection {
                heading: "4. Keyboard Shortcuts & Productivity Tips",
                body: "• Ctrl+K / Cmd+K: Open Command Palette to jump to any issue or view.\n• Esc: Close active modal, dropdown, or exit Focus Mode.\n• Enter: Submit new Acceptance Criteria, Labels, or Comments immediately.\n• Drag & Drop: Press and drag any Kanban card to move it across columns.\n• '?' button (top-right): Replay the 10-step live interactive tour anytime.",
            },
        ],
    },
    DocChapter {
        id: "projects",
        title: "Projects & Sprints",
        subtitle: "Create projects, isolate Git repositories, and plan focused sprints.",
        sections: &[
            DocSection {
                heading: "1. Creating a Project & Key Prefix",
                body: "Open the top-left Project Switcher or Projects in the left rail and click '+ New project':\n• Name: Display name shown across the app (e.g. 'Payments API').\n• Key Prefix (2–4 letters): Automatically numbers every issue (e.g. PAY → PAY-001, PAY-002).\n• Local Git Path (optional): Absolute path to the folder containing .git. You can also attach or change it later in the Git tab.",
            },
            DocSection {
                heading: "2. Strict Per-Project Git & GitHub Isolation",
                body: "Every project owns its own independent local repository path:\n• A newly created project without a linked Git folder displays a clean, empty Git view — never leaking files from another project.\n• GitHub Issues sync always targets the active project's own GitHub remote, preventing cross-project sync mistakes.\n• Delete unwanted or test projects anytime from the Projects screen.",
            },
            DocSection {
                heading: "3. Planning & Activating Sprints",
                body: "A Sprint is a focused 1–2 week timebox with a concrete goal. Open Sprints, enter a name (e.g. 'Sprint 04') and goal, click '+ Create sprint', then click 'Set active'. Keep sprints realistically sized (20–40 estimated hours) so work finishes cleanly.",
            },
            DocSection {
                heading: "4. Reading the Overview Dashboard",
                body: "Overview combines a 60fps animated Sprint Progress Ring, a 2×2 Bento grid (remaining hours, active issues, working tree file count, MCP status), and a full-width bottom row listing active Sprint Issues alongside Recent Activity.",
            },
        ],
    },
    DocChapter {
        id: "issues",
        title: "Issues, Criteria & Focus",
        subtitle: "Master Kanban, Acceptance Criteria, Labels, Focus Mode, and GitHub Sync.",
        sections: &[
            DocSection {
                heading: "1. Issue Lifecycle & Kanban Drag-and-Drop",
                body: "Issues move through 5 stages: Backlog → To do → In progress → In review → Done. Drag and drop cards directly between columns, click the quick-advance arrow, or switch to List mode to filter by keyword and priority.",
            },
            DocSection {
                heading: "2. Writing Verifiable Acceptance Criteria",
                body: "Acceptance Criteria are the objective 'Definition of Done' checklist for an issue.\n• Weak: 'Make login work'.\n• Strong:\n  1) Email format is validated client-side with clear inline error feedback.\n  2) Invalid credentials return HTTP 401 without leaking whether the email exists.\n  3) Successful login stores the session token and redirects to /dashboard.\n  4) Unit tests for auth handlers pass 100%.\n\nPress Enter or click the arrow button to add criteria, then click each row to check it off.",
            },
            DocSection {
                heading: "3. SVG Quick Tags, Steppers, Comments & Focus Mode",
                body: "• Quick tags (bug, feat, ui, perf, security) use crisp vector icons, plus you can add custom tags.\n• Use − / + steppers to adjust hour estimates with the mouse.\n• Record technical decisions in Comments.\n• Click 'Focus' to hide all navigation chrome and concentrate on the active issue, its checklist, and its Git branch.",
            },
            DocSection {
                heading: "4. Bidirectional GitHub Issues Sync",
                body: "Requirements: a local Git repo with a GitHub remote attached to the project, and GitHub CLI authenticated ('gh auth status').\n• Creating an issue in Naxios creates a matching GitHub Issue and attaches a green 'GH #N' badge.\n• Moving a synced issue to Done closes it on GitHub; moving it back reopens it.\n• Click 'Sync GitHub' on the Board to import existing GitHub issues without duplicates. If some issues exist only in Naxios, it then offers to send them to GitHub after you confirm.",
            },
        ],
    },
    DocChapter {
        id: "git",
        title: "Git, Conflicts & Checks",
        subtitle: "Live diffs, branches, merge conflict resolution, and custom pre-push gates.",
        sections: &[
            DocSection {
                heading: "1. Live Working Tree, Staging & Diffs",
                body: "Attach any local Git folder in Git → Changes. Naxios watches the folder automatically, displays color-coded unified diffs (green additions, red deletions), lets you stage (+) or unstage (−) individual files, suggests commit messages, and runs Commit, Fetch, and Push.",
            },
            DocSection {
                heading: "2. History, Branches & Pull Requests",
                body: "• History: browse recent commits with short hashes, messages, authors, and timestamps.\n• Branches: switch branches (Checkout) or create new feature branches in 1 click.\n• Pull Requests: inspect GitHub PR status (OPEN, MERGED, CLOSED) via gh CLI.",
            },
            DocSection {
                heading: "3. Visual Merge Conflict Resolver",
                body: "When a merge or rebase triggers conflicts (<<<<<<< / ======= / >>>>>>>), open Git → Conflicts to compare Ours vs Theirs side-by-side and resolve each hunk in 1 click: Keep Ours, Keep Theirs, or Keep Both. Naxios rewrites and stages the resolved file automatically.",
            },
            DocSection {
                heading: "4. Custom Pre-Push Verification Checks",
                body: "In Git → Checks, define automated verification commands that run before git push. Any enabled check marked 'Blocks Push' stops the push if it fails.\n\nReady-to-use recipes:\n• Rust: cargo check --workspace  |  cargo test --workspace\n• Node / TypeScript: npm run build  |  npm test  |  npx tsc --noEmit\n• Python: pytest  |  ruff check .\n• App Boot / Smoke Test: run a script that starts your app/server for 3 seconds and verifies a healthy exit or HTTP 200.",
            },
        ],
    },
    DocChapter {
        id: "mcp",
        title: "MCP, Agents & Security",
        subtitle: "Connect Claude Code, Codex, or Gemini CLI safely over local stdio.",
        sections: &[
            DocSection {
                heading: "1. Local stdio MCP Server",
                body: "Naxios ships with a real JSON-RPC 2.0 MCP server (naxios-mcp) communicating over local stdio with zero open network ports. It shares the exact same SQLite database as the desktop UI, so agent actions appear live.",
            },
            DocSection {
                heading: "2. Connecting External Clients",
                body: "Open MCP & Agents in the left rail, copy the ready-made JSON config snippet, and paste it into your Claude Code, Codex, or Gemini CLI MCP configuration.",
            },
            DocSection {
                heading: "3. Per-Capability Permissions & Audit Log",
                body: "Click any capability for a client to cycle between Allowed (immediate), Approval (queued in Pending Approvals for human Approve/Reject), and Blocked (denied). Every call is persisted in the SQLite Audit Log.",
            },
        ],
    },
    DocChapter {
        id: "glossary",
        title: "Glossary (Agile, Git & MCP)",
        subtitle: "Plain-language definitions for every term used in Naxios.",
        sections: &[
            DocSection {
                heading: "Agile Terms",
                body: "• Issue: A concrete unit of work (feature, bug, task) with a unique key (e.g. PF-024).\n• Backlog: Ordered list of planned tasks waiting for a future sprint.\n• Sprint: Fixed 1–2 week iteration with a clear goal and hour capacity.\n• Epic: High-level initiative grouping related issues.\n• Acceptance Criteria: Objective checklist proving an issue is complete.\n• Priority vs Difficulty: Business urgency (Low → Urgent) vs technical complexity.",
            },
            DocSection {
                heading: "Git & MCP Terms",
                body: "• Working Tree: Uncommitted local file edits on disk.\n• Staged: Files selected (+) for the next commit.\n• Unified Diff: Line-by-line comparison of additions and deletions.\n• Merge Conflict: Overlapping edits between two branches requiring resolution.\n• Pre-Push Check: Automated shell verification run before allowing git push.\n• MCP (Model Context Protocol): Open standard for controlled AI tool access over local stdio.\n• Audit Log: Timestamped history of every MCP tool invocation and policy decision.",
            },
        ],
    },
];

static DOCS_DE: [DocChapter; 6] = [
    DocChapter {
        id: "quickstart",
        title: "Schnellstart",
        subtitle: "Naxios von A bis Z: Local-First-Architektur, Workflow-Playbook & Tastenkürzel.",
        sections: &[
            DocSection {
                heading: "1. Was ist Naxios & warum Local-First?",
                body: "Naxios ist eine native Rust-Desktop-App, die agiles Projektmanagement (wie Linear/Jira), echte lokale Git-Werkzeuge (Diffs, Branches, Konfliktlösung, Pre-Push-Checks) und einen lokalen MCP-Server vereint. Alle Daten bleiben lokal in SQLite — schnell, privat und 100 % offline nutzbar.",
            },
            DocSection {
                heading: "2. Feature-Playbook von A bis Z",
                body: "1) Projekt anlegen (Projekte → + New project) mit kurzem Präfix (z. B. NX) und lokalem Git-Pfad.\n2) Sprint anlegen und mit 'Set active' aktivieren.\n3) Aufgabe erstellen (+ New issue) mit Priorität, Stundenschätzung (− / +) und 3–5 klaren Akzeptanzkriterien.\n4) Feature-Branch anlegen (Git → Branches) und Karte auf dem Board per Drag & Drop in 'In progress' ziehen.\n5) Im Fokus-Modus programmieren und Kriterien abhaken.\n6) Diffs prüfen, stagen (+), Pre-Push-Checks ausführen, committen und pushen.\n7) Aufgabe in 'Done' ziehen — verknüpfte GitHub-Issues werden automatisch geschlossen.",
            },
            DocSection {
                heading: "3. Navigation & Tastenkürzel",
                body: "• Linke Leiste (Workspace): Projekte, Posteingang, MCP & Agenten, Anleitung, Einstellungen.\n• Obere Leiste (Aktives Projekt): Projektwechsler, Übersicht, Board, Aufgaben, Sprints, Git.\n• Strg+K: Command Palette | Esc: Schließen / Fokus beenden | Enter: Kriterium/Label/Kommentar absenden.",
            },
        ],
    },
    DocChapter {
        id: "projects",
        title: "Projekte & Sprints",
        subtitle: "Projekte anlegen, Git-Ordner sauber isolieren und Sprints steuern.",
        sections: &[
            DocSection {
                heading: "1. Projekte & strikte Git-Isolation",
                body: "Jedes Projekt hat seinen eigenen lokalen Git-Pfad. Ein neues Projekt ohne verknüpften Git-Ordner zeigt einen sauberen, leeren Git-Bereich — ohne Dateien oder GitHub-Issues aus anderen Projekten zu vermischen.",
            },
            DocSection {
                heading: "2. Sprints & Übersicht",
                body: "Lege im Tab 'Sprints' kurze 1–2-wöchige Sprints mit klarem Ziel an und aktiviere sie mit 'Set active'. Die Übersicht zeigt den animierten Fortschrittsring, 4 Bento-Kennzahlen sowie die Aufgabenliste und letzte Aktivitäten.",
            },
        ],
    },
    DocChapter {
        id: "issues",
        title: "Aufgaben, Kriterien & Fokus",
        subtitle: "Kanban Drag & Drop, Akzeptanzkriterien, Labels, Fokus-Modus und GitHub-Sync.",
        sections: &[
            DocSection {
                heading: "1. Akzeptanzkriterien richtig formulieren",
                body: "Akzeptanzkriterien (Acceptance Criteria) sind die objektive Checkliste für 'Fertig'. Statt 'Login bauen' formuliere überprüfbare Punkte (z. B. E-Mail-Validierung, HTTP 401 bei falschem Passwort, Weiterleitung nach Login, grüne Unit-Tests).",
            },
            DocSection {
                heading: "2. Labels, Fokus-Modus & GitHub-Synchronisation",
                body: "• Nutze Vektor-Quick-Tags (bug, feat, ui, perf, security) oder eigene Labels.\n• Der Fokus-Modus blendet alle Menüs aus.\n• Bei verknüpftem GitHub-Repo (gh auth status) werden neue Aufgaben auf GitHub angelegt (GH #N), bei 'Done' automatisch geschlossen und per 'Sync GitHub' ohne Duplikate importiert.",
            },
        ],
    },
    DocChapter {
        id: "git",
        title: "Git, Konflikte & Checks",
        subtitle: "Live-Diffs, Branches, Merge-Konfliktlösung und eigene Pre-Push-Checks.",
        sections: &[
            DocSection {
                heading: "1. Changes, History, Branches & PRs",
                body: "Verbinde jeden lokalen Git-Ordner für automatische Dateierkennung, farbige Unified Diffs, Staging (+ / −), Commits, git log, Branch-Wechsel/Erstellung und GitHub Pull Requests.",
            },
            DocSection {
                heading: "2. Merge-Konflikte & eigene Pre-Push-Checks",
                body: "• Git → Conflicts: vergleicht Ours vs. Theirs und löst Konflikte mit 1 Klick (Keep Ours / Keep Theirs / Keep Both) inklusive automatischem Staging.\n• Git → Checks: definiere eigene Shell-Befehle (z. B. cargo test, npm run build, pytest oder einen App-Boot-Test). Aktivierte 'Blocks Push'-Regeln stoppen git push bei jedem Fehler.",
            },
        ],
    },
    DocChapter {
        id: "mcp",
        title: "MCP, Agenten & Sicherheit",
        subtitle: "Claude Code, Codex und Gemini CLI lokal und sicher über stdio verbinden.",
        sections: &[
            DocSection {
                heading: "Lokaler MCP-Server, Berechtigungen & Audit-Log",
                body: "Der lokale JSON-RPC-2.0-Server (naxios-mcp) läuft ohne Netzwerkport direkt über stdio und teilt die SQLite-Datenbank mit der UI. Kopiere die JSON-Konfiguration aus 'MCP & Agenten' und steuere jede Fähigkeit pro Client (Allowed / Approval / Blocked) mit vollständigem Audit-Log.",
            },
        ],
    },
    DocChapter {
        id: "glossary",
        title: "Glossar (Agile, Git & MCP)",
        subtitle: "Klare Erklärungen aller Fachbegriffe in Naxios.",
        sections: &[
            DocSection {
                heading: "Agile, Git & MCP Begriffe",
                body: "• Issue: Konkrete Aufgabe mit eindeutiger ID (z. B. PF-024).\n• Backlog: Geplante Aufgaben für spätere Sprints.\n• Sprint: Zeitbox (1–2 Wochen) mit klarem Ziel.\n• Acceptance Criteria: Überprüfbare Fertigstellungs-Checkliste.\n• Working Tree / Staged / Diff: Lokale Änderungen, ausgewählte Commit-Dateien und Zeilenvergleich.\n• Merge Conflict: Überschneidende Änderungen zweier Branches.\n• Pre-Push Check: Automatische Prüfung vor git push.\n• MCP & Audit Log: Standardisiertes KI-Tool-Protokoll über stdio mit lückenlosem Protokoll.",
            },
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tutorial_has_ten_steps_and_six_doc_chapters_per_language() {
        for lang in Language::ALL {
            assert_eq!(tutorial_steps(lang).len(), 10);
            assert_eq!(doc_chapters(lang).len(), 6);
        }
    }
}
