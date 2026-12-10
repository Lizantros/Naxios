# Nexus — Cahier des charges produit, technique et UX/UI

> Nom de travail provisoire : Nexus. Document de référence pour la conception Figma et le développement. Les exigences exprimées par le porteur du projet sont distinguées des recommandations techniques et graphiques à valider. Les exemples et estimations sont fictifs.

## 1. Vision et positionnement

Créer une application desktop native, multiplateforme, entièrement développée en Rust, réunissant la gestion Git, la gestion de projets logiciels, la planification agile et l'intelligence artificielle. Elle doit être intégralement accessible via MCP (Model Context Protocol), afin que les humains et les agents IA externes puissent travailler sur les mêmes projets, avec les mêmes fonctionnalités métier et les mêmes règles de sécurité.

Le produit ne doit pas être un simple client Git augmenté par un chatbot. Son intérêt est de faire communiquer l'état réel du code, les objectifs du projet, les tâches, les sprints et les actions des agents. Il doit comprendre ce que l'utilisateur veut construire, ce qu'il construit et ce qu'il lui reste à construire.

Références : Linear pour l'organisation et la sobriété, Jira pour la gestion agile, GitKraken et GitHub Desktop pour Git, Graphite pour les pull requests, Zed pour la rapidité et l'ergonomie. Les produits existants proposent déjà certaines intégrations Git et IA ; la différenciation visée tient à leur intégration profonde, au contexte local, à l'UX et à l'accès MCP intégral. Ce positionnement n'est pas une affirmation d'absence de concurrence.

Public initial proposé : développeurs indépendants, étudiants, petites agences, petites équipes de développement. À terme, équipes travaillant avec plusieurs agents IA.

## 2. Exigences et principes

| Domaine | Orientation | Statut |
|---|---|---|
| Langage | Rust, y compris l'interface native | Exigence exprimée ; interprétation native à confirmer |
| Design | Material Design de Google × Apple Liquid Glass | Exigence exprimée |
| Ergonomie | Inspiration Linear | Exigence exprimée |
| Git | Détection automatique des changements, commits, push, merge intuitifs | Exigence exprimée |
| Gestion de projet | Projets, issues automatiques, sprints, estimations, priorités, difficulté, boards et images | Exigence exprimée |
| MCP | Toutes les fonctionnalités métier exposées aux clients externes | Exigence non négociable |
| Architecture | Local-first, modulaire, multiplateforme | Proposition |
| IA | Contextuelle, indépendante du fournisseur | Proposition |
| Contrôle | Permissions granulaires, validation des opérations sensibles, audit | Proposition de sécurité |
| Performance | Démarrage rapide, consommation raisonnable, animations fluides | Objectif |
| Disponibilité | Fonctionnement avec ou sans interface graphique via service local | Proposition |

Le produit doit être utilisable hors ligne pour les opérations locales. L'accès aux services distants et aux modèles IA cloud nécessite une connexion. L'utilisateur garde le contrôle de ses données ; les fonctionnalités peuvent être activées ou désactivées selon les besoins. L'IA propose et explique, sans exécuter des actions sensibles sans autorisation.

## 3. Gestion Git intelligente

- Importer un repository existant, créer un projet/repository et associer plusieurs repositories à un projet.
- Surveiller les dossiers locaux indépendamment de l'éditeur de code : fichiers ajoutés, modifiés, supprimés, renommés ; changements staged et unstaged.
- Afficher la branche active, le remote, les commits locaux non poussés, les modifications distantes, les divergences et l'état de synchronisation.
- Présenter les diffs par fichier, hunk et ligne, les statistiques d'ajout/suppression, les fichiers binaires et les changements non suivis.
- Analyser la nature des changements avec l'IA et résumer leur objectif.
- Regrouper les changements en commits cohérents, proposer le staging partiel et générer des messages de commit pertinents.
- Permettre commit, push, pull, fetch, merge, rebase, création/changement/suppression de branche, stash et restauration de versions, avec explication des conséquences.
- Proposer les actions pertinentes selon la situation, détecter les risques de conflits et accompagner leur résolution. Ne pas promettre une prédiction parfaite des conflits.
- Créer des branches associées aux issues ; générer descriptions de pull requests, proposer des revues et suivre l'intégration.
- Expliquer les erreurs Git en langage naturel, avec actions de récupération.
- Historique Git visuel et lisible ; comparaison de branches et versions.
- Confirmations explicites pour les merges selon politique, suppressions, force-push, reset destructif, rebase d'historique partagé et opérations irréversibles. Prévisualiser les effets avant exécution.

