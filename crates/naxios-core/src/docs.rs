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
        subtitle: "Prendre en main Naxios en 2 minutes et comprendre son architecture.",
        sections: &[
            DocSection {
                heading: "Qu'est-ce que Naxios ?",
                body: "Naxios est une application desktop native en Rust qui combine un gestionnaire de projet agile (comme Linear/Jira), un client Git complet et un serveur MCP local. Toutes vos données sont enregistrées sur votre disque dans une base SQLite (zéro cloud obligatoire, utilisable hors ligne).",
            },
            DocSection {
                heading: "Comprendre la navigation",
                body: "• Rail gauche (Espace global) : Projets (changer/créer un projet), Boîte (notifications & activité), MCP & Agents (permissions & audit), Guide (cette documentation) et Paramètres (langue FR/DE/EN et thème Clair/Sombre).\n• Barre du haut (Projet actif) : Sélecteur de projet à gauche, puis les 5 vues du projet actif : Aperçu, Tableau, Tâches, Sprints et Git.",
            },
            DocSection {
                heading: "Raccourcis clavier essentiels",
                body: "• Ctrl + K (ou Cmd + K) : ouvre la Command Palette pour chercher une tâche ou sauter instantanément vers n'importe quel écran.\n• Échap (Esc) : ferme la modale ouverte ou quitte le Mode Focus.\n• Bouton « ? » en haut à droite : relance le tutoriel guidé en 10 étapes à tout moment.",
            },
        ],
    },
    DocChapter {
        id: "projects",
        title: "Projets & Sprints",
        subtitle: "Structurer vos projets, lier vos dossiers Git et planifier vos sprints.",
        sections: &[
            DocSection {
                heading: "Créer un projet et lier un dossier Git",
                body: "Cliquez sur le sélecteur de projet en haut à gauche (ex. PF · Panier Futé) ou sur l'icône Dossier du rail gauche, puis cliquez sur « + New project ».\n• Nom : le nom affiché du projet.\n• Préfixe : 2 à 4 lettres utilisées pour numéroter vos tâches automatiquement (ex. NX → NX-001, NX-002).\n• Chemin Git local : indiquez le dossier contenant votre .git (ex. C:\\Users\\...\\MonProjet) pour activer la détection des changements, le git log, les branches et la synchro GitHub.",
            },
            DocSection {
                heading: "Créer et activer un Sprint",
                body: "Un Sprint est une itération courte (1 à 2 semaines) focalisée sur un objectif clair. Ouvrez l'onglet Sprints dans la barre du haut, renseignez le nom (ex. Sprint 04) et l'objectif (ex. Authentification), puis cliquez sur « + Create sprint ». Cliquez ensuite sur « Set active » pour que ce sprint devienne le sprint principal suivi sur l'Aperçu et le Tableau.",
            },
            DocSection {
                heading: "Lire la progression du Sprint",
                body: "Sur l'Aperçu, l'anneau animé indique le pourcentage de tâches au statut Done par rapport au nombre total de tâches du projet, tandis que la carte Progression Sprint affiche les heures estimées restantes.",
            },
        ],
    },
    DocChapter {
        id: "issues",
        title: "Tâches, Critères & Focus",
        subtitle: "Maîtriser le Kanban, les Acceptance Criteria, les Labels et la synchro GitHub.",
        sections: &[
            DocSection {
                heading: "Créer et faire avancer une tâche",
                body: "Cliquez sur « + New issue » (ou sur « + Add issue » en bas d'une colonne Kanban). Choisissez un titre clair, une description optionnelle, une priorité (Low, Medium, High, Urgent) et une estimation en heures. Sur le Tableau, cliquez sur la flèche « → » d'une carte pour la faire passer à la colonne suivante, ou ouvrez la tâche pour changer son statut directement.",
            },
            DocSection {
                heading: "À quoi servent les Acceptance Criteria ?",
                body: "Les Acceptance Criteria (critères d'acceptation) répondent à la question : « Comment savoir de manière objective que cette tâche est terminée ? ». Par exemple, pour une tâche « Comparateur de prix », les critères sont : 1) Récupérer les prix depuis l'API, 2) Trier par prix croissant, 3) Gérer les erreurs réseau, 4) Valider les calculs. Cocher chaque critère vous évite d'oublier des cas limites avant de fermer la tâche.",
            },
            DocSection {
                heading: "Labels, Commentaires, Édition & Mode Focus",
                body: "• Labels : ajoutez des tags courts (api, bug, ui, urgent) pour catégoriser visuellement vos cartes.\n• Commentaires : gardez une trace datée de vos notes techniques ou décisions sur la tâche.\n• Edit issue : modifie le titre, la description et l'estimation inline.\n• Focus : isole uniquement la tâche active et sa checklist sans aucune distraction.",
            },
            DocSection {
                heading: "Synchronisation bidirectionnelle avec GitHub",
                body: "Si le projet est lié à un dépôt GitHub et que GitHub CLI (gh) est connecté :\n• Créer une tâche dans Naxios crée automatiquement l'Issue correspondante sur GitHub (badge GH #N).\n• Passer une tâche synchronisée à Done ferme l'Issue sur GitHub (et la ressortir de Done la rouvre).\n• Le bouton « Sync GitHub » sur le Tableau importe les Issues GitHub existantes sans doublons.",
            },
        ],
    },
    DocChapter {
        id: "git",
        title: "Git, Conflits & Checks",
        subtitle: "Gérer vos diffs, branches, conflits de merge et vérifications automatiques pré-push.",
        sections: &[
            DocSection {
                heading: "Changes, Staging & Diffs",
                body: "Dans Git → Changes, Naxios surveille automatiquement votre dépôt local. Cliquez sur un fichier modifié pour inspecter son diff coloré (lignes + en vert, - en rouge). Cliquez sur « + » pour stager un fichier (ou « − » pour le retirer du staging), puis écrivez un message de commit (ou cliquez sur « Review commit » pour reprendre la suggestion) et validez avec Commit.",
            },
            DocSection {
                heading: "Branches, History & Pull Requests",
                body: "• History : affiche les derniers commits (hash court, message, auteur, date).\n• Branches : permet de changer de branche (Checkout) ou d'en créer une nouvelle (Create branch).\n• Pull Requests : liste vos PRs GitHub (OPEN, MERGED, CLOSED) via gh.",
            },
            DocSection {
                heading: "Résoudre un conflit de merge dans l'app",
                body: "Si un merge ou un rebase provoque un conflit (marqueurs <<<<<<< / ======= / >>>>>>>), ouvrez Git → Conflicts. Naxios affiche côte à côte votre version (Ours) et la version entrante (Theirs), et vous permet de résoudre en 1 clic : Keep Ours, Keep Theirs ou Keep Both (le fichier est automatiquement réécrit et stagé).",
            },
            DocSection {
                heading: "Vérifications personnalisées pré-push (Git → Checks)",
                body: "Avant de pousser du code sur GitHub, vous pouvez imposer des vérifications automatiques (ex. vérifier que le projet compile, que les tests passent, ou que l'app démarre bien). Ajoutez un preset (+ Cargo Check, + Cargo Test, + Build Desktop UI) ou créez votre propre commande shell. Toute vérification activée et marquée « Blocks Push » s'exécute automatiquement quand vous cliquez sur Push et bloque l'envoi en cas d'échec !",
            },
        ],
    },
    DocChapter {
        id: "mcp",
        title: "MCP, Agents & Sécurité",
        subtitle: "Connecter Claude Code, Codex ou Gemini CLI en toute sécurité.",
        sections: &[
            DocSection {
                heading: "Comment fonctionne le serveur MCP local ?",
                body: "Naxios inclut un vrai serveur MCP JSON-RPC 2.0 (naxios-mcp) qui tourne localement via stdio — jamais exposé sur Internet. Il partage la même base SQLite que l'interface graphique : toute action effectuée par un agent apparaît en direct dans Naxios.",
            },
            DocSection {
                heading: "Permissions granulaires par agent",
                body: "Dans MCP & Agents, sélectionnez un client (Claude Code, Codex, Gemini CLI) et cliquez sur n'importe quelle capacité pour faire tourner sa politique :\n• Allowed (vert) : l'agent peut exécuter l'action librement.\n• Approval (ambre) : l'action est mise en file d'attente et exige votre clic Approve ou Reject.\n• Blocked (rouge) : l'action est strictement refusée et enregistrée comme Denied dans l'Audit Log.",
            },
        ],
    },
    DocChapter {
        id: "glossary",
        title: "Glossaire (Agile & Git)",
        subtitle: "Définitions simples de tous les termes utilisés dans Naxios.",
        sections: &[
            DocSection {
                heading: "Termes de gestion de projet (Agile / Linear / Jira)",
                body: "• Issue / Tâche : une unité de travail concrète (fonctionnalité, bug ou amélioration) avec un identifiant unique (ex. PF-024).\n• Backlog : la liste des tâches prévues pour plus tard, pas encore démarrées.\n• Sprint : une période fixe (1 à 2 semaines) regroupant les tâches prioritaires à livrer ensemble.\n• Epic : un grand thème qui regroupe plusieurs tâches liées (ex. « Système d'authentification »).\n• Acceptance Criteria : la checklist précise des conditions à remplir pour qu'une tâche soit considérée comme terminée.\n• Priority vs Difficulty : la Priorité mesure l'urgence métier (Low → Urgent), tandis que la Difficulté mesure la complexité technique.",
            },
            DocSection {
                heading: "Termes Git & MCP",
                body: "• Working Tree : l'état actuel de vos fichiers locaux modifiés mais pas encore commités.\n• Staged : les fichiers sélectionnés (« + ») qui feront partie du prochain commit.\n• Diff : la comparaison ligne par ligne entre l'ancienne et la nouvelle version d'un fichier.\n• Merge Conflict : deux branches ont modifié les mêmes lignes d'un fichier ; il faut choisir quelle version garder.\n• Pre-Push Check : une commande automatique (tests, build, boot) vérifiée avant d'autoriser git push.\n• MCP (Model Context Protocol) : protocole standard permettant à un agent IA d'appeler des outils métier de Naxios de façon contrôlée.",
            },
        ],
    },
];

