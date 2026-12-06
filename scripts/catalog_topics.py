"""Assign offline discovery facets from catalog metadata. See docs/catalog-categories.md."""

from pathlib import PurePosixPath
import re
import unicodedata


# Longest phrase wins in names. Equally long matches use this order (task before technology).
VOCABULARY = {
    'Security & compliance': {
        'Identity & permissions': (
            'identity|permissions|authentication|authorization|access control|access management|oauth|'
            'sso|clerk auth|credentials|api key|role selector|read only mode|deny sensitive files|auth|'
            'guard file permissions|cloudidentity|modelarmor|admin capability lockdown|'
            'read only guard|file protection|permission layer|permission policy'
        ),
        'Governance & privacy': (
            'compliance|privacy|governance|legal|regulatory|gdpr|isms|iso27001|qms|capa|fedramp|'
            'policy ceiling|fda consultant|medical device regulation|mdr|audit external sharing|'
            'quality management|audit trail|risk management|regulatory affairs|legal compliance'
        ),
        'Security review': (
            'security|security audit|security review|supply chain audit|secops|hardening|secret scanning|'
            'secrets scanner|vulnerability|threat modeling|secure coding|sensitive data|guardlink|'
            'scanning packages|security alerts|secret detection|'
            'checks npm packages|vulnerabilities|security vulnerabilities'
        ),
    },
    'Testing & review': {
        'Accessibility': (
            'accessibility|a11y|wcag|section 508'
        ),
        'Performance & load testing': (
            'performance|load testing|load tester|benchmark|benchmarker|web vitals|profiling|profiler|'
            'latency|perf budget|bundle size'
        ),
        'Code review & quality': (
            'code review|review code|reviewer|deslop|lint|linting|formatter|formatting|format javascript|'
            'format python|code quality|code audit|code check|clean code|code size|technical debt|'
            'code standards|coding standards|architect review|architecture review|fix lint|'
            'review comments|adversarial review|review loop|code validation|code verification|'
            'code cleanup budget'
        ),
        'Debugging': (
            'debug|debugger|debugging|debug error|find bugs|bug fixer|bug trap|troubleshoot|'
            'troubleshooting|error detective|error resolver|bisect|root cause analysis|production error|'
            'error coordinator|bug report|bug reports'
        ),
        'Test automation': (
            'test|tests|tester|testing|tdd|qa|e2e|regression|playwright|flaky|coverage|'
            'testsprite|testingbot|quality assurance|integration tests|validation suite|'
            'webapp testing|end to end testing|end to end tests'
        ),
    },
    'Infrastructure & operations': {
        'Monitoring & reliability': (
            'observability|monitoring|monitor|tracing|telemetry|sre|reliability|incident|pagerduty|'
            'rootly|metrics|grafana|datadog|prometheus|dynatrace|sentry|logfire|alerting|appinsights|'
            'post mortem|'
            'performance monitoring|performance monitor|command logger|change tracker|change logger|log every file'
        ),
        'Builds & releases': (
            'ci|cicd|ci cd|github actions|gitops|circleci|build pipeline|build engineer|build on change|'
            'release engineer|release manager|deployment|deploy|deploys|continuous integration|'
            'continuous delivery|jfrog|build loop|release automation|automated releases'
        ),
        'Cloud & containers': (
            'cloud|devops|infrastructure|kubernetes|gke|docker|containers|serverless|helm|terraform|'
            'terragrunt|iac|bicep|pulumi|gcp|aws|azure|cloudflare|cloud run|railway|cloud architecture|'
            'platform engineer|netlify'
        ),
        'Systems & networks': (
            'network|networking|windows infrastructure|windows server|systems administrator|'
            'system administrator|fleet|service management|server management|it operations|it service|'
            'linux administration|m365 admin'
        ),
        'Sandboxes': (
            'sandbox runner|development sandbox'
        ),
    },
    'Agent tools & workflows': {
        'MCP development': (
            'mcp development|mcp developer|mcp builder|mcp integration|mcp server architect|mcp expert|'
            'mcp protocol|mcp registry|model context protocol server development|fastmcp|mcp timeouts'
        ),
        'Skills & extensions': (
            'skill creation|skill creator|skill development|skill developer|skill installer|skill judge|'
            'skill share|writing skills|agent installer|agent development|agent expert|'
            'command development|command creator|plugin forge|plugin structure|plugin settings|'
            'hook development|template skill|claude code components|skill suggestion|agent foundry|'
            'agentic project scaffold|using superpowers|aitmpl|agent tool builder|agent authoring|'
            'agent skills|choose skills|reusable skills'
        ),
        'Agent orchestration': (
            'multi agent|agentic workflow|agent orchestration|agents orchestrator|workflow orchestrator|'
            'subagent|subagents|parallel agents|agent organizer|agent management|agent manager|'
            'agent framework|agents architect|autonomous agents|agent fleet|crewai|autogpt|langgraph|'
            'langchain|llamaindex|task decomposition|task distributor|agent teams|agent messaging|'
            'workspace orchestration|task execution engine|autonomous agent|computer use agents|'
            'task delegation'
        ),
        'Context & memory': (
            'context window|context manager|context management|context architecture|context prime|'
            'session history|session learning|sessions|session context|session chats|session handoff|'
            'session time|conversation memory|agent memory|memory management|memory discipline|'
            'memory integration|context compaction|handoff|strategic compact|swarmvault|'
            'memory spring cleaning|context7|claude code sessions|session resume|ccx handoff|'
            'memory search|conversation history'
        ),
        'Terminal appearance': (
            'statusline|status bar|spinner|terminal appearance|terminal theme'
        ),
        'Runtime configuration': (
            'claude code settings|runtime settings|model selection|model router|'
            'claude code configuration|claude code guide|choose model|subagent tuner|claude code setup|'
            'development environment|codex cli|claude code runtime|coding agent|tool calls|beast mode|'
            'coding assistant'
        ),
        'Workflow automation': (
            'workflow automation|process automation|automate workflows|automation workflow|n8n|zapier|'
            'inngest|trigger dev|automation setup|human approval|workflow optimizer|task execution|'
            'workflow engine'
        ),
    },
    'Productivity & collaboration': {
        'Spreadsheets': (
            'spreadsheet|spreadsheets|xlsx|excel|sheets|sheet|sheet tabs|csv'
        ),
        'Writing & editing': (
            'writing assistant|writing clearly|humanizer|humanpen|avoid ai writing|doc coauthoring|'
            'coauthoring|plain language|writing rules|grant writer|writing editor|proofreading|'
            'language translator|copyeditor'
        ),
        'Thinking & decisions': (
            'critical thinking|critical reasoning|thinking method|think tank|ultra think|brainstorming|'
            'five whys|pre mortem|tradeoff analysis|decision quality|strategy critique|'
            'reasoning framework|structured thinking|personal growth|mentor'
        ),
        'Documents & presentations': (
            'docx|pdf|pdfs|pptx|slides|presentation|presentations|word document|document processing|ocr|'
            'document generator|document compiler|gws docs|marp slide|create doc|doc template|'
            'pdftomarkdown|presentation slides|document creation|share doc|markitdown|document structure'
        ),
        'Messaging & meetings': (
            'mail|email|emails|gmail|messaging|meetings|meeting|calendar|agenda|event coordinator|'
            'focus time|free time|recurring event|schedule|meet space|gws meet|chat|slack|discord|'
            'telegram|notifications|notification|communication|communications|internal comms|'
            'team announcement|weekly digest|vacation responder|twilio|notify|invite to event|'
            'meet participants|events from sheet'
        ),
        'Notes & knowledge': (
            'notion|obsidian|knowledge base|knowledge capture|knowledge management|knowledge synthesizer|'
            'note taking|notebooklm|gws keep|markdown vault|team knowledge|knowledge graph|zettelkasten|'
            'versioned knowledge'
        ),
        'Projects & planning': (
            'project management|project manager|project plan|project planning|project shepherd|'
            'task management|task list|planner|planning|implementation plan|development plan|jira|linear|'
            'trello|sprint|standup|milestone|issue triage|project tracking|retrospective|taskade|'
            'deadlines|project board|estimate assistant|gws tasks|overdue tasks|create plan|'
            'writing plans|executing plans|execute plan|refine issue|refine issues|scrum|epic|workload|'
            'project work|refine goal|goal refiner|monday|meeting prep|task tracker|'
            'system plan|completion contract|acceptance criteria'
        ),
        'Workspace administration': (
            'workspace administration|google workspace|gws admin|shared drive|gws drive|drive folder|'
            'file organizer|folder|file ownership|workspace admin|external sharing|gws groupssettings|'
            'gws licensing|gws reseller|batch rename files|find large files|workspace management|'
            'file backup|backup before edit|file management|storage cleaner|file organization|'
            'box mcp|file sharing|files and folders'
        ),
        'Everyday services': (
            'travel|destination|trip planning|shopping|grocery|restaurant|food delivery|sports|tennis|'
            'football|care companion|recommerce|hospitality|hotel|household|daily life|study abroad'
        ),
    },
    'Business & marketing': {
        'People & careers': (
            'career|resume|cv|recruitment|recruiter|hiring|job search|job application|interview prep|hr|'
            'human resources|onboarding employees|staffing'
        ),
        'Finance & payments': (
            'finance|financial|fintech|billing|payment|payments|banking|tax|invoice|bookkeeping|'
            'bookkeeper|accounts payable|trading|investment|loan|quant analyst|stripe|plaid|finops|'
            'expense tracker|budgeting|'
            'legal billing|invoices|invoicing'
        ),
        'Sales & customer success': (
            'sales|salesforce|presales|customer success|customer service|customer support|'
            'support responder|account strategist|deal strategist|lead gen|lead generation|outreach|crm|'
            'hubspot|sales pipeline|customer returns'
        ),
        'Marketing & growth': (
            'marketing|content marketer|brand|branding|seo|aeo|ads|advertising|cro|copywriting|'
            'copy editing|paid media|social media|e commerce|app store optimization|product launch|'
            'social content|conversion rate|customer acquisition|growth marketing|search console|'
            'campaigns|competitive intelligence|market research|publisher|copywriter|linkedin|'
            'competitive analyst|competitor|market positioning|trend analyst|content creator|'
            'geo fundamentals|brand strategy|'
            'email marketing|market localization|go to market|ab test|a b test|split testing|conversion optimization'
        ),
        'Product strategy': (
            'product manager|product management|product owner|product strategy|product strategist|prd|'
            'jtbd|product requirements|feature prioritization|pricing|product decision|product feedback|'
            'ai product|product design|product development'
        ),
        'Business operations': (
            'business|operations manager|supply chain|management consultant|operations report|'
            'organizational|inventory management|safety stock|esg|business strategy|procurement|'
            'executive assistant|chief of staff|workflow transformation|organizational development|'
            'management consulting|business management'
        ),
    },
    'Design & media': {
        'Interfaces & UX': (
            'ui design|ui designer|user interface|ux|ui ux|user experience|design system|figma|figmamcp|'
            'wireframe|mockup|interface design|usability|web design|frontend design|mobile design|'
            'stitch design|screenshot analyzer|product screenshot|user centered design|prototype design'
        ),
        'Video & audio': (
            'video|audio|podcast|ffmpeg|speech|transcribe|transcription|film|music|elevenlabs|remotion|'
            'sora|motion canvas|streaming video|kling ai'
        ),
        'Graphics & illustration': (
            'image|imagegen|illustration|artwork|graphic|graphics|visuals|diagram|diagrams|diagrammer|'
            'mermaid|d3js|excalidraw|canvas design|3d modeling|blender|visual storytelling|gif|meme|'
            'imagesorcery|graphic design|illustrations|visual storyteller'
        ),
        'Games & entertainment': (
            'arcade|terminal game|playable game|mini game'
        ),
    },
    'Research & science': {
        'Maps & geospatial': (
            'geospatial|geography|geographer|gis|mapping|cartography|geopandas|spatial data|'
            'satellite imagery|geographic information|geographic data'
        ),
        'Health & life sciences': (
            'clinical|healthcare|biomedical|biological|biology|protein|proteins|genomics|genomic|genes|'
            'gene expression|molecular|molecules|patient|medical|pharmacology|biochemistry|chemistry|'
            'single cell|cell biology|drug discovery|metabolomics|neuroscience|laboratory|rna|dna|'
            'biotechnology|bioinformatics|gene|genetic|chemical|chemicals|biomolecules|cells|'
            'electrophysiology|experimental protocols|bioimaging|physiological|biopharma|oncology|'
            'microscopy|lab automation|scientific laboratory|laboratories|clinical trials|'
            'treatment plans|biochemical|enzyme|enzymes|disease|drugs|compounds|histopathology|pathology|'
            'dicom|flow cytometry|electronic lab notebook|phylogenetic|mass spectrometry'
        ),
        'Literature & evidence': (
            'research|researcher|literature|scholarly|academic|citations|citation management|peer review|'
            'fact checker|research synthesis|evidence synthesis|scientific writing|scientific paper|'
            'openalex|pubmed|arxiv|hypothesis|scholar|literature review|paper writing|fact checking|'
            'peer reviewed|scientific critical thinking|hypothesis generation|review papers|'
            'biomedical literature|patent database|research papers'
        ),
        'Scientific computing': (
            'scientific computing|scientific visualization|scientific simulations|numerical simulation|'
            'quantum|physics|astronomy|materials science|sympy|fluid dynamics|simulation|simulator|'
            'monte carlo|system dynamics|statistical analysis|scientific brainstorming|scientific python|'
            'mathematics|bayesian|statistical models|graph theory|survival analysis|networkx|'
            'civil engineer|structural engineering|structural engineer'
        ),
    },
    'Data & AI': {
        'Prompts & evaluations': (
            'prompt engineering|prompt engineer|prompt builder|prompt evaluation|prompt regression|'
            'model evaluator|llm evaluation|agent evaluation|evaluation harness|prompt library|'
            'prompt caching|model evaluation|model qa|language model evaluation|safety alignment|'
            'nemo evaluator|eval genius'
        ),
        'Retrieval & search': (
            'rag|retrieval augmented|vector search|semantic search|embeddings|search relevance|'
            'search engine|information retrieval|elasticsearch|algolia|graph engineering|search api|'
            'vector database|hybrid search'
        ),
        'Web search & extraction': (
            'web search|web scraping|web data|web fetch|web reader|scrape|scraper|scraping|crawl|'
            'crawling|apify|firecrawl|brightdata|bright data|websearch|webfetch|scrapingbee|searchapi|'
            'searxng|tavily|web research|search the web|web to markdown|web extraction|web indexing|'
            'link extraction'
        ),
        'Databases': (
            'database|databases|sql|postgres|postgresql|sqlite|nosql|mongodb|redis|supabase|pocketbase|'
            'prisma|alloydb|gaussdb|drizzle orm|neo4j|schema migration|dba|neon|firebase|clickhouse|'
            'bytebase|cloud sql|database management|database development'
        ),
        'Data engineering & analytics': (
            'data analysis|data analyst|data engineer|data engineering|data processing|data scientist|'
            'data science|data visualization|data warehouse|analytics|etl|power bi|bigquery|jupyter|'
            'statistics|statistician|pandas|polars|matplotlib|seaborn|plotly|dask|data modeling|'
            'data pipelines|data consolidation|data extraction|data remediation|visualization|'
            'product analytics|business intelligence|quantitative analysis'
        ),
        'Language models': (
            'llm|language model|language models|model architecture|fine tuning|post training|llmops|'
            'inference serving|distributed training|mechanistic interpretability|tokenization|'
            'knowledge distillation|multimodal|transformers|claude api|gemini api|nlp|generative ai|'
            'voice ai|text generation|speech models'
        ),
        'Machine learning': (
            'machine learning|deep learning|ml|mlops|model training|neural network|computer vision|'
            'pytorch|reinforcement learning|scikit learn|ai engineer|ai engineering|huggingface|'
            'graph neural|graph neural networks|machine intelligence|ml models'
        ),
    },
    'Software development': {
        'Technical documentation': (
            'documentation|technical writer|technical writing|changelog|release notes|readme|docs|'
            'documenter|troubleshooting guide|architecture decision records|adr generator|api reference|'
            'docusaurus|mintlify|docs search|spec writer|specification|product specification|'
            'system documentation|code tour|'
            'technical content|api documentation|database documentation'
        ),
        'Git & pull requests': (
            'git|github|worktree|worktrees|pull request|pull requests|pr|commit|commits|branch cleanup|'
            'branch name|development branch|address comments|dependabot|bitbucket|version control|'
            'clean branches|merged branches|unmerged work|address github comments'
        ),
        'Games & interactive worlds': (
            'game|gameplay|game development|godot|unity|unreal|roblox|game design|multiplayer|gmod'
        ),
        'Mobile & desktop apps': (
            'mobile|android|ios|macos|desktop app|electron|flutter|react native|dotnet maui|avalonia|'
            'visionos|spatial computing|xr|smart glasses|embedded|firmware|iot|winforms|wearables|'
            'ios simulator|mobile application|wechat mini program'
        ),
        'Frontend & web apps': (
            'frontend|front end|react|angular|vue|svelte|sveltekit|nextjs|next js|javascript ui|web app|'
            'web apps|webapp|website|css|html|tailwind|shopify|wordpress|drupal|browser extension|astro|'
            'shadcn|zustand|web artifacts|web components|webassembly|mui|material ui|webflow|'
            'web applications|shopping cart|fullstack|full stack|i18n|localization|internationalization|'
            'figma to html|design to code|cms|content management system|content management systems'
        ),
        'Backend & APIs': (
            'api|apis|backend|back end|graphql|rest api|openapi|fastapi|flask|django|rails|laravel|'
            'websocket|microservice|microservices|nodejs|node api|nestjs|spring boot|webhook|blockchain|'
            'smart contract|server side|rate limiting|postman|event sourcing|middleware|api client'
        ),
        'Languages & frameworks': (
            'python|typescript|javascript|rust|golang|ruby|java|kotlin|scala|swift|cpp|c pro|csharp|'
            'c sharp|dotnet|elixir|haskell|php|powershell|bash|shell scripting|clojure|solidity|abap|'
            'programming language|nuget|dot net|rust language'
        ),
        'Architecture & maintenance': (
            'architecture|architectural|refactor|refactoring|modernization|modernizer|codebase|'
            'code simplifier|software engineer|software engineering|software design|domain driven design|'
            'monorepo|dependency|dependencies|code cleanup|software architect|system design|repo cleanup|'
            'managing dependencies|npm to pnpm|software design patterns|upgrade packages|'
            'maintainer loop'
        ),
        'Developer tools': (
            'developer tools|development tools|developer tooling|command line|cli developer|'
            'package manager|developer experience|debug adapter|code editor|tooling engineer|'
            'development utilities|code exploration|rapid prototyping|developer productivity|'
            'coding tools|debug adapter protocol|'
            'dx engineer|language server protocol|lsp|code intelligence'
        ),
        'Browser automation': (
            'browser automation|browserbase|browsermcp|browser use|browseract|automate browser|'
            'browser control|automated browser|browser testing environment'
        ),
    },
}


