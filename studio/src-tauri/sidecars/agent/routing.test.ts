import { describe, it, expect } from 'vitest';
import { MUTATION_TOOLS, routeMessage } from './routing.js';

// #470: only build and sketch requests reached the tools. Everything else was
// answered from the graph with no tools, so "install prov-o from the
// marketplace" never called onto_marketplace.
describe('routeMessage', () => {
  it.each([
    'install prov-o from the marketplace',
    'search ohi for provenance',
    'Install w3c/prov-o@2013',
    'Validate the current ontology and report any issues',
    'Run OWL reasoning on the current ontology',
    'Ingest data from ~/data/people.csv',
    'please load https://www.w3.org/ns/prov.ttl',
    'Save the current ontology to a Turtle file',
  ])('sends a request that starts with an engine action to the agent loop: %s', message => {
    expect(routeMessage(message)).toBe('agent');
  });

  it.each([
    'Use onto_marketplace to list the curated ontologies',
    'What can I install from the marketplace?',
  ])('sends a message that names a tool or the marketplace to the agent loop: %s', message => {
    expect(routeMessage(message)).toBe('agent');
  });

  it.each([
    'What is dcat-us 3.0?',
    'Which classes are subclasses of Catalog?',
    'does the dcat-us profile conform to the w3c dcat vocabulary standard?',
    'who publishes the federal data catalog, and what contact points does it list?',
    'How many classes does the current ontology have?',
    'Explain the structure of the current ontology',
  ])('keeps a question on question answering: %s', question => {
    expect(routeMessage(question)).toBe('answer');
  });

  it('still sends build and sketch requests to their workflows', () => {
    expect(routeMessage('Build an ontology about cheese making')).toBe('workflow');
    expect(routeMessage('Sketch an ontology about river systems')).toBe('workflow');
  });

  it('expands the current ontology rather than starting a new one when the topic contains "build"', () => {
    // The sketch workflow starts with onto_clear, so this misroute wiped the graph.
    expect(routeMessage('Expand the current ontology with more detail about buildings')).toBe('agent');
  });
});

describe('MUTATION_TOOLS', () => {
  it('counts onto_marketplace, which loads what it installs, as a change to the graph', () => {
    expect(MUTATION_TOOLS.has('onto_marketplace')).toBe(true);
  });
});
