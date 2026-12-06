# Find a component by task

Choose a **Category** for the work you want to do, then a **Topic** to narrow the results. Choose a component type under **Component types** to filter by what you install. For example, **Testing & review → Test automation** includes a Playwright test-planning agent, a hook that runs tests after edits, and end-to-end testing skills. Pick **Hook** to see tools that run on a project event.

The counts below describe the catalog snapshot on December 6, 2026.

| Category | Entries | Topics |
| --- | ---: | --- |
| Agent tools & workflows | 247 | Agent orchestration, Context & memory, MCP development, Runtime configuration, Skills & extensions, Terminal appearance, Workflow automation |
| Business & marketing | 264 | Business operations, Finance & payments, Marketing & growth, People & careers, Product strategy, Sales & customer success |
| Data & AI | 294 | Data engineering & analytics, Databases, Language models, Machine learning, Prompts & evaluations, Retrieval & search, Web search & extraction |
| Design & media | 111 | Games & entertainment, Graphics & illustration, Interfaces & UX, Video & audio |
| Infrastructure & operations | 181 | Builds & releases, Cloud & containers, Monitoring & reliability, Sandboxes, Systems & networks |
| Productivity & collaboration | 372 | Documents & presentations, Everyday services, Messaging & meetings, Notes & knowledge, Projects & planning, Spreadsheets, Thinking & decisions, Workspace administration, Writing & editing |
| Research & science | 175 | Health & life sciences, Literature & evidence, Maps & geospatial, Scientific computing |
| Security & compliance | 189 | Governance & privacy, Identity & permissions, Security review |
| Software development | 516 | Architecture & maintenance, Backend & APIs, Browser automation, Developer tools, Frontend & web apps, Games & interactive worlds, Git & pull requests, Languages & frameworks, Mobile & desktop apps, Technical documentation |
| Testing & review | 174 | Accessibility, Code review & quality, Debugging, Performance & load testing, Test automation |

Choose **Software development → Browser automation** to control a browser through an MCP server. Choose **Agent tools & workflows → MCP development** to build an MCP integration. For Google Workspace tools, **Spreadsheets** finds commands to read and update Sheets, while **Messaging & meetings** finds calendar and Gmail commands.

## How entries get their labels

The bundled index assigns one primary topic to each entry. The December 6 snapshot covers all 2,523 components across 11 types, eight pinned sources, and 136 original source categories. For example, the upstream `development` collection alone has 250 entries spanning Rust, databases, code review, Git, and other work.

The generator uses the component name, package or file name, upstream category, kind, and short description. It normalizes Unicode text and matches complete words and phrases. A longer name phrase wins, so `performance monitoring` identifies monitoring before the single word `performance`. Identical-length matches follow a fixed topic order. A focused source collection can supply context for generic names such as sandbox `README` files or status-line settings. Broad collections such as `scientific` and `development` also use the opening 48 words of the brief. If those signals are inconclusive, the generator uses the collection default, or **Developer tools** for an unfamiliar collection.

The classifier runs during index generation with the Python standard library. The desktop app reads these labels offline. Catalog refreshes use the same rules, and the original source category and file manifests stay available for installation.

## How the labels were checked

A 50-entry calibration sample covered four entries per kind plus the six single-component sources. Review covered misleading collection labels, names shared by different kinds, package manifests with generic filenames, and components with several plausible uses. Examples now covered in automated tests include the three `webapp-testing` copies, scientific reference databases, and A/B marketing experiments.

A second check selected three entries per kind, ordered by the SHA-256 digest of `audit-v1:` followed by the entry ID. The reviewer chose a topic from the metadata before seeing the assignment. On the first pass, 31 of 33 topics agreed. This exposed a CMS developer classified under marketing, which led to adding a content-management-system cue. The trade-data connector Sicex remains in **Web search & extraction** because it retrieves customs records. Its analysis features also fit **Data engineering & analytics**. These spot checks cover ambiguities across kinds. There is no independently labeled reference set for a catalog-wide accuracy score.

The vocabulary and collection rules live in [the classifier](../scripts/catalog_topics.py), with [regression examples](../scripts/test_catalog_topics.py). Run `python3 -B -m unittest discover -s scripts` to check them. Run `python3 scripts/refresh_catalog.py --check` to reproduce the pinned index, adding `--cache-dir PATH` if the archives are already available.