def words(text):
    return re.findall(r'[^\W_]+', unicodedata.normalize('NFKC', text).casefold())


def collection_map(groups):
    return {' '.join(words(label)): topic for topic, labels in groups.items() for label in labels.split('|')}


# A few coherent collections describe the purpose more precisely than the component name.
COLLECTION_TOPICS = collection_map({
    'Terminal appearance': 'statusline|appearance|ui',
    'Games & entertainment': 'games',
    'Games & interactive worlds': 'game-development',
    'Maps & geospatial': 'gis|geospatial',
    'Everyday services': 'travel|doordash|sports',
    'People & careers': 'career',
    'Sales & customer success': 'sales',
    'Marketing & growth': 'paid media|curviate',
    'Identity & permissions': 'permissions|authentication',
    'Video & audio': 'ffmpeg-clip-team|podcast-creator-team|audio|video',
    'Notes & knowledge': 'obsidian-ops-team',
    'Documents & presentations': 'ocr-extraction-team',
    'Projects & planning': 'sync',
    'Browser automation': 'browser_automation',
    'Runtime configuration': 'model|partnerships',
})

# For these narrower labels, an explicit action in the name can still refine the answer.
UPSTREAM_TOPICS = collection_map({
    'Test automation': 'testing|test planning',
    'Performance & load testing': 'performance|performance-testing',
    'Accessibility': 'accessibility',
    'Code review & quality': 'quality-gates',
    'Cloud & containers': 'railway|cloudflare|azure|docker|devops-infrastructure',
    'Builds & releases': 'deployment',
    'Monitoring & reliability': 'monitoring|observability|telemetry|sentry',
    'Security review': 'analysis',
    'Prompts & evaluations': 'llm evaluations',
    'Databases': 'database|pocketbase',
    'Language models': 'ai-research',
    'Data engineering & analytics': 'analytics',
    'Web search & extraction': 'web|web-data',
    'Scientific computing': 'simulation',
    'Literature & evidence': 'deep-research-team|deepresearch|academic|research',
    'Maps & geospatial': 'agriculture',
    'Health & life sciences': 'healthcare',
    'Interfaces & UX': 'design|ui-analysis',
    'Video & audio': 'media',
    'Marketing & growth': 'marketing',
    'Finance & payments': 'finance|open-banking-io',
    'Product strategy': 'product',
    'Business operations': 'operations',
    'Projects & planning': 'project-management|team',
    'Messaging & meetings': 'enterprise-communication',
    'Documents & presentations': 'document-processing',
    'Runtime configuration': 'environment|enterprise|global|cleanup|hooks',
    'Workflow automation': 'workflow-automation|pre-tool|post-tool|evaluation',
    'Agent orchestration': 'orchestration|ai-maestro',
    'MCP development': 'mcp|mcp-dev-team',
    'Technical documentation': 'documentation',
    'Git & pull requests': 'git|git-workflow',
    'Mobile & desktop apps': 'spatial computing',
    'Frontend & web apps': 'svelte|web-development|frontend development|web-tools|deepgraph|nextjs-vercel',
    'Backend & APIs': 'api-graphql|realtime|blockchain-web3',
    'Languages & frameworks': 'programming-languages|languages|frameworks|rust|sap',
    'Architecture & maintenance': 'modernization',
})

