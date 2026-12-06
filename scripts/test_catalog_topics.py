import unittest

from catalog_topics import (BROAD_DEFAULTS, COLLECTION_TOPICS, TOPIC_CATEGORY, UPSTREAM_TOPICS,
                            VOCABULARY, classify, words)


def entry(kind, label, name, description='', path='unlabeled.md'):
    return {'id': 'example:' + path, 'kind': kind, 'category': label, 'name': name, 'description': description}


class CatalogTopicTests(unittest.TestCase):
    def test_examples_from_every_component_kind(self):
        cases = [
            ('agent', 'test planning', 'playwright-test-planner', 'Testing & review', 'Test automation'),
            ('command', 'google-workspace', 'gws-sheets', 'Productivity & collaboration', 'Spreadsheets'),
            ('hook', 'post-tool', 'run-tests-after-changes', 'Testing & review', 'Test automation'),
            ('loop', 'operations', 'nightly-changelog-loop', 'Software development', 'Technical documentation'),
            ('mcp', 'browser_automation', 'playwright-mcp', 'Software development', 'Browser automation'),
            ('mod', 'games', '2048', 'Design & media', 'Games & entertainment'),
            ('plugin', 'documentation', 'pdftomarkdown', 'Productivity & collaboration', 'Documents & presentations'),
            ('sandbox', 'docker', 'README', 'Infrastructure & operations', 'Sandboxes'),
            ('setting', 'statusline', 'git-flow-status', 'Agent tools & workflows', 'Terminal appearance'),
            ('skill', 'development', 'neon-postgres', 'Data & AI', 'Databases'),
            ('template', 'frameworks', 'react-app', 'Software development', 'Frontend & web apps'),
        ]
        for kind, label, name, category, topic in cases:
            with self.subTest(name=name):
                self.assertEqual(classify(entry(kind, label, name)), (category, topic))

    def test_work_beats_a_technology_or_broad_collection_label(self):
        cases = [
            ('performance', 'add-performance-monitoring', 'Monitoring & reliability'),
            ('business-marketing', 'ab-test-setup', 'Marketing & growth'),
            ('business-marketing', 'sequenzy-email-marketing', 'Marketing & growth'),
            ('ai-research', 'rag-qdrant', 'Retrieval & search'),
            ('security', 'webapp-testing', 'Test automation'),
            ('testing', 'webapp-testing', 'Test automation'),
            ('development', 'webapp-testing', 'Test automation'),
            ('security', 'api-security-testing', 'Security review'),
            ('scientific', 'pdf', 'Documents & presentations'),
            ('scientific', 'pubmed-database', 'Literature & evidence'),
            ('development', 'my-typescript-mcp-expert', 'MCP development'),
        ]
        for label, name, expected in cases:
            with self.subTest(name=name):
                self.assertEqual(classify(entry('skill', label, name))[1], expected)

    def test_package_path_and_description_can_resolve_an_opaque_title(self):
        for path in ('skills/rust-best-practices/SKILL.md', 'skills/rust-best-practices/source.json',
                     'mods/rust-best-practices/.claude-plugin/plugin.json'):
            self.assertEqual(classify(entry('skill', 'General', 'A helper', path=path))[1], 'Languages & frameworks')
        self.assertEqual(classify(entry('command', 'automation', 'szamlazz',
                                        'Issue, cancel, and fetch Hungarian invoices.'))[1], 'Finance & payments')
        self.assertEqual(classify(entry('skill', 'scientific', 'sample-database',
                                        'Look up clinical trials in a research database.'))[1], 'Health & life sciences')
        self.assertEqual(classify(entry('hook', 'new category', 'untitled'))[1], 'Developer tools')

    def test_vocabulary_and_collection_defaults_are_consistent(self):
        seen = {}
        for topics in VOCABULARY.values():
            for topic, aliases in topics.items():
                for phrase in aliases.split('|'):
                    key = tuple(words(phrase))
                    self.assertTrue(key, topic)
                    self.assertNotIn(key, seen, (topic, phrase, seen.get(key)))
                    seen[key] = topic
        for mapping in (COLLECTION_TOPICS, UPSTREAM_TOPICS, BROAD_DEFAULTS):
            self.assertLessEqual(set(mapping.values()), TOPIC_CATEGORY.keys())


if __name__ == '__main__':
    unittest.main()