static DOCS_EN: [DocChapter; 6] = [
    DocChapter {
        id: "quickstart",
        title: "Quick Start",
        subtitle: "Learn Naxios in 2 minutes and understand how everything fits together.",
        sections: &[
            DocSection {
                heading: "What is Naxios?",
                body: "Naxios is a native Rust desktop application combining agile project tracking (Linear/Jira), real Git tooling, and a local MCP server. All data stays locally on your machine in SQLite.",
            },
            DocSection {
                heading: "Navigation Mental Model",
                body: "• Left Rail (Workspace): Projects, Inbox, MCP & Agents, Guide, and Settings.\n• Top Bar (Active Project): Project switcher on the left, plus Overview, Board, Issues, Sprints, and Git.",
            },
            DocSection {
                heading: "Keyboard Shortcuts",
                body: "• Ctrl+K / Cmd+K: Open Command Palette.\n• Esc: Close modal or exit Focus Mode.\n• '?' button (top-right): Replay the 10-step live guided tour anytime.",
            },
        ],
    },
    DocChapter {
        id: "projects",
        title: "Projects & Sprints",
        subtitle: "Create projects, attach Git folders, and plan focused sprints.",
        sections: &[
            DocSection {
                heading: "Creating a Project",
                body: "Open Projects from the top-left switcher or left rail and click '+ New project'. Set a name, a short issue key prefix (e.g. PF), and optionally attach a local Git repository path.",
            },
            DocSection {
                heading: "Managing Sprints",
                body: "A Sprint is a focused 1–2 week iteration with a clear goal. Open the Sprints tab, create a new sprint with a goal, and click 'Set active' to track it on Overview and Board.",
            },
        ],
    },
    DocChapter {
        id: "issues",
        title: "Issues, Criteria & Focus",
        subtitle: "Master Kanban, Acceptance Criteria, Labels, Comments, and GitHub Sync.",
        sections: &[
            DocSection {
                heading: "What are Acceptance Criteria?",
                body: "Acceptance Criteria are the concrete 'Definition of Done' checklist for an issue. Checking off each requirement ensures nothing is missed before marking a task Done.",
            },
            DocSection {
                heading: "GitHub Issues Sync",
                body: "When linked to a GitHub repo via gh CLI: creating an issue also creates it on GitHub (GH #N), moving to/from Done closes/reopens it on GitHub, and 'Sync GitHub' imports existing GitHub issues.",
            },
            DocSection {
                heading: "Focus Mode",
                body: "Click 'Focus' on any issue to hide menus and work exclusively on that task's acceptance criteria and linked branch.",
            },
        ],
    },
    DocChapter {
        id: "git",
        title: "Git, Conflicts & Checks",
        subtitle: "Inspect diffs, manage branches, resolve merge conflicts, and gate git push.",
        sections: &[
            DocSection {
                heading: "Changes, History, Branches & PRs",
                body: "Attach any local Git folder in Git → Changes to see live file edits, syntax-colored diffs, stage/unstage, commit, browse git log, checkout/create branches, and list GitHub PRs.",
            },
            DocSection {
                heading: "Merge Conflict Resolver",
                body: "Open Git → Conflicts to view unmerged files side-by-side (Ours vs Theirs) and resolve them in 1 click (Keep Ours, Keep Theirs, or Keep Both).",
            },
            DocSection {
                heading: "Custom Pre-Push Checks",
                body: "In Git → Checks, add presets or custom shell commands (e.g. compile, test, or boot checks). Any enabled 'Blocks Push' check runs automatically before Push and stops pushing if it fails.",
            },
        ],
    },
    DocChapter {
        id: "mcp",
        title: "MCP, Agents & Security",
        subtitle: "Connect Claude Code, Codex, or Gemini CLI safely over local stdio.",
        sections: &[
            DocSection {
                heading: "Permissions & Audit Log",
                body: "Every MCP client has per-capability policies (Allowed / Approval / Blocked). Every tool call is recorded in the SQLite Audit Log and visible live in the UI.",
            },
        ],
    },
    DocChapter {
        id: "glossary",
        title: "Glossary (Agile & Git)",
        subtitle: "Plain-language definitions for every term used in Naxios.",
        sections: &[
            DocSection {
                heading: "Agile Terms",
                body: "• Issue: A trackable unit of work (feature, bug, task).\n• Backlog: Planned tasks waiting for a future sprint.\n• Sprint: A timeboxed iteration with a focused goal.\n• Acceptance Criteria: Objective checklist proving an issue is complete.\n• Priority vs Difficulty: Business urgency vs technical complexity.",
            },
            DocSection {
                heading: "Git & MCP Terms",
                body: "• Working Tree: Uncommitted local file modifications.\n• Staged: Files selected for the next commit.\n• Diff: Line-by-line comparison of changes.\n• Merge Conflict: Overlapping edits between two branches.\n• Pre-Push Check: Automated verification command run before git push.\n• MCP: Model Context Protocol for safe AI tool access.",
            },
        ],
    },
];