### Exemple de notification

Projet : Panier Futé ; branche `feature/price-comparison` ; état : non synchronisé. 8 fichiers modifiés, +248 / −32 lignes. Analyse : implémentation du comparateur de prix et amélioration de la gestion des erreurs API.

Commits proposés :
- `feat: implement price comparison` — 5 fichiers, issue PF-024.
- `fix: improve API error handling` — 3 fichiers, issue PF-026.

Action : examiner les groupes de modifications, valider les commits, puis synchroniser si autorisé.

## 4. Gestion de projet agile

| Fonction | Description |
|---|---|
| Workspaces | Séparation des espaces personnels et professionnels |
| Projets | Gestion de plusieurs projets et repositories, nom, description, objectifs, image de couverture, statut |
| Issues | Création manuelle ou automatique, édition, attribution, labels, commentaires, pièces jointes |
| Epics | Regroupement des issues par fonctionnalité ou objectif |
| Backlog | Classement manuel ou intelligent des tâches |
| Priorités | Urgence, impact, dépendances, échéances |
| Difficulté | Complexité technique et incertitude, distinctes de la durée |
| Estimations | Durée prévue, fourchette, confiance, temps réel si renseigné |
| Sprints | Dates, capacité, objectifs, sélection de tâches, progression, clôture |
| Roadmap | Vision à long terme, jalons, fonctionnalités, références visuelles |
| Kanban | Backlog, À faire, En cours, En revue, Terminé ; colonnes configurables proposées |
| Liste | Tri, filtres, recherche, groupement, sélection multiple |
| Gantt / timeline | Calendrier, dépendances, chemin critique si calculable |
| Documentation | Notes, spécifications, décisions, conventions, architecture liée au code |
| Collaboration | Attribution, rôles, permissions, historique ; synchronisation en ligne ultérieure |
| Design | Maquettes, images, captures, références Figma, critères visuels |

Chaque issue peut contenir : identifiant stable, titre, description, statut, priorité, difficulté, estimation, temps réel facultatif, responsable humain ou agent, projet, epic, sprint, labels, échéance, critères d'acceptation, sous-tâches, dépendances, bloqueurs, pièces jointes, références visuelles, branche, commits, pull requests et historique d'activité.

L'IA transforme une description de besoin en plan de développement après analyse du repository : tâches ordonnées, critères d'acceptation, estimations argumentées, dépendances et propositions de sprint. Les estimations restent des hypothèses modifiables ; un changement de code ne prouve pas qu'une tâche est terminée.

### Exemple : Epic Système d'authentification

| Issue | Tâche | Durée illustrative | Statut |
|---|---|---:|---|
| AUTH-01 | Analyser l'architecture existante | 2 h | Terminé |
| AUTH-02 | Créer le modèle utilisateur | 3 h | Terminé |
| AUTH-03 | Développer les endpoints API | 5 h | À faire |
| AUTH-04 | Créer les interfaces de connexion | 6 h | À faire |
| AUTH-05 | Gérer les sessions et la sécurité | 4 h | À faire |
| AUTH-06 | Tests et validation | 4 h | À faire |

Total 24 h ; 2/6 issues terminées (33 % par nombre de tâches). Ne pas confondre progression en nombre d'issues et progression pondérée par effort.

## 5. Synchronisation bidirectionnelle code / projet

Flux : besoin → analyse et planification IA → issues, estimations et dépendances → développement et branches → tests, commits et pull requests → actualisation du board, de la roadmap et de la documentation → nouvelle planification si nécessaire.

- Si le développeur commence à coder sans issue, détecter les modifications et proposer de créer une issue rétroactivement.
- Si une issue existe, proposer l'association des modifications, branches et commits correspondants.
- Lier les pull requests aux issues et proposer des changements de statut après les événements Git pertinents.
- Mettre à jour la progression et les prévisions à partir des événements et validations réels.
- Distinguer une suggestion IA, une action demandée, une action exécutée et une action vérifiée.
- Permettre de corriger les associations incorrectes et d'annuler les changements métier lorsque possible.