# These labels span multiple subjects. Try the brief description before using their default.
BROAD_DEFAULTS = collection_map({
    'Developer tools': 'development|development-team|development-tools|engineering|devtools|utilities|general|setup|integration|integrations|expert-advisors',
    'Projects & planning': 'productivity|soft-eng-skills',
    'Business operations': 'specialized|support',
    'Marketing & growth': 'business-marketing',
    'Machine learning': 'data-ai|ai-specialists',
    'Graphics & illustration': 'creative-design',
    'Workspace administration': 'google-workspace',
    'Workflow automation': 'automation',
    'Security review': 'security',
    'Scientific computing': 'scientific',
    'Runtime configuration': 'api|filesystem',
})

TOPIC_CATEGORY = {topic: category for category, topics in VOCABULARY.items() for topic in topics}
PHRASES = {tuple(words(phrase)): topic for topics in VOCABULARY.values()
           for topic, phrases in topics.items() for phrase in phrases.split('|')}
TOPIC_ORDER = {topic: position for position, topic in enumerate(TOPIC_CATEGORY)}
# A name such as PostgreSQL documentation states the task after the technology.
TOPIC_ORDER['Technical documentation'] = -1
MAX_PHRASE = max(map(len, PHRASES))
# In a brief these words commonly describe the medium, incidental tools, or an upstream README.
GENERIC_DESCRIPTION_WORDS = set('api apis cli docs documentation git github ui network review test tests '
                                'testing research researcher development architecture cloud developer '
                                'model workflow email chat data code medical file image project resume folder database '
                                'databases mentor coverage'.split())