static DOCS_DE: [DocChapter; 6] = [
    DocChapter {
        id: "quickstart",
        title: "Schnellstart",
        subtitle: "Naxios in 2 Minuten verstehen und sofort loslegen.",
        sections: &[
            DocSection {
                heading: "Was ist Naxios?",
                body: "Naxios ist eine native Rust-Desktop-App, die agiles Projektmanagement, echte Git-Werkzeuge und einen lokalen MCP-Server vereint. Alle Daten bleiben lokal in SQLite.",
            },
            DocSection {
                heading: "Navigation & Tastenkürzel",
                body: "• Linke Leiste (Workspace): Projekte, Posteingang, MCP & Agenten, Anleitung, Einstellungen.\n• Obere Leiste (Aktives Projekt): Übersicht, Board, Aufgaben, Sprints, Git.\n• Strg+K: Command Palette öffnen | Esc: Schließen / Fokus beenden.",
            },
        ],
    },
    DocChapter {
        id: "projects",
        title: "Projekte & Sprints",
        subtitle: "Projekte anlegen, Git-Ordner verbinden und Sprints steuern.",
        sections: &[
            DocSection {
                heading: "Projekte & Sprints verwalten",
                body: "Klicke auf '+ New project', wähle Name, Präfix (z. B. PF) und lokalen Git-Pfad. Im Tab 'Sprints' erstellst du neue Sprints und aktivierst sie mit 'Set active'.",
            },
        ],
    },
    DocChapter {
        id: "issues",
        title: "Aufgaben, Kriterien & Fokus",
        subtitle: "Kanban, Akzeptanzkriterien, Labels, Kommentare und GitHub-Sync.",
        sections: &[
            DocSection {
                heading: "Wofür sind Akzeptanzkriterien?",
                body: "Akzeptanzkriterien (Acceptance Criteria) sind die verbindliche Checkliste, wann eine Aufgabe wirklich abgeschlossen ist. Mit 'Sync GitHub' werden Issues direkt mit GitHub synchronisiert.",
            },
        ],
    },
    DocChapter {
        id: "git",
        title: "Git, Konflikte & Checks",
        subtitle: "Diffs, Branches, Merge-Konfliktlösung und eigene Pre-Push-Checks.",
        sections: &[
            DocSection {
                heading: "Konflikte & Pre-Push-Checks",
                body: "Unter Git → Conflicts löst du Merge-Konflikte per Klick (Keep Ours / Theirs / Both). Unter Git → Checks definierst du eigene Shell-Prüfungen, die bei Fehlern den Push blockieren.",
            },
        ],
    },
    DocChapter {
        id: "mcp",
        title: "MCP, Agenten & Sicherheit",
        subtitle: "Claude Code, Codex und Gemini CLI lokal und sicher verbinden.",
        sections: &[
            DocSection {
                heading: "Granulare Berechtigungen",
                body: "Steuere jede Fähigkeit pro Client (Allowed / Approval / Blocked) mit vollständigem Audit-Log in SQLite.",
            },
        ],
    },
    DocChapter {
        id: "glossary",
        title: "Glossar (Agile & Git)",
        subtitle: "Klare Erklärungen aller Fachbegriffe in Naxios.",
        sections: &[
            DocSection {
                heading: "Wichtige Begriffe",
                body: "• Issue: Konkrete Aufgabe.\n• Backlog: Geplante Aufgaben für später.\n• Sprint: Zeitbox (1–2 Wochen) mit festem Ziel.\n• Acceptance Criteria: Fertigstellungs-Checkliste.\n• Working Tree / Staging / Diff: Lokale Git-Änderungen.\n• Pre-Push Check: Automatischer Test vor git push.",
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