## 6. Intelligence artificielle et fonctionnalités différenciantes

- **Mémoire intelligente du projet** : décisions, architecture, conventions, objectifs, historique ; contexte persistant et modifiable.
- **Cartographie de l'architecture** : relations entre fichiers, composants, API, bases de données ; analyse des impacts possibles d'une modification.
- **Planification adaptative** : recalcul des prévisions et proposition de réorganisation des sprints en cas de retard ou changement de périmètre.
- **Contrôle qualité pré-commit** : secrets exposés, erreurs potentielles, tests manquants, régressions et sécurité ; combiner outils déterministes et IA, ne pas garantir la détection exhaustive.
- **Historique des décisions** : expliquer pourquoi les changements ont été réalisés, avec références aux discussions, issues et commits.
- **Visual Regression Tracking** : captures avant/après, comparaison visuelle des interfaces, mise en évidence des écarts et validation.
- **Orchestration des agents IA** : attribution d'issues, suivi de sessions, modifications et validations, consommation de tokens/coûts lorsque le fournisseur les expose.
- **Estimation personnalisée** : apprendre des écarts entre durées estimées et observées, expliciter l'incertitude et éviter de transformer les estimations en surveillance des personnes.
- **Smart Inbox** : modifications locales, conflits, événements distants, recommandations, approbations requises.
- **Daily Briefing** : synthèse de l'état des projets, blocages et priorités.
- **Focus Mode** : contexte concentré sur la tâche actuelle, fichiers, branche, critères d'acceptation.
- **Command Palette** : recherche et actions globales, raccourci Ctrl/Cmd+K.
- **Project Health** : indicateurs de qualité, tests, maintenabilité et dette technique, provenance et limites explicites.
- **Dependency Graph** : graphe des dépendances entre issues, identification des blocages.
- **AI Review** : revue des changements et recommandations avant validation.
- **Time Machine** : historique visuel des versions et de l'évolution du projet.
- **Visual Roadmap** : jalons illustrés avec maquettes et captures.
- **AI Provider Manager** : choix de modèles locaux ou distants, configuration, budgets, gestion des clés et préférences de confidentialité.
- **Plugin System** : extensions et intégrations personnalisées, permissions isolées.
- **Workspaces** : séparation des projets personnels et professionnels.

## 7. Direction artistique et design system

Fusion de trois philosophies : Material Design 3 (et éventuellement Material 3 Expressive) pour la structure, les composants, la hiérarchie, les couleurs dynamiques, les états et les interactions ; Apple Liquid Glass pour la profondeur, les surfaces translucides, la réfraction optique et les animations physiques ; Linear pour la sobriété, la densité informationnelle et l'organisation des outils professionnels. Zed est une référence secondaire pour la rapidité et les panneaux de développement.

L'effet Liquid Glass ne doit pas être appliqué partout. Le réserver aux surfaces interactives superposées : barre de navigation, barre de commandes, menus contextuels, popovers, modales, notifications et éventuellement toolbar flottante. Préserver des surfaces relativement opaques pour le code, les tableaux, les descriptions, les listes et les cartes d'issues. Priorité à la lisibilité, au contraste, à la hiérarchie et à l'efficacité.

### Palettes proposées (valeurs exactes des échanges)

| Token | Dark — Graphite & Lavender | Light — Porcelain & Indigo |
|---|---|---|
| Canvas | `#101014` | `#F4F4F9` |
| Surface | `#1B1B23` | `#FFFFFF` |
| Primary | `#A99AF9` | `#6552BE` |
| Success | `#8AD8B5` | `#267D60` |
| Warning | `#F4BC84` | `#B47530` |

Couleurs illustratives utilisées dans les prototypes : violet `#6366F1`, violet secondaire `#A78BFA`, succès `#22A06B`, gris bleuté `#94A3B8`, accent MCP `#8B5CF6`. Ces couleurs ne sont pas des tokens définitifs ; vérifier les contrastes. Définir ultérieurement texte principal/secondaire, bordures, danger, focus, états sélectionnés, surfaces élevées, overlays et variantes de verre. Personnalisation des thèmes et couleurs dynamiques souhaitable.