def match_topic(tokens, *, description=False, categories=None):
    best = None
    for start in range(len(tokens)):
        for length in range(1, min(MAX_PHRASE, len(tokens) - start) + 1):
            phrase = tuple(tokens[start:start + length])
            topic = PHRASES.get(phrase)
            if not topic or (categories and TOPIC_CATEGORY[topic] not in categories):
                continue
            if description and ((length == 1 and phrase[0] in GENERIC_DESCRIPTION_WORDS) or phrase == ('api', 'key')):
                continue
            # The first specific phrase in a brief usually states the job. Names privilege specific tasks.
            rank = (start, -length, TOPIC_ORDER[topic]) if description else (-length, TOPIC_ORDER[topic], start)
            if best is None or rank < best[0]:
                best = rank, topic
    return best[1] if best else None


def classify(entry):
    label = ' '.join(words(entry['category']))
    kind = entry['kind']
    if kind == 'sandbox':
        return TOPIC_CATEGORY['Sandboxes'], 'Sandboxes'
    if label in COLLECTION_TOPICS:
        topic = COLLECTION_TOPICS[label]
        return TOPIC_CATEGORY[topic], topic

    scope = None
    default = UPSTREAM_TOPICS.get(label)
    if label == 'security':
        scope = {'Security & compliance'}
    elif label == 'scientific':
        scope = {'Research & science', 'Data & AI', 'Productivity & collaboration', 'Design & media'}
    elif label == 'google workspace':
        scope = {'Productivity & collaboration', 'Security & compliance', 'Business & marketing'}
    if kind == 'setting' and label == 'api':
        default = 'Runtime configuration'

    path = PurePosixPath(entry['id'].partition(':')[2])
    if path.name in {'SKILL.md', 'source.json'}:
        path = path.parent
    elif path.name == 'plugin.json' and path.parent.name == '.claude-plugin':
        path = path.parent.parent
    name, path_name = words(entry['name']), words(path.stem)
    # This upstream collection also ships ordinary webapp testing and TDD components.
    if label == 'security' and name in (['webapp', 'testing'], ['tdd', 'refactor']):
        scope = None
    topic = match_topic(name, categories=scope)
    if not topic and path_name != name:
        topic = match_topic(path_name, categories=scope)

    # Reference databases in the scientific collection describe their subject in the brief.
    if label == 'scientific':
        scope = {'Research & science', 'Data & AI'}
        if topic == 'Databases':
            scope, topic = {'Research & science'}, None
    topic = topic or default
    if not topic:
        topic = match_topic(words(entry['description'])[:48], description=True, categories=scope)
    topic = topic or BROAD_DEFAULTS.get(label, 'Developer tools')
    return TOPIC_CATEGORY[topic], topic