### Composants à concevoir dans Figma

Boutons (primary, secondary, tertiary, icon, destructive), champs de texte et recherche, select, checkbox, radio, switch, sliders, tabs, segmented controls, badges de statut, chips/labels, tooltips, menus contextuels, popovers, modales, notifications, command palette, sidebar, toolbar, breadcrumbs, cartes projet, cartes issue, colonnes Kanban, tableaux, listes virtualisées, graphes de dépendances, timeline/Gantt, diff viewer, arbre de fichiers, graphe Git, cartes d'agents, panneaux de permissions, logs, états de synchronisation, progress bars, skeletons, empty states et error states.

Créer des variantes normal, hover, pressed, focus, selected, disabled, loading et error lorsque pertinentes ; thèmes clair/sombre, densité confortable/compacte, texte long, navigation clavier et focus visible. Réduction des animations, alternative opaque au verre, contraste testé (objectif WCAG AA pour l'UI pertinente). Les valeurs de rayon, typographie, spacing, ombres et paramètres de shader ne sont pas encore validées. Proposition de départ : grille 4/8 px, police sans-serif lisible et monospace pour le code, taille de texte adaptée à une application desktop dense. Ne pas reproduire littéralement les interfaces Apple ou Linear.

### Référence Liquid Glass

Site identifié lors de l'échange : https://liquidglass.onemorethink.dev/ (orthographe du domaine à noter). La bibliothèque a été décrite comme React/TypeScript, WebGL2, réfraction optique, moteur de rendu partagé, rendu arrêté lorsqu'inactif, fallback CSS, MIT, navigation clavier et accessibilité ; ces caractéristiques doivent être revérifiées dans la documentation avant adoption. Composants évoqués : boutons, tabs, cards, sliders, menus contextuels, champs de recherche, modales, notifications.

Elle sert de référence esthétique et éventuellement algorithmique, pas de dépendance directe pour une interface 100 % Rust. Tester un shader de réfraction GPU, flou, highlights, bordures, profondeur et animations sans sacrifier la lisibilité ni les performances. Figma pourra simuler le rendu par transparences/flous/overlays ; la réfraction dynamique native devra être validée par prototype technique.

## 8. Architecture de l'interface et écrans Figma

Navigation latérale permanente avec workspace, projets, inbox, roadmap, agents et paramètres. Navigation par projet : Overview, Board, Issues/List, Git, Roadmap, Sprints, Documentation, AI. Barre supérieure avec breadcrumbs, recherche/command palette, notifications et actions contextuelles. Panneau de détail d'issue et panneaux redimensionnables proposés. Concevoir les écrans en priorité pour desktop ; prévoir adaptation aux fenêtres étroites et écrans haute densité.

### Écrans à maquetter

1. Onboarding : créer/importer projet, choisir repository, connecter GitHub/GitLab, options IA/MCP ; autoriser uniquement les dossiers choisis.
2. Workspace / projets : cartes avec images, progression, branche et état Git, sprint actif, alertes ; vue liste alternative.
3. Overview projet : objectifs, couverture, progression, heures restantes, sprint, activité, blocages, recommandations.
4. Board Kanban : cartes avec identifiant, titre, priorité, difficulté, estimation, responsable, labels, image facultative et état Git ; drag-and-drop et alternatives clavier.
5. Issue detail : description, critères, sous-tâches, dépendances, images, branche, commits, historique, agent, commentaires.
6. Création de fonctionnalité / epic par IA : prompt, analyse du code, plan proposé, édition en lot, estimations et validation.
7. Backlog et liste d'issues : tris, filtres, sélection multiple et regroupements.
8. Sprints : capacité, objectifs, planning, tâches non planifiées, progression, clôture et report.
9. Roadmap et Gantt : jalons, timeline, dépendances, previews visuelles, prévisions et incertitude.
10. Git workspace : branche active, synchronisation, fichiers modifiés, staging, diff, regroupement des commits, historique, push/pull.
11. Git branches et pull requests : graphe, comparaison, revue, checks, merge preview, conflits et confirmation.
12. Smart Inbox : événements, recommandations, approbations et notifications, filtres et actions rapides.
13. Daily Briefing : résumé des projets, tâches prioritaires et risques.
14. Focus Mode : issue en cours, critères d'acceptation, fichiers et branche associés.
15. AI / Project Intelligence : suggestions d'issues, priorités, estimation, analyse, provenance, validation et rejet.
16. Project Health / architecture : métriques, graphe de fichiers/composants/API et dépendances.
17. Documentation et Decision History : documents, versions, liens avec issues/commits.
18. Visual Regression / Time Machine : comparateur de captures avant/après, historique et validation.
19. Agent Activity : sessions, actions, outils MCP appelés, résultats, erreurs, budgets si disponibles.
20. MCP & Agents : état serveur, transports, clients, configuration à copier, permissions granulaires et révocation.
21. Settings : thème, densité, couleurs, accessibilité, Git, confidentialité, stockage, fournisseurs IA et plugins.
22. Command palette : recherche globale des projets, issues, commandes et actions Git ; aperçu et confirmation des actions sensibles.

### Données d'exemple pour les maquettes

Nom de travail : Nexus ; workspace : Personal workspace ; projet : Panier Futé ; sprint 03 ; progression 25 % par nombre d'issues ; travail restant 29 h.

| ID | Titre | Statut | Priorité | Estimation |
|---|---|---|---|---:|
| PF-021 | Refonte de la navigation | Terminé | Haute | 4 h |
| PF-022 | Connexion à l'API | Terminé | Haute | 5 h |
| PF-023 | Système de filtres | En cours | Haute | 6 h |
| PF-024 | Comparateur de prix | En cours | Haute | 8 h |
| PF-025 | Favoris utilisateur | À faire | Moyenne | 4 h |
| PF-026 | Gestion des erreurs | À faire | Haute | 3 h |
| PF-027 | Mode sombre | Backlog | Basse | 3 h |
| PF-028 | Export des résultats | Backlog | Basse | 5 h |

Branche exemple `feature/PF-024`. Fichiers : `src/components/PriceComparison.vue` (M, +128), `src/services/prices.js` (M, +42), `src/tests/prices.test.js` (A, +64). Suggestion IA : créer un commit PF-024 après validation des tests ; traiter PF-026 avant PF-025 si la gestion des erreurs conditionne la fiabilité des favoris ; nouvelle issue de tests unitaires du service de comparaison de prix (2 h, difficulté faible). Roadmap illustrative quatre semaines : architecture, intégration API, comparateur, fonctionnalités, tests. Les différents exemples Git sont des scénarios distincts, pas une photographie unique du repository.

### Parcours prioritaires à prototyper

- Importer repository → modifications détectées → diff → commits suggérés → validation → push → issue actualisée.
- Décrire une feature → analyse → générer epic/issues → éditer priorités/dépendances → planifier sprint → créer branche.
- Ouvrir un projet → board → détail issue → maquettes/images → branche et PR → validation.
- Configurer un client MCP → attribuer permissions → agent crée des issues → UI mise à jour → consulter audit → approuver/refuser action sensible.
- Conflit Git → explication → résolution assistée → revue du diff → confirmation.

## 9. Architecture technique Rust native

Proposition privilégiée : Iced + wgpu, à valider avec un prototype de rendu avant engagement. Alternative Tauri + frontend React/TypeScript permettrait potentiellement l'utilisation directe de Liquid Glass UI mais ne répondrait pas à l'interprétation d'une interface entièrement Rust. L'ancienne proposition Vue/Tauri/Tailwind/Pinia est donc écartée pour cette orientation, sauf changement explicite de contrainte.

| Module | Candidats / rôle |
|---|---|
| UI | Iced, composants natifs personnalisés, Material/Liquid Glass |
| GPU | wgpu, shaders personnalisés WGSL |
| Core | Rust, logique métier, événements, permissions, commandes typées |
| Async | Tokio (proposition) |
| Git | git2 / gix / Git CLI ; choix ou combinaison à valider |
| File Watcher | notify ; debounce, exclusions, rescan, traitement en arrière-plan |
| Project Engine | Projets, issues, sprints, dépendances, planification |
| AI Engine | Adaptateurs LLM, modèles locaux Ollama ou API cloud |
| Storage | SQLite / SQLx, migrations, transactions |
| Integrations | GitHub / GitLab API ; extensions ultérieures |
| MCP | SDK Rust officiel rmcp, serveur stdio et Streamable HTTP |
| Collaboration | Synchronisation optionnelle ultérieure ; Supabase avait été évoqué, non retenu définitivement |

Séparer les modules en crates Rust ; proposition : `core`, `git`, `watcher`, `project`, `storage`, `ai`, `integrations`, `mcp`, `daemon`, `ui`, `design-system`, `cli`. Aucun composant UI ne doit posséder de logique métier inaccessible au MCP. Service local unique, source de vérité partagée, stockage transactionnel et bus d'événements ; UI et MCP consomment les mêmes services. Éviter les accès concurrents incohérents au repository et à la base.

Cibles : Windows, Linux (Wayland/X11 selon support), macOS. Tester rendu GPU, consommation mémoire, CPU au repos, reprise après veille, grands repositories, fichiers ignorés, événements massifs, compatibilité Git et animations. Le watcher doit regrouper les événements et exclure `.git`, builds, dépendances et secrets selon configuration, sans ignorer les changements Git pertinents (surveillance ciblée ou interrogation dédiée). Pas d'appel IA à chaque frappe ; analyses différées, incrémentales et à la demande.

### Bibliothèques graphiques évoquées, à vérifier

- https://docs.rs/crate/liquid-rust/latest — rendu GPU wgpu.
- https://github.com/maxbergmark/iced_glass — composants pour Iced.
- https://docs.rs/crate/rust-glass/latest — rendu Liquid Glass GPU.
- https://docs.rs/egui_glass/latest/egui_glass/ — composants egui.
- https://github.com/frixaco/liquid-glass-rs — expérimentations optiques.

Ces liens proviennent des propositions précédentes ; disponibilité, maintenance, licence, API, performances et maturité n'ont pas été revérifiées pour ce document. Ne pas les traiter comme dépendances validées. Choisir après test comparatif, y compris accessibilité et rendu des superpositions.

## 10. MCP-first : exigence architecturale centrale

Toute fonctionnalité métier accessible dans l'interface doit aussi être disponible via MCP, sous réserve de permissions. Les préférences purement visuelles peuvent également être exposées via paramètres lorsque cela a un sens ; aucune obligation de simuler les clics de l'interface. L'accès ne dépend ni d'un fournisseur IA ni d'une interface ouverte. Clients visés : Claude Code, Codex, Gemini CLI, autres clients MCP compatibles, outils terminal et assistants externes. La compatibilité réelle de chacun avec les transports et fonctions doit être testée ; un client distant comme ChatGPT ne peut pas nécessairement atteindre un serveur local sans passerelle/configuration adaptée.

SDK : https://github.com/modelcontextprotocol/rust-sdk (`rmcp`). Documentation protocole : https://modelcontextprotocol.io/ . Vérifier la version et les capacités au moment de l'implémentation.

Architecture : clients externes → serveur MCP → Rust Core ; UI native → même Rust Core ; Core → Git / watcher / project engine / storage / AI / integrations. Service local actif même lorsque l'UI est fermée ; adaptateur stdio ou Streamable HTTP selon clients. Pas d'ouverture réseau publique par défaut. Les transports ne doivent pas contourner les permissions.

### Catalogue MCP initial (noms proposés)

| Domaine | Outils |
|---|---|
| Workspace | `list_workspaces`, `create_workspace`, `update_workspace`, `delete_workspace` |
| Projets | `create_project`, `list_projects`, `get_project`, `update_project`, `archive_project`, `delete_project`, `attach_repository`, `detach_repository`, `get_project_context` |
| Issues | `create_issue`, `list_issues`, `get_issue`, `update_issue`, `assign_issue`, `move_issue`, `delete_issue`, `create_subtask`, `add_comment`, `bulk_update_issues` |
| Epics | `create_epic`, `list_epics`, `update_epic`, `delete_epic`, `generate_feature_plan` |
| Sprints | `create_sprint`, `list_sprints`, `get_sprint`, `update_sprint`, `plan_sprint`, `start_sprint`, `close_sprint` |
| Planification | `estimate_task`, `prioritize_backlog`, `get_roadmap`, `update_roadmap`, `get_capacity`, `replan_sprint` |
| Dépendances | `add_dependency`, `remove_dependency`, `get_dependencies`, `get_blockers` |
| Git | `git_status`, `git_diff`, `git_log`, `git_stage`, `git_unstage`, `git_commit`, `git_push`, `git_pull`, `git_fetch`, `git_stash`, `git_restore`, `git_rebase`, `git_reset`, `suggest_commits` |
| Branches | `list_branches`, `create_branch`, `switch_branch`, `merge_branch`, `delete_branch`, `compare_branches`, `resolve_conflict` |
| GitHub/GitLab | `create_pull_request`, `list_pull_requests`, `get_pull_request`, `review_pull_request`, `merge_pull_request`, `get_checks` |
| Documentation | `list_documents`, `read_document`, `create_document`, `update_document`, `delete_document`, `record_decision` |
| Design | `attach_image`, `list_attachments`, `remove_attachment`, `get_design_references`, `compare_screenshots` |
| Statistiques | `get_project_health`, `get_progress`, `get_architecture_graph`, `get_time_estimates` |
| Activité | `get_events`, `get_recent_changes`, `get_agent_activity`, `get_audit_log`, `get_inbox` |
| IA | `analyze_changes`, `review_changes`, `generate_daily_briefing`, `get_recommendations`, `accept_recommendation`, `reject_recommendation` |
| Agents | `list_agents`, `get_agent`, `assign_agent_task`, `get_agent_session`, `get_approval_requests`, `request_approval` |
| Paramètres | `get_settings`, `update_settings`, `list_integrations`, `list_ai_providers`, `get_plugin_status` |

Catalogue illustratif, non exhaustif : tenir une matrice de parité UI/MCP au fil du développement. Pour chaque commande métier, préciser schémas JSON typés, description, permissions, identifiants, préconditions, résultats, effets secondaires, erreurs et stratégie de retry/idempotence. Ajouter opérations de lecture/édition manquantes à mesure que le produit évolue. Les secrets ne doivent jamais être retournés en clair par MCP ; les changements de permissions doivent nécessiter une autorité dédiée, sans auto-élévation par un agent.

### Resources et prompts MCP

Proposition d'URI : `nexus://projects/{id}`, `nexus://projects/{id}/issues`, `nexus://projects/{id}/architecture`, `nexus://projects/{id}/conventions`, `nexus://projects/{id}/roadmap`, `nexus://projects/{id}/activity`, `nexus://repositories/{id}/status`, `nexus://issues/{id}`. Ressources et outils filtrés par permissions ; pagination, limites de contexte et métadonnées de provenance. Exposer des prompts réutilisables pour planifier une feature, effectuer une revue Git, préparer un sprint, résumer le projet. Événements et notifications MCP selon capacités négociées ; fallback par interrogation périodique pour clients ne les prenant pas en charge.

### Permissions, sécurité et concurrence

- Identité/session par client, scopes par workspace, projet et repository, permissions granulaires lecture/écriture/exécution, révocation.
- Configuration en lecture seule ou lecture/écriture, avec permissions séparées pour issues, sprints, branches, commits, push, merges et suppressions.
- Approbation humaine configurable pour actions sensibles ; vérification au niveau du Core, pas seulement dans l'UI.
- Prévisualisation/dry-run, journal horodaté acteur/action/cible/résultat, corrélation des événements, erreurs et historique consultable.
- Secrets dans coffre du système ou stockage sécurisé ; masquage des secrets dans logs, diffs et réponses IA ; consentement pour envoi de code vers un LLM distant.
- Restreindre les chemins aux repositories autorisés ; contrôler symlinks et traversées de chemin ; aucun shell arbitraire par défaut ; traiter texte du repository et sorties d'outils comme données non fiables.
- Verrous par repository pour opérations Git mutantes, transactions SQLite, contrôle de version optimiste sur issues, gestion des conflits d'écriture, opérations idempotentes quand possible.
- Si accès réseau distant optionnel : authentification forte, chiffrement et contrôle d'origine adaptés au transport ; pas de serveur exposé publiquement sans configuration explicite.

### Exemple de workflow agent

Instruction : « Analyse le projet actuel, identifie les fonctionnalités manquantes, crée les issues correspondantes, estime leur difficulté et organise les deux prochains sprints. Commence ensuite à développer la tâche la plus prioritaire. »

Séquence illustrative : 22:43:01 analyse (`get_project_context`) ; 22:43:08 création de 12 issues (`create_issue`) ; 22:43:14 estimation (`estimate_task`) ; 22:43:19 deux sprints (`plan_sprint`) ; 22:43:22 branche AUTH-01 (`create_branch`) ; 22:43:25 développement en cours. L'agent externe code via ses propres outils autorisés ; le MCP Nexus assure la coordination métier, sauf ajout explicite d'outils d'édition de code. L'UI reflète les événements au fur et à mesure.

### Écran MCP & Agents : exemple

Claude Code : lecture/écriture ; Codex : lecture/écriture ; Gemini CLI : lecture seule. Pour Claude Code, exemple d'autorisations : consulter projets, créer/modifier issues, gérer sprints, créer branches, créer commits, push ; merge et suppression de projet désactivés. Ce ne sont que des valeurs fictives, pas des permissions par défaut recommandées pour tous les agents.

## 11. MVP et planification indicative

Hypothèse : 14 semaines pour prototype individuel, non validée. La couverture MCP des fonctionnalités effectivement livrées doit être intégrée dès le départ, plutôt que reportée à la fin. Prioriser un flux Git + issues + MCP cohérent plutôt qu'un clone complet de Jira/GitKraken.

| Phase | Période | Livrables |
|---|---|---|
| Fondations Git et architecture MCP | Semaines 1–3 | Design system minimal, import repository, surveillance, diff, branches, commit/push, service local, premiers outils MCP |
| Gestion de projet | Semaines 4–6 | Issues, priorités, difficulté, estimations, Kanban, sprints et outils MCP correspondants |
| Intelligence artificielle | Semaines 7–9 | Analyse modifications, messages de commit, décomposition feature, planification, permissions et outils MCP |
| Synchronisation intelligente | Semaines 10–12 | Association code/issues, intégration GitHub, suivi progression, planification, audit agents |
| Validation UX et stabilisation | Semaines 13–14 | Tests utilisateurs, corrections, sécurité, performance, validation parité MCP/UI |

Avant ou pendant la phase initiale : proof of concept Iced/wgpu avec surfaces Liquid Glass, boutons, cartes, menus, thèmes et animations ; preuve de connexion MCP à au moins deux clients. Si le rendu natif ou le calendrier pose problème, réduire le périmètre fonctionnel du MVP plutôt que sacrifier la sécurité ou la parité MCP. Collaboration cloud, plugins extensibles, orchestration avancée, Time Machine et cartographie détaillée sont des candidats post-MVP.

## 12. Critères de validation et décisions ouvertes

Critères proposés : importer un repository et refléter une modification externe ; comprendre le diff et créer des commits après revue ; créer une feature et des issues ordonnées ; visualiser les sprints, images et dépendances ; faire une opération métier via MCP et voir l'UI se mettre à jour ; refuser une action non autorisée ; confirmer un merge sensible ; continuer hors ligne pour les fonctions locales ; tester le design clair/sombre et la navigation clavier ; mesurer performances au repos et sur gros projets.

Décisions à valider : nom commercial ; licence et modèle économique ; framework graphique natif ; shaders et dépendances Liquid Glass ; backend Git ; transports MCP et compatibilité effective des clients ; modèle de permissions ; politique de stockage et de synchronisation ; fournisseurs IA et traitement local/distant ; composants visuels définitifs et contrastes ; périmètre MVP et calendrier ; collaboration multi-utilisateur ; stratégie de tests et distribution multiplateforme.

Aucun repository, serveur, prototype natif ou fichier Figma n'a encore été implémenté par ce document. Les palettes, exemples, écrans et outils constituent un brief de conception, pas une spécification d'API finale ni une preuve de faisabilité. La prochaine étape est la création du design system et des maquettes desktop Figma, puis un prototype technique Rust/MCP.
